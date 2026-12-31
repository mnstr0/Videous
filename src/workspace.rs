// SPDX-FileCopyrightText: 2020 George Florea Bănuș <georgefb899@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later
// Adapted from Haruna (src/qml/Main.qml, src/qml/MpvVideo.qml, src/qml/Footer.qml and
// src/qml/HProgressBar.qml).

//! The window: the bars, and the hole through which the video shows.

use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use gpui::{
	AnyElement, App, AppContext, Bounds, Context, CursorStyle, DismissEvent, DispatchPhase, Div,
	DragMoveEvent, EmptyView, Entity, ExternalPaths, FocusHandle, InteractiveElement, IntoElement,
	KeyDownEvent, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
	NavigationDirection, ParentElement, PathPromptOptions, Pixels, Point, Render, ScrollDelta,
	ScrollEvent, StatefulInteractiveElement, Styled, Subscription, Task, Window, WindowBounds,
	anchored, black, canvas, deferred, div, img, prelude::FluentBuilder, px, relative,
};

use crate::library_panel::LibraryPanel;
use crate::menu_bar::{MenuBar, action_item, fill};
use crate::now_playing::NowPlaying;
use crate::playlist_panel::PlaylistPanel;
use crate::sound_card::QualityKind;
use crate::state::AppState;
use crate::ui::button::Button;
use crate::ui::menu::{PopupMenu, PopupMenuItem, open_menu};
use crate::ui::slider::{Slider, SliderEvent, SliderState, wheel_notches};
use crate::ui::window_frame::SHADOW;
use crate::ui::{ActiveTheme, Corners, IconName, Overlay, TitleBar, h_flex, overlay, v_flex};
use crate::{about_dialog, format, keys, playlists, pointer, settings_dialog};

/// As in `ui/title_bar.rs`.
const TITLE_BAR_HEIGHT: f32 = 34.0;
const TOOLBAR_HEIGHT: f32 = 36.0;
const SEEK_BAR_HEIGHT: f32 = 34.0;
const STATUS_BAR_HEIGHT: f32 = 26.0;
/// The room around the picture above the seek bar.
const PREVIEW_EDGE: f32 = 6.0;
/// The mouse pointer disappears after resting this long over a full screen video.
const REST: Duration = Duration::from_secs(2);
/// In full screen, the bars appear when the mouse is this close to the edge.
const TOP_EDGE: f32 = 72.0;
const BOTTOM_EDGE: f32 = 120.0;
/// The same for the panels at the sides.
const SIDE_EDGE: f32 = 10.0;
const NARROWEST_PLAYLIST: f32 = 180.0;
/// The largest part of the window that the playlist takes.
const WIDEST_PLAYLIST: f32 = 0.45;
/// The Now Playing panel is this wide, but takes no larger part of the window than the playlist.
const NOW_PLAYING_WIDTH: f32 = 260.0;

/// Actions that undo themselves when they run twice.
const SWITCHES: &[&str] = &[
	"playPause",
	"mute",
	"shuffle",
	"subtitleToggle",
	"library",
	"playlist",
	"nowPlaying",
	"toggleFullscreen",
];
/// Actions that make sense many times in a row while the key is held.
const REPEATABLE: &[&str] = &[
	"seek",
	"volume",
	"frame",
	"speed",
	"subtitleLater",
	"subtitleEarlier",
];

/// A menu that was opened with the right mouse button.
struct OpenMenu {
	popup: Entity<PopupMenu>,
	position: Point<Pixels>,
	/// Gets the keyboard back.
	previous: Option<FocusHandle>,
	_closing: Subscription,
}

/// What the mouse holds while it changes the width of the library and playlist.
struct PlaylistEdge;

/// What the mouse holds while it moves the line between the library and the playlist.
struct LibraryEdge;

/// Whether a panel at the side lies over the full screen video, and why.
#[derive(Clone, Copy, Default, PartialEq)]
struct OverVideo {
	/// The mouse is there.
	near: bool,
	/// It was opened with its key or button.
	pinned: bool,
}

impl OverVideo {
	fn shown(self) -> bool {
		self.near || self.pinned
	}

	/// Opened or closed with the key or button.
	fn pin(show: bool) -> Self {
		Self {
			near: false,
			pinned: show,
		}
	}

	/// `depth` is how far the mouse is from the panel's side of the screen. The panel stays while
	/// the mouse is over it, or `busy` with something that was started there.
	fn follow_mouse(&mut self, depth: Pixels, width: Pixels, on_hover: bool, busy: bool) {
		let reach = if self.near { width } else { px(SIDE_EDGE) };
		self.near = (on_hover && depth < reach) || (self.near && busy);
	}
}

pub struct Workspace {
	state: Entity<AppState>,
	focus: FocusHandle,
	seek: Entity<SliderState>,
	volume: Entity<SliderState>,
	/// Where the seek bar is, and where the mouse is along it, from 0 to 1.
	seek_bounds: Rc<Cell<Bounds<Pixels>>>,
	seek_hover: Option<f32>,
	menu: Option<OpenMenu>,
	menu_bar: Entity<MenuBar>,
	/// Shows the dialogs.
	overlay: Entity<Overlay>,
	/// Which bars slide over the full screen video.
	top_shown: bool,
	bottom_shown: bool,
	library: Entity<LibraryPanel>,
	playlist: Entity<PlaylistPanel>,
	now_playing: Entity<NowPlaying>,
	/// Which panels lie over the full screen video.
	library_over: OverVideo,
	playlist_over: OverVideo,
	now_playing_over: OverVideo,
	/// Files from another program that are over the window.
	dragged_files: Option<ExternalPaths>,
	mouse: Point<Pixels>,
	rest: Option<Task<()>>,
	/// The button that went down on the video.
	pressed: Option<MouseButton>,
	/// What a double-click has to undo, because its first half already ran as a single click.
	undo: String,
	/// Wheel movement that isn't a whole notch yet.
	turned: f32,
	title: String,
	_subscriptions: Vec<Subscription>,
}

impl Workspace {
	pub fn new(state: Entity<AppState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
		let focus = cx.focus_handle();
		window.focus(&focus, cx);
		// The seek bar counts from 0 to 1, whatever the length of the file.
		let seek = cx.new(|_| SliderState::new().max(1.0).step(0.0));
		let volume = cx.new(|_| SliderState::new());
		let this = cx.entity().downgrade();
		let menu_bar = cx.new(|_| MenuBar::new(state.clone(), this.clone(), focus.clone()));
		let library =
			cx.new(|cx| LibraryPanel::new(state.clone(), this.clone(), focus.clone(), cx));
		let playlist =
			cx.new(|cx| PlaylistPanel::new(state.clone(), this, focus.clone(), window, cx));
		let now_playing = cx.new(|_| NowPlaying::new(state.clone()));
		let overlay = cx.new(Overlay::new);
		overlay::register(window, &overlay, cx);
		let subscriptions = vec![
			cx.observe(&menu_bar, |_, _, cx| cx.notify()),
			cx.observe_in(&state, window, |this, _, window, cx| {
				this.follow_state(window, cx);
			}),
			cx.subscribe(&seek, |this, _, event, cx| {
				this.state.update(cx, |state, cx| match event {
					SliderEvent::Change(fraction) => state.seek(*fraction),
					SliderEvent::Release(fraction) => state.finish_seeking(*fraction, cx),
				});
			}),
			cx.subscribe(&volume, |this, _, event, cx| {
				let (SliderEvent::Change(volume) | SliderEvent::Release(volume)) = *event;
				this.state.update(cx, |state, cx| {
					if f64::from(volume) != state.volume() {
						state.set_volume(f64::from(volume), cx);
					}
				});
			}),
			cx.observe_window_bounds(window, Self::remember_size),
			cx.observe_window_activation(window, |this, window, cx| {
				// The user may have changed files on a network drive, which isn't reported.
				let active = window.is_window_active();
				if active {
					this.library.update(cx, |library, cx| library.check(cx));
				}
				this.state
					.update(cx, |state, cx| state.set_window_active(active, cx));
			}),
			cx.observe_window_visibility(window, |this, visibility, _, cx| {
				let hidden = !visibility.is_visible();
				this.state
					.update(cx, |state, cx| state.set_hidden(hidden, cx));
			}),
		];
		let mut workspace = Self {
			state,
			focus,
			seek,
			volume,
			seek_bounds: Rc::default(),
			seek_hover: None,
			menu: None,
			menu_bar,
			overlay,
			top_shown: false,
			bottom_shown: false,
			library,
			playlist,
			now_playing,
			library_over: OverVideo::default(),
			playlist_over: OverVideo::default(),
			now_playing_over: OverVideo::default(),
			dragged_files: None,
			mouse: Point::default(),
			rest: None,
			pressed: None,
			undo: String::new(),
			turned: 0.0,
			title: String::new(),
			_subscriptions: subscriptions,
		};
		let active = window.is_window_active();
		workspace
			.state
			.update(cx, |state, cx| state.set_window_active(active, cx));
		workspace.follow_state(window, cx);
		workspace
	}

	/// Brings the sliders and the title up to date.
	fn follow_state(&mut self, window: &mut Window, cx: &mut Context<Self>) {
		let state = self.state.read(cx);
		let duration = state.player.duration;
		// `as` only makes these less precise, far below a pixel.
		let share = |seconds: f64| {
			if duration > 0.0 {
				(seconds / duration) as f32
			} else {
				0.0
			}
		};
		let position = share(state.player.position);
		let seek_step = share(f64::from(state.settings.small_step));
		let volume = state.volume() as f32;
		let volume_step = state.settings.volume_step as f32;
		let seeking = state.is_seeking();
		let title = state.title();
		self.seek.update(cx, |seek, cx| {
			seek.set_wheel_step(seek_step);
			if !seeking {
				seek.set_value(position, cx);
			}
		});
		self.volume.update(cx, |slider, cx| {
			slider.set_wheel_step(volume_step);
			slider.set_value(volume, cx);
		});
		if self.title != title {
			window.set_window_title(&title);
			self.title = title;
		}
		cx.notify();
	}

	fn remember_size(&mut self, window: &mut Window, cx: &mut Context<Self>) {
		let bounds = window.window_bounds();
		self.state.update(cx, |state, _| match bounds {
			WindowBounds::Windowed(bounds) => {
				// Without the frame, which other desktops may not have.
				let frame = 2.0 * SHADOW;
				state.settings.window_width = (f32::from(bounds.size.width) - frame) as i32;
				state.settings.window_height = (f32::from(bounds.size.height) - frame) as i32;
				state.settings.window_maximized = false;
			}
			WindowBounds::Maximized(_) => state.settings.window_maximized = true,
			WindowBounds::Fullscreen(_) => {}
		});
		cx.notify();
	}

	/// Runs an action by its name (see `actions.rs`).
	pub fn trigger(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
		match name {
			"" => {}
			"openFile" => self.ask_for_files("Open", false, cx, AppState::open),
			"openFolder" => self.ask_for_files("Open", true, cx, AppState::open),
			"addFiles" => self.ask_for_files("Add", false, cx, |state, paths, cx| {
				state.add(paths, usize::MAX, cx);
			}),
			"addFolder" => self.ask_for_files("Add", true, cx, |state, paths, cx| {
				state.add(paths, usize::MAX, cx);
			}),
			"addLibrary" => self.ask_for_files("Add", true, cx, |state, paths, cx| {
				state.add_libraries(&paths, cx);
			}),
			"savePlaylist" => self.ask_where_to_save(cx),
			"library" => self.toggle_library(window, cx),
			"playlist" => self.toggle_playlist(window, cx),
			"nowPlaying" => self.toggle_now_playing(window, cx),
			"addSubtitle" => {
				if self.state.read(cx).player.has_file() {
					self.ask_for_files("Add", false, cx, |state, paths, _| {
						state.add_subtitles(&paths);
					});
				}
			}
			"quit" => cx.quit(),
			"toggleFullscreen" => window.toggle_fullscreen(),
			"exitFullscreen" => {
				if window.is_fullscreen() {
					window.toggle_fullscreen();
				}
			}
			"contextMenu" => self.open_menu(self.mouse, window, cx),
			// The settings open on the list of themes.
			"settings" | "selectTheme" => settings_dialog::open(&self.state, window, cx),
			"about" => about_dialog::open(window, cx),
			_ => self.state.update(cx, |state, cx| state.run(name, cx)),
		}
	}

	/// Opens the desktop's file dialog and passes on what was chosen.
	fn ask_for_files(
		&mut self,
		button: &'static str,
		folders: bool,
		cx: &mut Context<Self>,
		then: impl FnOnce(&mut AppState, Vec<String>, &mut Context<AppState>) + 'static,
	) {
		let chosen = cx.prompt_for_paths(PathPromptOptions {
			files: !folders,
			directories: folders,
			multiple: true,
			prompt: Some(button.into()),
		});
		let state = self.state.clone();
		cx.spawn(async move |_, cx| {
			let result = chosen.await;
			state.update(cx, |state, cx| match result {
				Ok(Ok(Some(paths))) => then(state, texts(paths), cx),
				Ok(Err(error)) => {
					state.problem = Some(format!("The file dialog could not open: {error}").into());
					cx.notify();
				}
				// The user changed their mind.
				_ => {}
			});
		})
		.detach();
	}

	/// Asks where to write a copy of the playlist on screen.
	fn ask_where_to_save(&mut self, cx: &mut Context<Self>) {
		let name = format!("{}.m3u8", self.state.read(cx).playlist().name);
		let home = std::env::home_dir().unwrap_or_else(|| "/".into());
		let chosen = cx.prompt_for_new_path(&home, Some(&name));
		let state = self.state.clone();
		cx.spawn(async move |_, cx| {
			let result = chosen.await;
			state.update(cx, |state, cx| match result {
				Ok(Ok(Some(path))) => state.save_copy(&path, cx),
				Ok(Err(error)) => {
					state.say(format!("The file dialog could not open: {error}"), cx);
				}
				_ => {}
			});
		})
		.detach();
	}

	// The panels at the sides

	fn library_is_shown(&self, window: &Window, cx: &App) -> bool {
		if window.is_fullscreen() {
			self.library_over.shown()
		} else {
			self.state.read(cx).settings.show_library
		}
	}

	/// Shows the library and gives it the keyboard, or hides it.
	fn toggle_library(&mut self, window: &mut Window, cx: &mut Context<Self>) {
		let show = !self.library_is_shown(window, cx);
		if window.is_fullscreen() {
			self.library_over = OverVideo::pin(show);
		} else {
			self.state.update(cx, |state, cx| {
				state.change_settings(|settings| settings.show_library = show, cx);
			});
		}
		if show {
			let library = self.library.clone();
			library.update(cx, |library, cx| library.take_focus(window, cx));
		}
		cx.notify();
	}

	fn playlist_is_shown(&self, window: &Window, cx: &App) -> bool {
		if window.is_fullscreen() {
			self.playlist_over.shown()
		} else {
			self.state.read(cx).settings.show_playlist
		}
	}

	/// Shows the playlist and gives it the keyboard, or hides it.
	fn toggle_playlist(&mut self, window: &mut Window, cx: &mut Context<Self>) {
		let show = !self.playlist_is_shown(window, cx);
		if window.is_fullscreen() {
			self.playlist_over = OverVideo::pin(show);
		} else {
			self.state.update(cx, |state, cx| {
				state.change_settings(|settings| settings.show_playlist = show, cx);
			});
		}
		if show {
			let playlist = self.playlist.clone();
			playlist.update(cx, |playlist, cx| playlist.focus_list(window, cx));
		}
		cx.notify();
	}

	fn now_playing_is_shown(&self, window: &Window, cx: &App) -> bool {
		if window.is_fullscreen() {
			self.now_playing_over.shown()
		} else {
			self.state.read(cx).settings.show_now_playing
		}
	}

	fn toggle_now_playing(&mut self, window: &Window, cx: &mut Context<Self>) {
		let show = !self.now_playing_is_shown(window, cx);
		if window.is_fullscreen() {
			self.now_playing_over = OverVideo::pin(show);
		} else {
			self.state.update(cx, |state, cx| {
				state.change_settings(|settings| settings.show_now_playing = show, cx);
			});
		}
		cx.notify();
	}

	fn playlist_width(&self, content: Pixels, cx: &App) -> Pixels {
		let wanted = px(self.state.read(cx).settings.playlist_width as f32);
		wanted.min(content * WIDEST_PLAYLIST)
	}

	fn resize_playlist(
		&mut self,
		event: &DragMoveEvent<PlaylistEdge>,
		_: &mut Window,
		cx: &mut Context<Self>,
	) {
		let (x, area) = (event.event.position.x, event.bounds);
		self.state.update(cx, |state, cx| {
			let width = if state.settings.playlist_side == "left" {
				x - area.left()
			} else {
				area.right() - x
			};
			let widest = f32::from(area.size.width * WIDEST_PLAYLIST).max(NARROWEST_PLAYLIST);
			let width = f32::from(width).clamp(NARROWEST_PLAYLIST, widest);
			state.settings.playlist_width = width.round() as i32;
			cx.notify();
		});
	}

	fn resize_library(
		&mut self,
		event: &DragMoveEvent<LibraryEdge>,
		_: &mut Window,
		cx: &mut Context<Self>,
	) {
		let (y, area) = (event.event.position.y, event.bounds);
		let share = (y - area.top()) / area.size.height.max(px(1.0));
		self.state.update(cx, |state, cx| {
			state.settings.library_share = (share * 100.0).round().clamp(10.0, 90.0) as i32;
			cx.notify();
		});
	}

	/// The library, with the playlist below it, or only one of them.
	fn render_lists(
		&self,
		show_library: bool,
		show_playlist: bool,
		width: Pixels,
		cx: &mut Context<Self>,
	) -> Div {
		let theme = cx.theme().clone();
		let on_left = self.state.read(cx).settings.playlist_side == "left";
		let edge = div()
			.id("playlist-edge")
			.absolute()
			.top_0()
			.h_full()
			.w(px(5.0))
			.map(|edge| {
				if on_left {
					edge.right_0()
				} else {
					edge.left_0()
				}
			})
			.cursor(CursorStyle::ResizeLeftRight)
			.hover(|edge| edge.bg(theme.border))
			.occlude()
			// Nothing is shown at the mouse, because the panel itself follows it.
			.on_drag(PlaylistEdge, |_, _, _, cx| cx.new(|_| EmptyView));
		let library = show_library.then(|| {
			let part = div().relative().w_full().child(self.library.clone());
			if !show_playlist {
				return part.h_full();
			}
			let share = self.state.read(cx).settings.library_share as f32 / 100.0;
			let line = div()
				.id("library-edge")
				.absolute()
				.bottom_0()
				.left_0()
				.w_full()
				.h(px(5.0))
				.cursor(CursorStyle::ResizeUpDown)
				.hover(|line| line.bg(theme.border))
				.occlude()
				.on_drag(LibraryEdge, |_, _, _, cx| cx.new(|_| EmptyView));
			part.flex_none()
				.h(relative(share))
				.border_b_1()
				.border_color(theme.border)
				.child(line)
		});
		let playlist = show_playlist.then(|| {
			div()
				.w_full()
				.flex_1()
				.min_h_0()
				.child(self.playlist.clone())
		});
		v_flex()
			.relative()
			.flex_none()
			.w(width)
			.h_full()
			.on_drag_move(cx.listener(Self::resize_library))
			.border_color(theme.border)
			.map(|panel| {
				if on_left {
					panel.border_r_1()
				} else {
					panel.border_l_1()
				}
			})
			.children(library)
			.children(playlist)
			.child(edge)
	}

	/// The panel at the side where the playlist isn't.
	fn render_now_playing(&self, width: Pixels, cx: &App) -> Div {
		let on_right = self.state.read(cx).settings.playlist_side == "left";
		div()
			.flex_none()
			.w(width)
			.h_full()
			.border_color(cx.theme().border)
			.map(|panel| {
				if on_right {
					panel.border_l_1()
				} else {
					panel.border_r_1()
				}
			})
			.child(self.now_playing.clone())
	}

	// Keyboard and mouse

	fn key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
		// Menus and dialogs have keys of their own. The library and the playlist have already used
		// their keys.
		let in_panel = self.playlist.read(cx).list_has_focus(window)
			|| self.library.read(cx).has_focus(window);
		if !in_panel
			&& window
				.focused(cx)
				.is_some_and(|focused| focused != self.focus)
		{
			return;
		}
		let key = keys::text(&event.keystroke);
		let Some(action) = self.state.read(cx).shortcuts.owner(&key) else {
			if key == "f10" {
				cx.stop_propagation();
				self.menu_bar
					.update(cx, |menus, cx| menus.toggle_from_keyboard(window, cx));
			}
			return;
		};
		cx.stop_propagation();
		if !event.is_held || REPEATABLE.iter().any(|start| action.starts_with(start)) {
			self.trigger(action, window, cx);
		}
	}

	fn mouse_moved(&mut self, event: &MouseMoveEvent, window: &mut Window, cx: &mut Context<Self>) {
		self.mouse = event.position;
		if !window.is_fullscreen() {
			return;
		}
		let height = f32::from(window.viewport_size().height);
		let y = f32::from(event.position.y);
		self.show_bars(y < TOP_EDGE, y > height - BOTTOM_EDGE, cx);
		self.show_panels_at_edges(event.position.x, window, cx);
		self.rest = Some(cx.spawn(async move |this, cx| {
			cx.background_executor().timer(REST).await;
			let _ = this.update(cx, |this, cx| {
				let busy = this.menu.is_some() || this.overlay.read(cx).has_dialog();
				let covered = this.top_shown
					|| this.bottom_shown
					|| this.library_over.near
					|| this.playlist_over.near
					|| this.now_playing_over.near;
				if !covered && !busy {
					pointer::hide_until_moved(cx);
				}
			});
		}));
	}

	fn show_bars(&mut self, top: bool, bottom: bool, cx: &mut Context<Self>) {
		// The seek bar stays while it is dragged, wherever the mouse is.
		let bottom = bottom || self.state.read(cx).is_seeking();
		// Its menus hang from the title bar.
		let top = top || self.menu_bar.read(cx).is_open();
		if (self.top_shown, self.bottom_shown) != (top, bottom) {
			(self.top_shown, self.bottom_shown) = (top, bottom);
			cx.notify();
		}
	}

	/// In full screen, a panel shows when the mouse touches its side.
	fn show_panels_at_edges(&mut self, x: Pixels, window: &Window, cx: &mut Context<Self>) {
		let settings = &self.state.read(cx).settings;
		let on_hover = settings.playlist_on_hover;
		let with_library = on_hover && settings.show_library;
		let width = window.viewport_size().width;
		let (playlist_depth, now_playing_depth) = if settings.playlist_side == "left" {
			(x, width - x)
		} else {
			(width - x, x)
		};
		let before = (self.library_over, self.playlist_over, self.now_playing_over);
		let busy = self.playlist.read(cx).is_busy(window, cx)
			|| self.library.read(cx).is_busy()
			|| cx.has_active_drag();
		let playlist_width = self.playlist_width(width, cx);
		self.library_over
			.follow_mouse(playlist_depth, playlist_width, with_library, busy);
		self.playlist_over
			.follow_mouse(playlist_depth, playlist_width, on_hover, busy);
		let busy = self.now_playing.read(cx).is_scrolling();
		self.now_playing_over.follow_mouse(
			now_playing_depth,
			now_playing_width(width),
			on_hover,
			busy,
		);
		if before != (self.library_over, self.playlist_over, self.now_playing_over) {
			cx.notify();
		}
	}

	/// Files from another program move over the window.
	fn files_dragged(
		&mut self,
		event: &DragMoveEvent<ExternalPaths>,
		window: &mut Window,
		cx: &mut Context<Self>,
	) {
		self.dragged_files = Some(event.drag(cx).clone());
		let place = event.event.position;
		let shown = self.playlist_is_shown(window, cx);
		self.playlist.update(cx, |playlist, cx| {
			let over = shown && playlist.contains(place);
			playlist.files_dragged(over.then_some(place.y), cx);
		});
	}

	/// Files from another program were dropped. GPUI has `on_drop` for this, but version 0.3.0
	/// ignores a drop if the last thing the user did in this window was to press a key.
	fn files_dropped(&mut self, place: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
		let Some(paths) = self.dragged_files.take() else {
			return;
		};
		if !cx.has_active_drag() {
			return;
		}
		cx.stop_active_drag(window);
		cx.stop_propagation();
		if self.overlay.read(cx).has_dialog() {
			return;
		}
		let paths = texts(paths.paths().to_vec());
		if self.library_is_shown(window, cx) && self.library.read(cx).contains(place) {
			self.state
				.update(cx, |state, cx| state.add_libraries(&paths, cx));
		} else if self.playlist_is_shown(window, cx) && self.playlist.read(cx).contains(place) {
			self.playlist.update(cx, |playlist, cx| {
				playlist.files_dropped(paths, place.y, cx)
			});
		} else {
			self.state
				.update(cx, |state, cx| state.drop_files(paths, cx));
		}
	}

	fn mouse_down(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
		window.focus(&self.focus, cx);
		self.pressed = Some(event.button);
	}

	fn mouse_up(&mut self, event: &MouseUpEvent, window: &mut Window, cx: &mut Context<Self>) {
		// A press that closed a menu didn't reach the video.
		if self.pressed.take() != Some(event.button) {
			return;
		}
		let name = button_name(event.button);
		let state = self.state.read(cx);
		let double = if event.click_count.is_multiple_of(2) {
			state.shortcuts.mouse_action(&format!("Double{name}"))
		} else {
			String::new()
		};
		if !double.is_empty() {
			let undo = std::mem::take(&mut self.undo);
			self.trigger(&undo, window, cx);
			self.trigger(&double, window, cx);
			return;
		}
		let action = state.shortcuts.mouse_action(name);
		// With no file open, Play starts one, which Pause doesn't undo.
		let can_undo = SWITCHES.contains(&action.as_str())
			&& (action != "playPause" || state.player.has_file());
		self.undo = if can_undo {
			action.clone()
		} else {
			String::new()
		};
		self.trigger(&action, window, cx);
	}

	fn wheel(&mut self, event: &ScrollEvent, window: &mut Window, cx: &mut Context<Self>) {
		self.turned += wheel_notches(&upright(event.delta, event.modifiers.shift));
		let notches = self.turned.trunc();
		self.turned -= notches;
		if notches == 0.0 {
			return;
		}
		let direction = if notches > 0.0 {
			"WheelUp"
		} else {
			"WheelDown"
		};
		let input = format!("{}{direction}", held_name(event.modifiers));
		let action = self.state.read(cx).shortcuts.mouse_action(&input);
		for _ in 0..notches.abs() as usize {
			self.trigger(&action, window, cx);
		}
	}

	// The menu of the video itself

	fn open_menu(&mut self, position: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
		let this = cx.entity().downgrade();
		let state = self.state.read(cx);
		let action = |name: &'static str| action_item(state, &this, name);
		type SetTrack = fn(&mut AppState, i64, &mut Context<AppState>);
		let track = |label: String, id: i64, selected: bool, set: SetTrack| {
			let state = self.state.clone();
			PopupMenuItem::new(label)
				.checked(selected)
				.on_click(move |_, cx| state.update(cx, |state, cx| set(state, id, cx)))
		};
		let mut groups = vec![vec![
			action("playPause"),
			action("stop"),
			action("next"),
			action("previous"),
		]];
		let audio = state.player.audio_tracks();
		if audio.len() > 1 {
			let item = |t: &&crate::player::Track| {
				let label = format!("Audio {}", t.label());
				track(label, t.id, t.selected, AppState::set_audio_track)
			};
			groups.push(audio.iter().map(item).collect());
		}
		let subtitles = state.player.subtitle_tracks();
		if state.player.has_file() {
			let off = subtitles.iter().all(|track| !track.selected);
			let set: SetTrack = AppState::set_subtitle_track;
			let mut items = vec![track("Subtitles off".to_owned(), 0, off, set)];
			items.extend(
				subtitles
					.iter()
					.map(|t| track(format!("Subtitles {}", t.label()), t.id, t.selected, set)),
			);
			items.push(action("addSubtitle"));
			groups.push(items);
			groups.push(vec![action("screenshot")]);
		}
		groups.push(vec![action("toggleFullscreen")]);
		groups.push(vec![
			action("openFile"),
			action("openFolder"),
			action("settings"),
		]);

		self.show_menu(groups, position, window, cx);
	}

	pub fn has_menu(&self) -> bool {
		self.menu.is_some()
	}

	/// Opens a menu at a place in the window.
	pub fn show_menu(
		&mut self,
		groups: Vec<Vec<PopupMenuItem>>,
		position: Point<Pixels>,
		window: &mut Window,
		cx: &mut Context<Self>,
	) {
		let previous = window.focused(cx);
		let popup = open_menu(false, window, cx, |menu, _, _| fill(menu, groups));
		let closing = cx.subscribe(&popup, |this, _, _: &DismissEvent, cx| {
			this.menu = None;
			cx.notify();
		});
		self.menu = Some(OpenMenu {
			popup,
			position,
			previous,
			_closing: closing,
		});
		cx.notify();
	}

	fn render_menu(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
		let menu = self.menu.as_ref()?;
		let close = cx.listener(|this, _: &MouseDownEvent, window, cx| {
			let previous = this.menu.take().and_then(|menu| menu.previous);
			window.focus(previous.as_ref().unwrap_or(&this.focus), cx);
			cx.stop_propagation();
			cx.notify();
		});
		// A click that closes the menu should do nothing else, so a sheet catches it.
		let sheet = div()
			.absolute()
			.inset_0()
			.occlude()
			.on_any_mouse_down(close)
			.child(deferred(
				anchored()
					.position(menu.position)
					.snap_to_window_with_margin(px(SHADOW + 4.0))
					// A press on the menu must not reach the sheet, which would close the menu before
					// the click on an entry is complete.
					.child(div().occlude().child(menu.popup.clone())),
			));
		Some(sheet.into_any_element())
	}

	// The bars

	fn button(&self, name: &'static str, icon: IconName, cx: &mut Context<Self>) -> Button {
		Button::new(name)
			.icon(icon)
			.tooltip(self.state.read(cx).tooltip(name))
			.on_click(cx.listener(move |this, _, window, cx| this.trigger(name, window, cx)))
	}

	/// The playback buttons, the title and time, and the volume.
	fn render_toolbar(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
		let has_files = self.state.update(cx, |state, _| state.has_files());
		let theme = cx.theme().clone();
		let state = self.state.read(cx);
		let player = &state.player;
		let (has_file, playing) = (player.has_file(), player.playing());
		let settings = &state.settings;
		let volume = state.volume();
		let volume_icon = if settings.muted || volume == 0.0 {
			IconName::VolumeX
		} else if volume < 50.0 {
			IconName::Volume1
		} else {
			IconName::Volume2
		};
		let repeats_one = ["one", "stop"].contains(&settings.repeat.as_str());
		let repeat_icon = if repeats_one {
			IconName::Repeat1
		} else {
			IconName::Repeat
		};
		let lit = |on: bool| on.then_some(theme.primary);
		let (shuffle, repeat) = (lit(settings.shuffle), lit(settings.repeat != "off"));
		let repeat_text = state.with_shortcut(state.repeat_text(), "repeat");
		let title = if has_file {
			player.media_title.clone()
		} else {
			"videous".to_owned()
		};
		let title_color = match (has_file, playing) {
			(_, true) => theme.primary,
			(true, false) => theme.foreground,
			_ => theme.muted_foreground,
		};
		let time = has_file.then(|| (format::time(player.position), format::time(player.duration)));
		let play_icon = if playing {
			IconName::Pause
		} else {
			IconName::Play
		};

		h_flex()
			.flex_none()
			.h(px(TOOLBAR_HEIGHT))
			.w_full()
			.pl_2()
			.pr_4()
			.gap_1()
			.bg(theme.title_bar)
			.border_b_1()
			.border_color(theme.border)
			.child(
				self.button("previous", IconName::SkipBack, cx)
					.disabled(!has_files),
			)
			.child(
				self.button("playPause", play_icon, cx)
					.disabled(!has_file && !has_files),
			)
			.child(
				self.button("stop", IconName::Square, cx)
					.disabled(!has_file),
			)
			.child(
				self.button("next", IconName::SkipForward, cx)
					.disabled(!has_files),
			)
			.child(
				self.button("shuffle", IconName::Shuffle, cx)
					.label_color(shuffle),
			)
			.child(
				self.button("repeat", repeat_icon, cx)
					.tooltip(repeat_text)
					.label_color(repeat),
			)
			.child(
				div()
					.ml_2()
					.min_w_0()
					.truncate()
					.text_sm()
					.text_color(title_color)
					.child(title),
			)
			.when_some(time, |bar, (position, duration)| {
				bar.child(
					h_flex()
						.flex_none()
						.ml_2()
						.gap_1()
						.text_sm()
						.font_family(theme.mono_font_family.clone())
						.text_color(theme.muted_foreground)
						.child(
							div()
								.when(playing, |d| d.text_color(theme.primary))
								.child(position),
						)
						.child(format!("/ {duration}")),
				)
			})
			.child(div().flex_1())
			.child(self.button("mute", volume_icon, cx))
			.child(
				div()
					.flex_none()
					.w(px(110.0))
					.child(Slider::new(&self.volume)),
			)
	}

	/// Elapsed time, seek bar and total time.
	fn render_seek_bar(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
		let theme = cx.theme().clone();
		let player = &self.state.read(cx).player;
		let (playing, duration) = (player.playing(), player.duration);
		let enabled = player.has_file() && duration > 0.0;
		let fraction = self.seek.read(cx).value();
		let time_at = |fraction: f32| format::time(f64::from(fraction) * duration);
		let color = if playing {
			theme.primary
		} else {
			theme.muted_foreground
		};
		let bounds = self.seek_bounds.clone();
		let measure = canvas(move |area, _, _| bounds.set(area), |_, (), _, _| {})
			.absolute()
			.size_full();
		// While the handle is held, the mouse may be anywhere.
		let shown = if self.state.read(cx).is_seeking() {
			Some(fraction)
		} else {
			self.seek_hover
		};
		let bubble = shown.filter(|_| enabled).map(|shown| {
			let time = f64::from(shown) * duration;
			let scale = window.scale_factor();
			let (size, picture) = self.state.update(cx, |state, cx| {
				state.preview_at(time, scale, cx);
				(state.preview_size(), state.previews.picture.clone())
			});
			let look = |bubble: Div| {
				bubble
					.flex_none()
					.bg(theme.popover)
					.border_1()
					.border_color(theme.border)
					.corners_sm(&theme)
			};
			let along = self.seek_bounds.get().size.width;
			let Some((width, height)) = size else {
				return div()
					.absolute()
					.left(along * shown)
					.top(px(-26.0))
					.child(deferred(
						// Zero wide, so that the text is centred on the mouse.
						h_flex()
							.w_0()
							.justify_center()
							.child(look(div()).px(px(6.0)).py(px(2.0)).child(time_at(shown))),
					));
			};
			// Its padding and border.
			let whole = px(width + 2.0 * PREVIEW_EDGE);
			let left = (along * shown - whole / 2.0)
				.min(along - whole)
				.max(px(0.0));
			let picture = picture.map(|picture| img(picture).w(px(width)).h(px(height)));
			// Zero high, so that it grows up from the bar.
			div().absolute().left(left).top(px(-6.0)).child(deferred(
				v_flex().h_0().justify_end().child(
					look(v_flex())
						.w(whole)
						.items_center()
						.gap_1()
						.pt(px(PREVIEW_EDGE - 1.0))
						.pb(px(2.0))
						.child(
							div()
								.flex_none()
								.w(px(width))
								.h(px(height))
								.bg(black())
								.children(picture),
						)
						.child(time_at(shown)),
				),
			))
		});
		let follow_mouse = cx.listener(|this, event: &MouseMoveEvent, _, cx| {
			let bounds = this.seek_bounds.get();
			let along = (event.position.x - bounds.left()) / bounds.size.width.max(px(1.0));
			this.seek_hover = Some(along.clamp(0.0, 1.0));
			cx.notify();
		});

		h_flex()
			.flex_none()
			.h(px(SEEK_BAR_HEIGHT))
			.w_full()
			.px_3()
			.gap_4()
			.bg(theme.status_bar)
			.border_t_1()
			.border_color(theme.border)
			.text_xs()
			.font_family(theme.mono_font_family.clone())
			.text_color(theme.muted_foreground)
			.child(
				h_flex()
					.flex_none()
					.w(px(56.0))
					.justify_end()
					.text_color(color)
					.child(time_at(fraction)),
			)
			.child(
				div()
					.id("seek")
					.relative()
					.flex_1()
					.on_mouse_move(follow_mouse)
					.on_hover(cx.listener(|this, over: &bool, _, cx| {
						if !over {
							this.seek_hover = None;
							cx.notify();
						}
					}))
					.child(measure)
					.child(
						Slider::new(&self.seek)
							.disabled(!enabled)
							.dim_unless_playing(playing),
					)
					.children(bubble),
			)
			.child(div().flex_none().w(px(56.0)).child(format::time(duration)))
	}

	/// Shows or hides the panel at one side of the window.
	fn panel_button(&self, left: bool, window: &Window, cx: &mut Context<Self>) -> Button {
		let settings = &self.state.read(cx).settings;
		let (name, shown) = if (settings.playlist_side == "left") == left {
			("playlist", self.playlist_is_shown(window, cx))
		} else {
			("nowPlaying", self.now_playing_is_shown(window, cx))
		};
		let icon = match (left, shown) {
			(true, true) => IconName::PanelLeftClose,
			(true, false) => IconName::PanelLeftOpen,
			(false, true) => IconName::PanelRightClose,
			(false, false) => IconName::PanelRightOpen,
		};
		self.button(name, icon, cx)
	}

	/// Details of the open file and how it is decoded, the size of the playlist, and a button
	/// for the panel at each side.
	fn render_status_bar(
		&self,
		window: &Window,
		cx: &mut Context<Self>,
	) -> impl IntoElement + use<> {
		let left = self.panel_button(true, window, cx);
		let right = self.panel_button(false, window, cx);
		let lit = self
			.library_is_shown(window, cx)
			.then_some(cx.theme().primary);
		let library = self
			.button("library", IconName::Library, cx)
			.label_color(lit);
		// Beside the button for the playlist.
		let (left, right) = if self.state.read(cx).settings.playlist_side == "left" {
			let left = h_flex().flex_none().child(left).child(library);
			(left, h_flex().flex_none().child(right))
		} else {
			let right = h_flex().flex_none().child(library).child(right);
			(h_flex().flex_none().child(left), right)
		};
		let theme = cx.theme().clone();
		let state = self.state.read(cx);
		let player = &state.player;
		let details = format::details(
			&player.video_codec,
			player.width,
			player.height,
			player.frame_rate,
			&player.audio_codec,
		);
		// Green when the graphics card decodes, amber when the processor does.
		let decoder =
			(player.has_file() && !player.video_codec.is_empty() && !player.decoder.is_empty())
				.then(|| match player.decoder.as_str() {
					"no" => ("● software decoding".to_owned(), theme.warning),
					name => (format!("● {name}"), theme.success),
				});
		// Green when the screen shows it in HDR.
		let kind = player.hdr_kind();
		let hdr = (!kind.is_empty()).then(|| {
			if state.hdr_active {
				(kind, theme.success)
			} else {
				(format!("{kind} → SDR"), theme.muted_foreground)
			}
		});
		// Only with exclusive output. Green when the card gets the file's own samples, amber when
		// something changes them.
		let quality = state.exclusive.quality.as_ref().map(|quality| {
			let color = match quality.kind {
				QualityKind::Perfect => theme.success,
				QualityKind::Direct => theme.muted_foreground,
				QualityKind::Changed => theme.warning,
			};
			(format!("● {}", quality.text), color)
		});
		let summary = playlists::summary(state.playlist());
		let speed =
			(player.speed != 1.0).then(|| (format!("{:.2}× speed", player.speed), theme.primary));

		h_flex()
			.flex_none()
			.h(px(STATUS_BAR_HEIGHT))
			.w_full()
			.px_1p5()
			.gap_3()
			.bg(theme.status_bar)
			.border_t_1()
			.border_color(theme.status_bar_border)
			.text_xs()
			.font_family(theme.mono_font_family.clone())
			.text_color(theme.muted_foreground)
			.child(left)
			.child(div().min_w_0().truncate().child(details))
			.children(
				[decoder, hdr, quality, speed]
					.into_iter()
					.flatten()
					.map(|(text, color)| div().flex_none().text_color(color).child(text)),
			)
			.child(div().flex_1())
			.child(div().flex_none().child(summary))
			.child(right)
	}

	/// The part of the window that the video shows through.
	fn render_video(&self, top: Pixels, cx: &mut Context<Self>) -> impl IntoElement + use<> {
		let theme = cx.theme().clone();
		let playing_title = self.state.update(cx, |state, _| state.playing_title());
		let state = self.state.read(cx);
		let message_size = px(state.settings.message_size as f32);
		let hint = if let Some(problem) = &state.problem {
			Some((problem.to_string(), theme.danger))
		} else if state.player.failed {
			Some(("This file could not be played".to_owned(), theme.danger))
		} else if state.player.has_file() {
			None
		} else {
			let text = match playing_title {
				Some(title) => state.with_shortcut(&format!("Play {title}"), "playPause"),
				None => state.with_shortcut("Open a video", "openFile"),
			};
			Some((text, theme.muted_foreground))
		};
		let message = state.message.clone().map(|text| {
			div()
				.absolute()
				.left(px(20.0))
				.top(top + px(20.0))
				.max_w_full()
				.px(px(10.0))
				.py(px(6.0))
				.bg(theme.background)
				.border_1()
				.border_color(theme.border)
				.corners_lg(&theme)
				.text_size(message_size)
				.truncate()
				.child(text)
		});
		// Below the window there is only black until the video thread has started, and nothing if
		// it couldn't.
		let has_video = self
			.state
			.update(cx, |state, _| state.video_mut().is_some());

		div()
			.id("video")
			.relative()
			.size_full()
			.overflow_hidden()
			.cursor(CursorStyle::Arrow)
			.when(!has_video, |video| video.bg(black()))
			.on_any_mouse_down(cx.listener(Self::mouse_down))
			.map(|video| {
				[
					MouseButton::Left,
					MouseButton::Middle,
					MouseButton::Right,
					MouseButton::Navigate(NavigationDirection::Back),
					MouseButton::Navigate(NavigationDirection::Forward),
				]
				.into_iter()
				.fold(video, |video, button| {
					video.on_mouse_up(button, cx.listener(Self::mouse_up))
				})
			})
			.on_scroll(cx.listener(Self::wheel))
			.child(video_hole(self.state.clone()))
			.children(hint.map(|(text, color)| {
				v_flex()
					.absolute()
					.inset_0()
					.px_6()
					.items_center()
					.justify_center()
					.text_sm()
					.text_center()
					.text_color(color)
					.child(text)
			}))
			.children(message)
	}
}

fn now_playing_width(content: Pixels) -> Pixels {
	px(NOW_PLAYING_WIDTH).min(content * WIDEST_PLAYLIST)
}

/// Nothing at all, but it keeps the video in the same place.
fn video_hole(state: Entity<AppState>) -> impl IntoElement {
	canvas(
		|_, _, _| {},
		move |bounds, (), window, cx| {
			let scale = window.scale_factor();
			state.update(cx, |state, _| {
				if let Some(video) = state.video_mut() {
					video.set_place(
						bounds.left().into(),
						bounds.top().into(),
						bounds.right().into(),
						bounds.bottom().into(),
						scale,
					);
				}
			});
		},
	)
	.absolute()
	.size_full()
}

/// Hears of every release of the left button, before anything else in the window.
fn drop_listener(workspace: Entity<Workspace>) -> impl IntoElement {
	canvas(
		|_, _, _| {},
		move |_, (), window, _| {
			window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
				if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
					workspace.update(cx, |workspace, cx| {
						workspace.files_dropped(event.position, window, cx);
					});
				}
			});
		},
	)
	.absolute()
}

/// GPUI reports the wheel as turning sideways while Shift is held. This undoes that.
fn upright(delta: ScrollDelta, shift: bool) -> ScrollDelta {
	match delta {
		_ if !shift => delta,
		ScrollDelta::Lines(lines) => ScrollDelta::Lines(Point {
			x: lines.y,
			y: lines.x,
		}),
		ScrollDelta::Pixels(pixels) => ScrollDelta::Pixels(Point {
			x: pixels.y,
			y: pixels.x,
		}),
	}
}

/// The paths as text. Names that aren't valid text can't be kept in playlists.
fn texts(paths: Vec<PathBuf>) -> Vec<String> {
	paths
		.into_iter()
		.filter_map(|path| path.into_os_string().into_string().ok())
		.collect()
}

/// What `shortcuts.rs` calls a mouse button.
fn button_name(button: MouseButton) -> &'static str {
	match button {
		MouseButton::Left => "Left",
		MouseButton::Middle => "Middle",
		MouseButton::Right => "Right",
		MouseButton::Navigate(NavigationDirection::Back) => "Back",
		MouseButton::Navigate(NavigationDirection::Forward) => "Forward",
	}
}

/// What `shortcuts.rs` calls the key held while scrolling.
fn held_name(held: Modifiers) -> &'static str {
	if held.alt {
		"Alt"
	} else if held.shift {
		"Shift"
	} else if held.control {
		"Ctrl"
	} else {
		""
	}
}

impl Render for Workspace {
	fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let theme = cx.theme().clone();
		let fullscreen = window.is_fullscreen();
		if !fullscreen {
			(self.top_shown, self.bottom_shown) = (false, false);
			self.library_over = OverVideo::default();
			self.playlist_over = OverVideo::default();
			self.now_playing_over = OverVideo::default();
		}
		let (top, bottom) = (
			// F10 also opens the menus in full screen.
			!fullscreen || self.top_shown || self.menu_bar.read(cx).is_open(),
			!fullscreen || self.bottom_shown,
		);
		let show_toolbar = self.state.read(cx).settings.show_toolbar;
		let show_library = self.library_is_shown(window, cx);
		let show_playlist = self.playlist_is_shown(window, cx);
		let show_now_playing = self.now_playing_is_shown(window, cx);
		self.menu_bar.update(cx, |menus, _| {
			menus.panels_shown = (show_library, show_playlist, show_now_playing);
		});
		if (!show_playlist && self.playlist.read(cx).has_focus(window, cx))
			|| (!show_library && self.library.read(cx).has_focus(window))
		{
			window.focus(&self.focus, cx);
		}
		// While nothing shows the time, the window isn't drawn again just because it changes.
		self.state.update(cx, |state, _| {
			state.position_visible = bottom || (top && show_toolbar) || show_playlist;
		});

		let top_bars = top.then(|| {
			v_flex()
				.flex_none()
				.w_full()
				.child(
					TitleBar::new()
						.on_title_click(about_dialog::open)
						.contents_width(self.menu_bar.read(cx).width())
						.child(self.menu_bar.clone()),
				)
				.when(show_toolbar, |bars| bars.child(self.render_toolbar(cx)))
		});
		let bottom_bars = bottom.then(|| {
			v_flex()
				.flex_none()
				.w_full()
				.child(self.render_seek_bar(window, cx))
				.child(self.render_status_bar(window, cx))
		});
		// In full screen the bars lie over the video, so messages move below them.
		let covered = if fullscreen && top {
			px(TOP_EDGE)
		} else {
			px(0.0)
		};
		let video = self.render_video(covered, cx);
		let frame = if fullscreen { 0.0 } else { 2.0 * SHADOW };
		let window_width = window.viewport_size().width - px(frame);
		let width = self.playlist_width(window_width, cx);
		let lists = (show_library || show_playlist)
			.then(|| self.render_lists(show_library, show_playlist, width, cx));
		let settings = &self.state.read(cx).settings;
		let on_left = settings.playlist_side == "left";
		let now_playing =
			show_now_playing.then(|| self.render_now_playing(now_playing_width(window_width), cx));

		let content = v_flex()
			.id("workspace")
			.key_context("Workspace")
			.track_focus(&self.focus)
			.relative()
			.size_full()
			.text_color(theme.foreground)
			.font_family(theme.font_family.clone())
			.text_size(theme.font_size)
			.on_key_down(cx.listener(Self::key_down))
			.on_mouse_move(cx.listener(Self::mouse_moved))
			.on_drag_move(cx.listener(Self::resize_playlist))
			.on_drag_move(cx.listener(Self::files_dragged))
			.child(drop_listener(cx.entity()));
		let over = |bars| div().absolute().left_0().w_full().occlude().children(bars);
		let content = if fullscreen {
			let toolbar = if show_toolbar { TOOLBAR_HEIGHT } else { 0.0 };
			let above = if top { TITLE_BAR_HEIGHT + toolbar } else { 0.0 };
			let below = if bottom {
				SEEK_BAR_HEIGHT + STATUS_BAR_HEIGHT
			} else {
				0.0
			};
			let at_side = |panel: Option<Div>, left: bool| {
				panel.map(|panel| {
					div()
						.absolute()
						.top(px(above))
						.bottom(px(below))
						.map(|side| if left { side.left_0() } else { side.right_0() })
						.occlude()
						.child(panel)
				})
			};
			content
				.child(video)
				.children(at_side(lists, on_left))
				.children(at_side(now_playing, !on_left))
				.child(over(top_bars).top_0())
				.child(over(bottom_bars).bottom_0())
		} else {
			content
				.children(top_bars)
				.child(
					div()
						.flex()
						.when(!on_left, Styled::flex_row_reverse)
						.flex_1()
						.min_h_0()
						.w_full()
						.children(lists)
						.child(div().flex_1().min_w_0().h_full().child(video))
						.children(now_playing),
				)
				.children(bottom_bars)
		};
		// A click that closes a menu should do nothing else, so a sheet catches it.
		let sheet = self.menu_bar.read(cx).is_open().then(|| {
			div()
				.absolute()
				.top(px(TITLE_BAR_HEIGHT))
				.bottom_0()
				.left_0()
				.w_full()
				.occlude()
		});
		content
			.children(sheet)
			.children(self.render_menu(cx))
			.child(self.overlay.clone())
	}
}

/// Lets the window show its keyboard focus before anything was clicked.
impl gpui::Focusable for Workspace {
	fn focus_handle(&self, _: &App) -> FocusHandle {
		self.focus.clone()
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::shortcuts::Shortcuts;

	#[test]
	fn the_mouse_names_match_the_shortcuts() {
		let known: Vec<_> = Shortcuts::mouse_inputs().map(|(name, _)| name).collect();
		for button in [MouseButton::Left, MouseButton::Middle, MouseButton::Right] {
			assert!(known.contains(&button_name(button)));
		}
		for held in [
			Modifiers::none(),
			Modifiers::alt(),
			Modifiers::shift(),
			Modifiers::control(),
		] {
			assert!(known.contains(&format!("{}WheelUp", held_name(held)).as_str()));
		}
	}

	#[test]
	fn a_panel_stays_while_the_mouse_is_over_it() {
		let mut panel = OverVideo::default();
		let mut shown_at = |depth: f32, on_hover, busy| {
			panel.follow_mouse(px(depth), px(260.0), on_hover, busy);
			panel.shown()
		};
		assert!(!shown_at(100.0, true, false));
		assert!(shown_at(5.0, true, false));
		assert!(shown_at(100.0, true, false));
		assert!(shown_at(300.0, true, true));
		assert!(!shown_at(300.0, true, false));
		assert!(!shown_at(5.0, false, false));

		// Opened with its key, it stays wherever the mouse goes.
		let mut panel = OverVideo::pin(true);
		panel.follow_mouse(px(900.0), px(260.0), true, false);
		assert!(panel.shown());
		assert!(!OverVideo::pin(false).shown());
	}

	#[test]
	fn the_wheel_also_works_with_shift() {
		let lines = |x, y| ScrollDelta::Lines(Point { x, y });
		assert_eq!(wheel_notches(&upright(lines(0.0, 3.0), false)), 1.0);
		assert_eq!(wheel_notches(&upright(lines(3.0, 0.0), true)), 1.0);
	}
}
