// SPDX-License-Identifier: GPL-3.0-or-later

mod about;
mod about_dialog;
mod actions;
#[allow(dead_code)] // As for the playlist panel below.
mod format;
#[allow(dead_code)] // As above.
mod history;
mod keys;
mod languages;
#[allow(dead_code)] // The playlist panel still has to be ported from src/qml.
mod library;
#[allow(dead_code)] // As above.
mod m3u;
#[allow(dead_code)] // As above.
mod media;
mod menu_bar;
mod native;
mod player;
#[allow(dead_code)] // As above.
mod playlist;
mod pointer;
mod settings;
mod settings_dialog;
mod shortcuts;
#[allow(dead_code)] // As for the playlist panel.
mod sorting;
mod state;
mod store;
mod theme;
#[allow(dead_code, unused_imports)] // Audious's widgets. The dialogs and panels will use the rest.
mod ui;
mod video;
mod workspace;

use std::cell::Cell;
use std::path::Path;
use std::process::ExitCode;
use std::rc::Rc;

use futures::StreamExt;
use gpui::{
	App, AppContext, Application, Bounds, Entity, Window, WindowBackgroundAppearance, WindowBounds,
	WindowDecorations, WindowOptions, px, size,
};
use raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};

use state::AppState;
use ui::window_frame::SHADOW;
use ui::{TitleBar, WindowFrame};
use workspace::Workspace;

/// The smallest the window can get, without its frame.
const SMALLEST: (f32, f32) = (480.0, 270.0);

fn main() -> ExitCode {
	env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();
	match run() {
		Ok(()) => ExitCode::SUCCESS,
		Err(message) => {
			eprintln!("{message}");
			ExitCode::FAILURE
		}
	}
}

fn run() -> Result<(), String> {
	let files = std::env::args_os()
		.skip(1)
		.map(|argument| state::full_path(Path::new(&argument)))
		.collect::<Result<Vec<_>, _>>()?;
	native::use_c_number_format()?;

	// `gpui_platform::application()` would do the same, but keep the platform object to itself.
	let platform = gpui_platform::current_platform(false);
	let app = Application::with_platform(platform.clone()).with_assets(ui::assets::Assets);
	let failed = Rc::new(Cell::new(false));
	let failure = failed.clone();
	app.run(move |cx: &mut App| {
		ui::init(cx);
		menu_bar::init(cx);
		pointer::init(platform, cx);
		if let Err(problem) = start(files, cx) {
			eprintln!("{problem}");
			failure.set(true);
			cx.quit();
		}
	});
	if failed.get() {
		return Err("Videous could not start".to_owned());
	}
	Ok(())
}

fn start(files: Vec<String>, cx: &mut App) -> Result<(), String> {
	// Made in two steps, because an entity can't be refused halfway.
	let parts = state::Parts::new()?;
	let state = cx.new(|cx| AppState::new(parts, cx));
	let settings = state.read(cx).settings.clone();
	theme::apply(settings.retro, &settings.ink, &settings.theme, cx);

	let frame = 2.0 * SHADOW;
	let (width, height) = if settings.remember_window {
		(settings.window_width as f32, settings.window_height as f32)
	} else {
		(1280.0, 800.0)
	};
	let bounds = Bounds::centered(None, size(px(width + frame), px(height + frame)), cx);
	let window_bounds = if settings.start_fullscreen && !files.is_empty() {
		WindowBounds::Fullscreen(bounds)
	} else if settings.remember_window && settings.window_maximized {
		WindowBounds::Maximized(bounds)
	} else {
		WindowBounds::Windowed(bounds)
	};
	let options = WindowOptions {
		app_id: Some("videous".into()),
		window_decorations: Some(WindowDecorations::Client),
		// The video is below the window and has to shine through it.
		window_background: WindowBackgroundAppearance::Transparent,
		window_bounds: Some(window_bounds),
		window_min_size: Some(size(px(SMALLEST.0 + frame), px(SMALLEST.1 + frame))),
		// The video is drawn apart from the window, so the bars may slow down in the background.
		..TitleBar::window_options()
	};
	state.update(cx, |state, cx| state.open(files, cx));

	// Everything is saved, and the video stopped, while the window still exists.
	let quitting = state.clone();
	cx.on_app_quit(move |cx| {
		quitting.update(cx, |state, _| state.shut_down());
		async {}
	})
	.detach();
	quit_on_signals(cx);
	cx.on_window_closed(|cx, _| {
		if cx.windows().is_empty() {
			cx.quit();
		}
	})
	.detach();

	let opened = cx.open_window(options, move |window, cx| {
		attach_video(&state, window, cx);
		let closing = state.clone();
		window.on_window_should_close(cx, move |_, cx| {
			closing.update(cx, |state, _| state.shut_down());
			true
		});
		let workspace = cx.new(|cx| Workspace::new(state.clone(), window, cx));
		cx.new(|_| WindowFrame::new(workspace))
	});
	cx.spawn(async move |cx| {
		if let Err(error) = opened.await {
			eprintln!("The window could not be opened: {error}");
			cx.update(|cx| cx.quit());
		}
	})
	.detach();
	Ok(())
}

/// Shows the video below this window.
fn attach_video(state: &Entity<AppState>, window: &Window, cx: &mut App) {
	let handles = (
		HasDisplayHandle::display_handle(window).map(|handle| handle.as_raw()),
		HasWindowHandle::window_handle(window).map(|handle| handle.as_raw()),
	);
	state.update(cx, |state, _| match handles {
		(Ok(RawDisplayHandle::Wayland(display)), Ok(RawWindowHandle::Wayland(surface))) => {
			// SAFETY: GPUI's own pointers. They are valid until the window closes, and
			// `shut_down` is called before that.
			unsafe { state.attach_video(display.display.as_ptr(), surface.surface.as_ptr()) }
		}
		_ => {
			state.problem = Some("Video needs a Wayland desktop. This one uses X11.".into());
		}
	});
}

/// Quits properly on Ctrl+C and when the desktop asks for it, so positions are saved.
fn quit_on_signals(cx: &mut App) {
	let (sender, mut receiver) = futures::channel::mpsc::unbounded::<()>();
	let result = ctrlc::set_handler(move || {
		let _ = sender.unbounded_send(());
	});
	if let Err(error) = result {
		log::warn!("cannot listen for signals: {error}");
	}
	cx.spawn(async move |cx| {
		if receiver.next().await.is_some() {
			cx.update(|cx| cx.quit());
		}
	})
	.detach();
}
