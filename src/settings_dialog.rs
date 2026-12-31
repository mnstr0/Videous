// SPDX-License-Identifier: GPL-3.0-or-later
// The list of themes is adapted from Audious (crates/audious-gui/src/settings_dialog.rs),
// Copyright (c) 2026 mnstr0, Apache-2.0.

//! The settings. Changes apply at once, and `AppState::tick` saves them.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gpui::{
	Anchor, AnyElement, App, AppContext, Context, Div, ElementId, Entity, FocusHandle,
	InteractiveElement, IntoElement, ParentElement, PathPromptOptions, ScrollHandle, SharedString,
	Stateful, StatefulInteractiveElement, Styled, Subscription, Window, div,
	prelude::FluentBuilder, px, rgb,
};

use crate::actions::ACTIONS;
use crate::settings::Settings;
use crate::shortcuts::Shortcuts;
use crate::sound_card::{self, Card};
use crate::state::{AppState, REPEAT_MODES};
use crate::ui::button::{Button, pressable};
use crate::ui::menu::{PopupMenu, PopupMenuItem};
use crate::ui::setting::{
	NumberFieldOptions, SettingField, SettingGroup, SettingItem, SettingPage,
	Settings as SettingsForm,
};
use crate::ui::text_input::{Input, InputEvent, InputState};
use crate::ui::{
	ActiveTheme, Corners, IconName, Swatches, WindowExt, h_flex, rems_from_px, v_flex,
};
use crate::{about_dialog, keys, theme};

/// The dialog covers this much of the window in both directions.
const SHARE: f32 = 0.75;
const SMALLEST: (f32, f32) = (560.0, 320.0);
/// Its title and padding.
const FRAME_HEIGHT: f32 = 72.0;
const THEME_LIST_HEIGHT: f32 = 230.0;

const SUBTITLE_COLORS: [(&str, u32); 6] = [
	("#ffffff", 0xffffff),
	("#c0c0c0", 0xc0c0c0),
	("#ffff00", 0xffff00),
	("#00ffff", 0x00ffff),
	("#00ff00", 0x00ff00),
	("#000000", 0x000000),
];

/// What the rows need. The dialog is drawn again and again, and this stays.
struct Shared {
	state: Entity<AppState>,
	themes: Vec<(&'static str, bool)>,
	theme_focus: Vec<FocusHandle>,
	theme_scroll: ScrollHandle,
	/// The theme that the keyboard is on.
	previewed: Cell<Option<usize>>,
	fonts: Vec<String>,
	audio_language: Entity<InputState>,
	subtitle_language: Entity<InputState>,
	subtitle_color: Entity<InputState>,
	border_color: Entity<InputState>,
	search: Entity<InputState>,
	/// A sound card, and whether it has a volume control of its own.
	volume_control: RefCell<(String, bool)>,
	/// The shortcut that is being changed.
	capture: RefCell<Option<Capture>>,
	/// The button that asks whether to go ahead.
	asking: Cell<Option<&'static str>>,
	_subscriptions: Vec<Subscription>,
}

type Ctx = Rc<Shared>;

/// Waits for a key press and gives that key to an action.
struct Capture {
	action: &'static str,
	/// The key to replace. Empty adds one.
	old: String,
	/// A pressed key that belongs to another action.
	taken: Option<String>,
	_listener: Subscription,
}

pub fn open(state: &Entity<AppState>, window: &mut Window, cx: &mut App) {
	let ctx = Rc::new(shared(state, window, cx));
	let shown = ctx.clone();
	window.open_dialog(cx, move |dialog, window, cx| {
		follow_theme_focus(&shown, window, cx);
		let size = window.viewport_size();
		let side = |length: f32, smallest: f32| (length * SHARE).max(smallest).min(length * 0.9);
		let width = side(size.width.into(), SMALLEST.0);
		let height = side(size.height.into(), SMALLEST.1);
		let closing = shown.clone();
		dialog
			.title("Settings")
			.w(px(width))
			.max_w(px(width))
			.on_close(move |_, cx| {
				closing.capture.take();
				restore_theme(&closing, cx);
			})
			.child(
				div()
					.w_full()
					.h(px((height - FRAME_HEIGHT).max(120.0)))
					.child(form(&shown, cx)),
			)
	});
	let settings = &state.read(cx).settings;
	let used = ctx
		.themes
		.iter()
		.position(|(name, _)| *name == settings.theme);
	if let Some(focus) = used.and_then(|index| ctx.theme_focus.get(index)) {
		window.focus(focus, cx);
	}
}

fn shared(state: &Entity<AppState>, window: &mut Window, cx: &mut App) -> Shared {
	let settings = state.read(cx).settings.clone();
	let themes = theme::names();
	let mut fonts: Vec<String> = ["sans-serif", "serif", "monospace"].map(Into::into).into();
	fonts.extend(cx.text_system().all_font_names());
	let mut subscriptions = Vec::new();
	let mut field =
		|text: &str, hint: &'static str, set: fn(&mut Settings, &str)| {
			let input = cx.new(|cx| {
				let mut input = InputState::new(cx).placeholder(hint);
				input.set_value(text, cx);
				input
			});
			let state = state.clone();
			subscriptions.push(
				window.subscribe(&input, cx, move |input, event, window, cx| match event {
					InputEvent::Change => {
						let text = input.read(cx).value().trim().to_owned();
						state.update(cx, |state, cx| {
							state.change_settings(|settings| set(settings, &text), cx);
						});
					}
					InputEvent::PressEnter { .. } | InputEvent::Escape => window.focus_next(cx),
				}),
			);
			input
		};
	let audio_language = field(&settings.audio_language, "Automatic", |settings, text| {
		text.clone_into(&mut settings.audio_language);
	});
	let subtitle_language = field(
		&settings.subtitle_language,
		"Automatic",
		|settings, text| {
			text.clone_into(&mut settings.subtitle_language);
		},
	);
	let subtitle_color = field(&settings.subtitle_color, "#ffffff", |settings, text| {
		if is_color(text) {
			settings.subtitle_color = text.to_lowercase();
		}
	});
	let border_color = field(
		&settings.subtitle_border_color,
		"#000000",
		|settings, text| {
			if is_color(text) {
				settings.subtitle_border_color = text.to_lowercase();
			}
		},
	);
	let search = field("", "Search for an action or a key", |_, _| {});
	Shared {
		state: state.clone(),
		theme_focus: themes
			.iter()
			.map(|_| cx.focus_handle().tab_stop(true))
			.collect(),
		themes,
		theme_scroll: ScrollHandle::new(),
		previewed: Cell::new(None),
		fonts,
		audio_language,
		subtitle_language,
		subtitle_color,
		border_color,
		search,
		volume_control: RefCell::default(),
		capture: RefCell::new(None),
		asking: Cell::new(None),
		_subscriptions: subscriptions,
	}
}

/// Whether the text is a color such as `#ffcc00`.
fn is_color(text: &str) -> bool {
	text.strip_prefix('#').is_some_and(|digits| {
		digits.len() == 6 && digits.chars().all(|digit| digit.is_ascii_hexdigit())
	})
}

fn form(ctx: &Ctx, cx: &App) -> SettingsForm {
	SettingsForm::new("videous-settings")
		.sidebar_width(rems_from_px(150.))
		.page(appearance(ctx, cx))
		.page(general(ctx, cx))
		.page(playback(ctx, cx))
		.page(library(ctx, cx))
		.page(playlist(ctx))
		.page(audio(ctx, cx))
		.page(subtitles(ctx, cx))
		.page(mouse(ctx))
		.page(shortcuts(ctx, cx))
		.page(
			SettingPage::new("About")
				.group(SettingGroup::new().item(SettingItem::render_in_page(about_dialog::body))),
		)
}

// Rows

fn change(ctx: &Ctx, cx: &mut App, change: impl FnOnce(&mut Settings)) {
	ctx.state
		.update(cx, |state, cx| state.change_settings(change, cx));
}

fn switch(
	ctx: &Ctx,
	title: &'static str,
	get: fn(&Settings) -> bool,
	set: fn(&mut Settings, bool),
) -> SettingItem {
	let (reader, writer) = (ctx.clone(), ctx.clone());
	SettingItem::new(
		title,
		SettingField::switch(
			move |cx| get(&reader.state.read(cx).settings),
			move |on, cx| change(&writer, cx, |settings| set(settings, on)),
		),
	)
}

fn number(
	ctx: &Ctx,
	title: &'static str,
	(min, max, step): (f64, f64, f64),
	get: fn(&Settings) -> f64,
	set: fn(&mut Settings, f64),
) -> SettingItem {
	let (reader, writer) = (ctx.clone(), ctx.clone());
	SettingItem::new(
		title,
		SettingField::number_input(
			NumberFieldOptions { min, max, step },
			move |cx| get(&reader.state.read(cx).settings),
			move |value, cx| change(&writer, cx, |settings| set(settings, value)),
		),
	)
}

fn choice(
	ctx: &Ctx,
	title: &'static str,
	options: &[(&'static str, &'static str)],
	get: fn(&Settings) -> &str,
	set: fn(&mut Settings, String),
) -> SettingItem {
	let (reader, writer) = (ctx.clone(), ctx.clone());
	SettingItem::new(
		title,
		SettingField::dropdown(
			options
				.iter()
				.map(|(id, label)| ((*id).into(), (*label).into()))
				.collect(),
			move |cx| get(&reader.state.read(cx).settings).to_owned().into(),
			move |id, cx| change(&writer, cx, |settings| set(settings, id.to_string())),
		),
	)
}

fn text(title: &'static str, input: &Entity<InputState>) -> SettingItem {
	let input = input.clone();
	SettingItem::new(
		title,
		SettingField::render(move |_, _| div().w(px(150.0)).child(Input::new(&input).small())),
	)
}

fn color(
	ctx: &Ctx,
	title: &'static str,
	input: &Entity<InputState>,
	get: fn(&Settings) -> &str,
) -> SettingItem {
	let (ctx, input) = (ctx.clone(), input.clone());
	SettingItem::new(
		title,
		SettingField::render(move |_, cx| {
			let value = get(&ctx.state.read(cx).settings);
			let chosen = SUBTITLE_COLORS.iter().position(|(name, _)| *name == value);
			let colors = SUBTITLE_COLORS
				.map(|(name, color)| (rgb(color).into(), name.into()))
				.to_vec();
			let field = input.clone();
			h_flex()
				.gap_2()
				.child(
					Swatches::new(colors)
						.when_some(chosen, Swatches::selected)
						// The field passes it on to the settings.
						.on_select(move |index, _, cx| {
							field.update(cx, |field, cx| {
								field.set_value(SUBTITLE_COLORS[index].0, cx);
							});
						}),
				)
				.child(div().w(px(90.0)).child(Input::new(&input).small()))
		}),
	)
}

fn button(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Button {
	Button::new(id).label(label).outline().small().focusable()
}

/// A button that asks once more before it does something that can't be undone.
fn careful_button(
	ctx: &Ctx,
	id: &'static str,
	label: &'static str,
	act: fn(&mut AppState, &mut Context<AppState>),
) -> impl IntoElement + use<> {
	let (ask, cancel, go) = (ctx.clone(), ctx.clone(), ctx.clone());
	let asking = ctx.asking.get() == Some(id);
	h_flex()
		.gap_2()
		.when(!asking, |row| {
			row.child(button(id, label).on_click(move |_, window, _| {
				ask.asking.set(Some(id));
				window.refresh();
			}))
		})
		.when(asking, |row| {
			row.child(div().text_sm().child("Are you sure?"))
				.child(button("sure-yes", "Yes").on_click(move |_, _, cx| {
					go.asking.set(None);
					go.state.update(cx, |state, cx| {
						act(state, cx);
						cx.notify();
					});
				}))
				.child(button("sure-no", "No").on_click(move |_, window, _| {
					cancel.asking.set(None);
					window.refresh();
				}))
		})
}

/// Asks for a folder with the desktop's own dialog, or for several at once.
fn ask_for_folder(ctx: &Ctx, cx: &mut App, multiple: bool, set: fn(&mut Settings, String)) {
	let chosen = cx.prompt_for_paths(PathPromptOptions {
		files: false,
		directories: true,
		multiple,
		prompt: Some("Choose".into()),
	});
	let state = ctx.state.clone();
	cx.spawn(async move |cx| {
		if let Ok(Ok(Some(paths))) = chosen.await {
			let paths = paths.iter().filter_map(|path| path.to_str());
			state.update(cx, |state, cx| {
				state.change_settings(
					|settings| paths.for_each(|path| set(settings, path.to_owned())),
					cx,
				);
			});
		}
	})
	.detach();
}

/// "A / D"
fn pair(ctx: &Ctx, cx: &App, back: &str, forward: &str) -> String {
	let state = ctx.state.read(cx);
	let keys: Vec<_> = [back, forward]
		.into_iter()
		.filter_map(|name| state.first_key(name))
		.collect();
	if keys.is_empty() {
		"In seconds.".to_owned()
	} else {
		format!("In seconds. {}", keys.join(" / "))
	}
}

// Pages

fn appearance(ctx: &Ctx, cx: &App) -> SettingPage {
	let list = ctx.clone();
	let mut retro = SettingGroup::new().title("Retro").item(
		switch(
			ctx,
			"Retro interface",
			|settings| settings.retro,
			|settings, on| settings.retro = on,
		)
		.description("Square corners, pixel icons and fixed-width text, like an old screen."),
	);
	if ctx.state.read(cx).settings.retro {
		retro = retro.item(ink(ctx));
	}
	SettingPage::new("Appearance")
		.group(
			SettingGroup::new()
				.title("Theme")
				.description(
					"Point at a theme, or move to it with W/S or the arrow keys, to try it. Click it \
					 or press F to use it.",
				)
				.item(SettingItem::render(move |window, cx| {
					theme_list(&list, window, cx)
				})),
		)
		.group(retro)
}

fn ink(ctx: &Ctx) -> SettingItem {
	let (ctx, step) = (ctx.clone(), ctx.clone());
	SettingItem::new(
		"Color",
		SettingField::render(move |_, cx| {
			let current = &ctx.state.read(cx).settings.ink;
			let chosen = theme::inks().position(|(name, _)| name == current);
			let writer = ctx.clone();
			Swatches::new(
				theme::inks()
					.map(|(name, color)| (color, name.into()))
					.collect(),
			)
			.when_some(chosen, Swatches::selected)
			.on_select(move |index, _, cx| set_ink(&writer, index, cx))
		}),
	)
	.description("One color on black. To use a theme's colors instead, choose a theme above.")
	.on_step(move |forward, cx| {
		let current = &step.state.read(cx).settings.ink;
		let count = theme::inks().count();
		let now = theme::inks().position(|(name, _)| name == current);
		let next = now.map_or(0, |now| (now + if forward { 1 } else { count - 1 }) % count);
		set_ink(&step, next, cx);
	})
}

fn set_ink(ctx: &Ctx, index: usize, cx: &mut App) {
	if let Some((name, _)) = theme::inks().nth(index) {
		change(ctx, cx, |settings| name.clone_into(&mut settings.ink));
	}
}

/// Moving through the list with the keyboard also tries the themes. The look changes after
/// this drawing, so that no picture is half in each theme.
fn follow_theme_focus(ctx: &Ctx, window: &Window, cx: &mut App) {
	let focused = ctx
		.theme_focus
		.iter()
		.position(|focus| focus.is_focused(window));
	if ctx.previewed.replace(focused) == focused {
		return;
	}
	let ctx = ctx.clone();
	match focused {
		Some(index) => {
			ctx.theme_scroll.scroll_to_item(index);
			// The theme in use may be hidden by one of the retro colors, which stays then.
			if ctx.themes[index].0 != ctx.state.read(cx).settings.theme {
				cx.defer(move |cx| preview_theme(&ctx, index, cx));
			} else {
				cx.defer(move |cx| restore_theme(&ctx, cx));
			}
		}
		None => cx.defer(move |cx| restore_theme(&ctx, cx)),
	}
}

fn preview_theme(ctx: &Ctx, index: usize, cx: &mut App) {
	let retro = ctx.state.read(cx).settings.retro;
	theme::apply(retro, "", ctx.themes[index].0, cx);
}

/// Goes back to the chosen look.
fn restore_theme(ctx: &Ctx, cx: &mut App) {
	let settings = ctx.state.read(cx).settings.clone();
	theme::apply(settings.retro, &settings.ink, &settings.theme, cx);
}

fn theme_list(ctx: &Ctx, window: &mut Window, cx: &mut App) -> AnyElement {
	let look = cx.theme().clone();
	let settings = &ctx.state.read(cx).settings;
	let uses_ink = settings.retro && theme::is_ink(&settings.ink);
	let used = (!uses_ink).then(|| settings.theme.clone());
	let rows: Vec<_> = (0..ctx.themes.len())
		.map(|index| theme_row(ctx, index, used.as_deref(), window, cx))
		.collect();
	let leave = ctx.clone();
	// The border and padding are around the list, not on it, or they would cut off the ring of a
	// row at its edge.
	div()
		.w_full()
		.h(px(THEME_LIST_HEIGHT))
		.p_1()
		.corners_md(&look)
		.border_1()
		.border_color(look.border)
		.child(
			v_flex()
				.id("themes")
				.size_full()
				.overflow_y_scroll()
				.track_scroll(&ctx.theme_scroll)
				.gap_0p5()
				.on_hover(move |over, _, cx| {
					if !over {
						restore_theme(&leave, cx);
					}
				})
				.children(rows),
		)
		.into_any_element()
}

fn theme_row(
	ctx: &Ctx,
	index: usize,
	used: Option<&str>,
	window: &Window,
	cx: &App,
) -> Stateful<Div> {
	let look = cx.theme();
	let (name, dark) = ctx.themes[index];
	let (hover, click) = (ctx.clone(), ctx.clone());
	let row = h_flex()
		.id(("theme", index))
		.w_full()
		.gap_2()
		.px_2()
		.py_1()
		.corners_sm(look)
		.text_sm()
		.cursor_pointer()
		.map(|row| {
			if used == Some(name) {
				row.bg(look.list_active)
			} else {
				let color = look.list_hover;
				row.hover(move |row| row.bg(color))
			}
		})
		.child(div().flex_1().min_w_0().truncate().child(name))
		.child(
			div()
				.text_xs()
				.text_color(look.muted_foreground)
				.child(if dark { "dark" } else { "light" }),
		)
		.on_hover(move |over, _, cx| {
			if *over {
				preview_theme(&hover, index, cx);
			}
		});
	pressable(
		row,
		&ctx.theme_focus[index],
		move |_, cx| {
			change(&click, cx, |settings| {
				name.clone_into(&mut settings.theme);
				settings.ink.clear();
			});
			// Nothing may have changed, and then the preview is still there.
			restore_theme(&click, cx);
		},
		window,
		cx,
	)
}

fn general(ctx: &Ctx, cx: &App) -> SettingPage {
	let settings = &ctx.state.read(cx).settings;
	let folder = if settings.screenshot_folder.is_empty() {
		"Your Pictures folder".to_owned()
	} else {
		settings.screenshot_folder.clone()
	};
	let has_folder = !settings.screenshot_folder.is_empty();
	let (forget, choose) = (ctx.clone(), ctx.clone());
	SettingPage::new("General")
		.group(
			SettingGroup::new()
				.title("Window")
				.item(
					switch(
						ctx,
						"Show the toolbar",
						|settings| settings.show_toolbar,
						|settings, on| settings.show_toolbar = on,
					)
					.description("The bar with the play button, the title and the volume."),
				)
				.item(switch(
					ctx,
					"Remember the window's size",
					|settings| settings.remember_window,
					|settings, on| settings.remember_window = on,
				))
				.item(
					switch(
						ctx,
						"Start in full screen",
						|settings| settings.start_fullscreen,
						|settings, on| settings.start_fullscreen = on,
					)
					.description("When a video is opened from the file manager or a terminal."),
				),
		)
		.group(
			SettingGroup::new()
				.title("Recent files")
				.item(number(
					ctx,
					"Files in the \"Open Recent\" menu",
					(0.0, 30.0, 1.0),
					|settings| settings.recent_files.into(),
					|settings, value| settings.recent_files = value as i32,
				))
				.item(
					SettingItem::new(
						"Forget all played files",
						SettingField::render(move |_, _| {
							careful_button(&forget, "forget", "Forget…", |state, _| {
								state.history.clear();
							})
						}),
					)
					.description("Also forgets where you stopped watching."),
				),
		)
		.group(
			SettingGroup::new()
				.title("Messages over the video")
				.item(
					switch(
						ctx,
						"Show messages",
						|settings| settings.show_messages,
						|settings, on| settings.show_messages = on,
					)
					.description("Such as the new volume or the time after a jump."),
				)
				.item(
					number(
						ctx,
						"Text size",
						(12.0, 72.0, 2.0),
						|settings| settings.message_size.into(),
						|settings, value| settings.message_size = value as i32,
					)
					.disabled(!settings.show_messages),
				),
		)
		.group(
			SettingGroup::new()
				.title("Screenshots")
				.item(
					SettingItem::new(
						"Folder",
						SettingField::render(move |_, _| {
							let (reset, choose) = (choose.clone(), choose.clone());
							h_flex()
								.gap_2()
								.when(has_folder, |row| {
									row.child(button("folder-reset", "Reset").on_click(
										move |_, _, cx| {
											change(&reset, cx, |settings| {
												settings.screenshot_folder.clear();
											});
										},
									))
								})
								.child(button("folder", "Choose…").on_click(move |_, _, cx| {
									ask_for_folder(&choose, cx, false, |settings, path| {
										settings.screenshot_folder = path;
									});
								}))
						}),
					)
					.description(folder),
				)
				.item(choice(
					ctx,
					"File type",
					&[("png", "PNG"), ("jpg", "JPEG"), ("webp", "WebP")],
					|settings| &settings.screenshot_format,
					|settings, value| settings.screenshot_format = value,
				)),
		)
}

fn playback(ctx: &Ctx, cx: &App) -> SettingPage {
	SettingPage::new("Playback")
		.group(
			SettingGroup::new().title("Decoding").item(
				choice(
					ctx,
					"Hardware decoding",
					&[
						("auto-safe", "Automatic"),
						("auto-copy", "Compatible"),
						("vaapi", "AMD, Intel (VA-API)"),
						("nvdec", "NVIDIA (NVDEC)"),
						("vdpau", "Older NVIDIA (VDPAU)"),
						("no", "Off (processor)"),
					],
					|settings| &settings.hardware_decoding,
					|settings, value| settings.hardware_decoding = value,
				)
				.description(
					"Lets the graphics card do the work. The status bar shows what is in use. Try \
					 \"Compatible\" if the picture looks wrong.",
				),
			),
		)
		.group(
			SettingGroup::new().title("Picture").item(
				switch(
					ctx,
					"HDR",
					|settings| settings.hdr,
					|settings, on| settings.hdr = on,
				)
				.description(
					"Shows HDR videos with their full brightness and colors while the screen is in \
					 HDR mode. Otherwise they are converted to normal colors.",
				),
			),
		)
		.group(
			SettingGroup::new()
				.title("Jumping")
				.item(
					number(
						ctx,
						"Small step",
						(1.0, 600.0, 1.0),
						|settings| settings.small_step.into(),
						|settings, value| settings.small_step = value as i32,
					)
					.description(pair(
						ctx,
						cx,
						"seekBackwardSmall",
						"seekForwardSmall",
					)),
				)
				.item(
					number(
						ctx,
						"Medium step",
						(1.0, 600.0, 1.0),
						|settings| settings.medium_step.into(),
						|settings, value| settings.medium_step = value as i32,
					)
					.description(pair(
						ctx,
						cx,
						"seekBackwardMedium",
						"seekForwardMedium",
					)),
				)
				.item(
					number(
						ctx,
						"Big step",
						(1.0, 600.0, 5.0),
						|settings| settings.big_step.into(),
						|settings, value| settings.big_step = value as i32,
					)
					.description(pair(
						ctx,
						cx,
						"seekBackwardBig",
						"seekForwardBig",
					)),
				),
		)
		.group(
			SettingGroup::new()
				.title("Seek bar")
				.item(
					switch(
						ctx,
						"Preview pictures",
						|settings| settings.show_preview,
						|settings, on| settings.show_preview = on,
					)
					.description("Shows what the video looks like at the time under the mouse."),
				)
				.item(number(
					ctx,
					"Picture width",
					(100.0, 600.0, 20.0),
					|settings| settings.preview_width.into(),
					|settings, value| settings.preview_width = value as i32,
				)),
		)
		.group(
			SettingGroup::new()
				.title("Files")
				.item(
					switch(
						ctx,
						"Continue where you stopped",
						|settings| settings.resume_position,
						|settings, on| settings.resume_position = on,
					)
					.description("Opens a file at the time you left it."),
				)
				.item(
					switch(
						ctx,
						"Pause while the window is hidden",
						|settings| settings.pause_when_hidden,
						|settings, on| settings.pause_when_hidden = on,
					)
					.description("Such as when it is minimized."),
				),
		)
}

fn library(ctx: &Ctx, cx: &App) -> SettingPage {
	let add = ctx.clone();
	let mut folders = SettingGroup::new()
		.title("Video folders")
		.description(
			"The library shows these folders and everything inside them. Your files are not changed.",
		)
		.item(SettingItem::new(
			"Add a library",
			SettingField::render(move |_, _| {
				let ctx = add.clone();
				button("add-library", "Add…").on_click(move |_, _, cx| {
					ask_for_folder(&ctx, cx, true, |settings, path| settings.add_library(&path));
				})
			}),
		));
	let libraries = &ctx.state.read(cx).settings.library_folders;
	for (index, folder) in libraries.iter().enumerate() {
		let (ctx, path) = (ctx.clone(), folder.clone());
		folders = folders.item(SettingItem::new(
			folder.clone(),
			SettingField::render(move |_, _| {
				let (ctx, path) = (ctx.clone(), path.clone());
				button(("remove-library", index), "Remove").on_click(move |_, _, cx| {
					change(&ctx, cx, |settings| settings.remove_library(&path));
				})
			}),
		));
	}
	SettingPage::new("Library").group(folders).group(
		SettingGroup::new().title("Panel").item(
			switch(
				ctx,
				"Show the library",
				|settings| settings.show_library,
				|settings, on| settings.show_library = on,
			)
			.description("Above the playlist, or alone while the playlist is hidden."),
		),
	)
}

fn playlist(ctx: &Ctx) -> SettingPage {
	let (reader, writer) = (ctx.clone(), ctx.clone());
	SettingPage::new("Playlist")
		.group(
			SettingGroup::new()
				.title("Playing")
				.item(
					choice(
						ctx,
						"Repeat",
						&REPEAT_MODES,
						|settings| &settings.repeat,
						|settings, value| settings.repeat = value,
					)
					.description("What happens when a file ends."),
				)
				.item(
					SettingItem::new(
						"Shuffle",
						SettingField::switch(
							move |cx| reader.state.read(cx).settings.shuffle,
							move |_, cx| {
								writer
									.state
									.update(cx, |state, cx| state.run("shuffle", cx));
							},
						),
					)
					.description("Plays the files in a random order, each one once."),
				)
				.item(
					switch(
						ctx,
						"Load the whole folder",
						|settings| settings.load_siblings,
						|settings, on| settings.load_siblings = on,
					)
					.description(
						"Opening one file also lists the other videos and music in its folder.",
					),
				),
		)
		.group(
			SettingGroup::new()
				.title("Panels")
				.item(choice(
					ctx,
					"Library and playlist side",
					&[("left", "Left"), ("right", "Right")],
					|settings| &settings.playlist_side,
					|settings, value| settings.playlist_side = value,
				))
				.item(
					switch(
						ctx,
						"Open at the edge in full screen",
						|settings| settings.playlist_on_hover,
						|settings, on| settings.playlist_on_hover = on,
					)
					.description(
						"The library, the playlist and Now Playing show when the mouse touches their side.",
					),
				),
		)
}

/// The cards that are connected now.
fn card_choice(ctx: &Ctx, cx: &App) -> SettingItem {
	let cards = sound_card::cards();
	let chosen = &ctx.state.read(cx).settings.sound_card;
	let card = if chosen.is_empty() {
		sound_card::suggested(&cards)
	} else {
		cards.iter().find(|card| card.selector() == *chosen)
	};
	let used = card.map_or_else(|| chosen.clone(), Card::selector);
	let mut options: Vec<_> = cards
		.iter()
		.map(|card| (card.selector().into(), card.name.clone().into()))
		.collect();
	if card.is_none() && !used.is_empty() {
		options.push((used.clone().into(), used.clone().into()));
	}
	// The dialog is drawn again and again, so the card is only asked when another one is chosen.
	let mut asked = ctx.volume_control.borrow_mut();
	if asked.0 != used {
		*asked = (used.clone(), card.is_some_and(Card::has_volume_control));
	}
	let description = if card.is_none() {
		"This card is not connected."
	} else if asked.1 {
		"The volume bar moves this card's own volume control, which keeps the samples as they are."
	} else {
		"This card has no volume control of its own. Only a volume of 100% keeps the samples as \
		 they are."
	};
	let writer = ctx.clone();
	SettingItem::new(
		"Sound card",
		SettingField::dropdown(
			options,
			move |_| used.clone().into(),
			move |id, cx| change(&writer, cx, |settings| settings.sound_card = id.to_string()),
		),
	)
	.description(description)
}

fn audio(ctx: &Ctx, cx: &App) -> SettingPage {
	SettingPage::new("Audio")
		.group(
			SettingGroup::new()
				.title("Exclusive output (ALSA)")
				.item(
					switch(
						ctx,
						"Exclusive output",
						|settings| settings.exclusive,
						|settings, on| settings.exclusive = on,
					)
					.description(
						"Plays straight to the sound card, so that a DAC gets the file's own samples \
					 (bit-perfect). While a file plays, other apps can't use the card and the \
					 desktop's volume has no effect on it. They get it back when you stop, or \
					 pause and switch to another window.",
					),
				)
				.item(card_choice(ctx, cx)),
		)
		.group(
			SettingGroup::new()
				.title("Sound")
				.item(
					number(
						ctx,
						"Volume step",
						(1.0, 25.0, 1.0),
						|settings| settings.volume_step.into(),
						|settings, value| settings.volume_step = value as i32,
					)
					.description("In percent. For the keys and the mouse wheel."),
				)
				.item(text("Preferred language", &ctx.audio_language).description(
					"Language codes, best first, such as en,ja. Used from the next file. Leave it \
					 empty to let the file decide.",
				)),
		)
}

fn subtitles(ctx: &Ctx, cx: &App) -> SettingPage {
	let add = ctx.clone();
	let mut choosing = SettingGroup::new()
		.title("Choosing")
		.description("These are used from the next file you open.")
		.item(
			switch(
				ctx,
				"Show subtitles",
				|settings| settings.show_subtitles,
				|settings, on| settings.show_subtitles = on,
			)
			.description("Turns them on when a file has them."),
		)
		.item(
			text("Preferred language", &ctx.subtitle_language)
				.description("Language codes, best first, such as en,ja."),
		)
		.item(
			SettingItem::new(
				"More folders to search",
				SettingField::render(move |_, _| {
					let ctx = add.clone();
					button("add-folder", "Add…").on_click(move |_, _, cx| {
						ask_for_folder(&ctx, cx, true, |settings, path| {
							if !settings.subtitle_folders.contains(&path) {
								settings.subtitle_folders.push(path);
							}
						});
					})
				}),
			)
			.description("The video's own folder is always searched."),
		);
	let folders = &ctx.state.read(cx).settings.subtitle_folders;
	for (index, folder) in folders.iter().enumerate() {
		let (ctx, path) = (ctx.clone(), folder.clone());
		choosing = choosing.item(SettingItem::new(
			folder.clone(),
			SettingField::render(move |_, _| {
				let (ctx, path) = (ctx.clone(), path.clone());
				button(("remove-folder", index), "Remove").on_click(move |_, _, cx| {
					change(&ctx, cx, |settings| {
						settings.subtitle_folders.retain(|folder| *folder != path);
					});
				})
			}),
		));
	}
	let fonts = ctx
		.fonts
		.iter()
		.map(|font| (font.clone().into(), font.clone().into()))
		.collect();
	let (reader, writer) = (ctx.clone(), ctx.clone());
	SettingPage::new("Subtitles").group(choosing).group(
		SettingGroup::new()
			.title("Look")
			.description("Subtitles that bring their own style keep it.")
			.item(SettingItem::new(
				"Font",
				SettingField::scrollable_dropdown(
					fonts,
					move |cx| reader.state.read(cx).settings.subtitle_font.clone().into(),
					move |font, cx| {
						change(&writer, cx, |settings| {
							settings.subtitle_font = font.to_string();
						});
					},
				),
			))
			.item(number(
				ctx,
				"Size",
				(10.0, 150.0, 2.0),
				|settings| settings.subtitle_size.into(),
				|settings, value| settings.subtitle_size = value as i32,
			))
			.item(color(ctx, "Color", &ctx.subtitle_color, |settings| {
				&settings.subtitle_color
			}))
			.item(color(ctx, "Border color", &ctx.border_color, |settings| {
				&settings.subtitle_border_color
			}))
			.item(number(
				ctx,
				"Border width",
				(0.0, 10.0, 0.5),
				|settings| settings.subtitle_border_size,
				|settings, value| settings.subtitle_border_size = value,
			)),
	)
}

fn mouse(ctx: &Ctx) -> SettingPage {
	let mut group = SettingGroup::new()
		.title("Over the video")
		.description("What the mouse does while it is over the picture.");
	for (input, title) in Shortcuts::mouse_inputs() {
		let (reader, writer, texts) = (ctx.clone(), ctx.clone(), ctx.clone());
		group = group.item(SettingItem::new(
			title,
			SettingField::render(move |_, cx| {
				let state = texts.state.read(cx);
				let action = reader.state.read(cx).shortcuts.mouse_action(input);
				let label = if action.is_empty() {
					"Nothing".to_owned()
				} else {
					state.action_text(&action)
				};
				let writer = writer.clone();
				Button::new(input)
					.label(label)
					.trailing_icon(IconName::ChevronDown)
					.outline()
					.small()
					.focusable()
					.dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _, cx| {
						mouse_choices(&writer, input, menu, cx)
					})
			}),
		));
	}
	let reset = ctx.clone();
	group = group.item(SettingItem::new(
		"Give everything its usual action",
		SettingField::render(move |_, _| {
			careful_button(&reset, "reset-mouse", "Reset…", |state, cx| {
				state.change_shortcuts(Shortcuts::reset_mouse, cx);
			})
		}),
	));
	SettingPage::new("Mouse").group(group)
}

/// Every action that the mouse can have.
fn mouse_choices(ctx: &Ctx, input: &'static str, menu: PopupMenu, cx: &App) -> PopupMenu {
	let state = ctx.state.read(cx);
	let current = state.shortcuts.mouse_action(input);
	let names = std::iter::once("").chain(ACTIONS.iter().map(|action| action.name));
	names.fold(menu.max_height(px(300.0)), |menu, name| {
		let label = if name.is_empty() {
			"Nothing".to_owned()
		} else {
			state.action_text(name)
		};
		let ctx = ctx.clone();
		menu.item(
			PopupMenuItem::new(label)
				.checked(name == current)
				.on_click(move |_, cx| {
					ctx.state.update(cx, |state, cx| {
						state.change_shortcuts(
							|shortcuts| shortcuts.set_mouse_action(input, name.to_owned()),
							cx,
						);
					});
				}),
		)
	})
}

fn shortcuts(ctx: &Ctx, cx: &App) -> SettingPage {
	let state = ctx.state.read(cx);
	let wanted = ctx.search.read(cx).value().trim().to_lowercase();
	let search = ctx.search.clone();
	let reset = ctx.clone();
	let mut group = SettingGroup::new()
		.description("Click a key to change or remove it, or + to add another.")
		.item(SettingItem::render(move |_, _| {
			Input::new(&search).small().cleanable(true)
		}));
	for action in ACTIONS {
		let title = state.action_text(action.name);
		let found = |text: &str| text.to_lowercase().contains(&wanted);
		if !found(&title)
			&& !state
				.shortcuts
				.keys(action.name)
				.iter()
				.any(|key| found(key) || found(&keys::label(key)))
		{
			continue;
		}
		let (ctx, name) = (ctx.clone(), action.name);
		group = group.item(SettingItem::new(
			title,
			SettingField::render(move |_, cx| shortcut_field(&ctx, name, cx)),
		));
	}
	group = group.item(SettingItem::new(
		"Give every action its usual keys",
		SettingField::render(move |_, _| {
			careful_button(&reset, "reset-keys", "Reset…", |state, cx| {
				state.change_shortcuts(Shortcuts::reset_all_keys, cx);
			})
		}),
	));
	SettingPage::new("Shortcuts").group(group)
}

/// The keys of an action, or what to do while one of them is being changed.
fn shortcut_field(ctx: &Ctx, name: &'static str, cx: &App) -> AnyElement {
	let row = h_flex().gap_2().flex_wrap().justify_end();
	let state = ctx.state.read(cx);
	let capture = ctx.capture.borrow();
	if let Some(capture) = capture.as_ref().filter(|capture| capture.action == name) {
		let words = match &capture.taken {
			Some(key) => {
				let owner = state.shortcuts.owner(key).unwrap_or_default();
				format!(
					"{} is the key for \"{}\"",
					keys::label(key),
					state.action_text(owner)
				)
			}
			None => "Press the new key, or Esc to cancel".to_owned(),
		};
		let cancel = ctx.clone();
		return row
			.child(div().text_sm().child(words))
			.children(capture.taken.clone().map(|key| {
				let ctx = ctx.clone();
				button("take-key", format!("Take {}", keys::label(&key)))
					.on_click(move |_, _, cx| finish_capture(&ctx, &key, cx))
			}))
			.when(capture.taken.is_none() && !capture.old.is_empty(), |row| {
				let ctx = ctx.clone();
				row.child(
					button(
						"remove-key",
						format!("Remove {}", keys::label(&capture.old)),
					)
					.on_click(move |_, _, cx| finish_capture(&ctx, "", cx)),
				)
			})
			.child(
				button("cancel-key", "Cancel").on_click(move |_, window, _| {
					cancel.capture.take();
					window.refresh();
				}),
			)
			.into_any_element();
	}
	let reset = ctx.clone();
	row.when(state.shortcuts.has_changed_keys(name), |row| {
		row.child(
			button(SharedString::from(format!("{name}-reset")), "Reset").on_click(
				move |_, _, cx| {
					reset.state.update(cx, |state, cx| {
						state.change_shortcuts(|shortcuts| shortcuts.reset_keys(name), cx);
					});
				},
			),
		)
	})
	.children(
		state
			.shortcuts
			.keys(name)
			.into_iter()
			.chain([String::new()])
			.enumerate()
			.map(|(index, key)| {
				let ctx = ctx.clone();
				let label = if key.is_empty() {
					"+".to_owned()
				} else {
					keys::label(&key)
				};
				button(SharedString::from(format!("{name}-{index}")), label).on_click(
					move |_, window, cx| start_capture(&ctx, name, key.clone(), window, cx),
				)
			}),
	)
	.into_any_element()
}

/// The next key press goes to this instead of the dialog.
fn start_capture(ctx: &Ctx, action: &'static str, old: String, window: &mut Window, cx: &mut App) {
	let weak = Rc::downgrade(ctx);
	let listener = cx.intercept_keystrokes(move |event, window, cx| {
		let Some(ctx) = weak.upgrade() else {
			return;
		};
		// Once the key is known, the keyboard is for the buttons again.
		if ctx
			.capture
			.borrow()
			.as_ref()
			.is_none_or(|capture| capture.taken.is_some())
		{
			return;
		}
		cx.stop_propagation();
		let key = keys::text(&event.keystroke);
		let owner = ctx.state.read(cx).shortcuts.owner(&key);
		if key == "escape" {
			// Not from inside the listener itself, which this drops.
			cx.defer(move |cx| {
				ctx.capture.take();
				cx.refresh_windows();
			});
		} else if owner.is_none() || owner == Some(action) {
			cx.defer(move |cx| finish_capture(&ctx, &key, cx));
		} else {
			if let Some(capture) = ctx.capture.borrow_mut().as_mut() {
				capture.taken = Some(key);
			}
			window.refresh();
		}
	});
	ctx.capture.replace(Some(Capture {
		action,
		old,
		taken: None,
		_listener: listener,
	}));
	window.refresh();
}

/// An empty key removes the old one.
fn finish_capture(ctx: &Ctx, key: &str, cx: &mut App) {
	if let Some(capture) = ctx.capture.take() {
		ctx.state.update(cx, |state, cx| {
			state.change_shortcuts(
				|shortcuts| shortcuts.replace_key(capture.action, &capture.old, key),
				cx,
			);
		});
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn colors_need_six_digits() {
		assert!(is_color("#ffCC00"));
		for wrong in ["", "#", "#fff", "ffcc00", "#ggcc00", "#ffcc00ff"] {
			assert!(!is_color(wrong), "{wrong}");
		}
	}

	#[test]
	fn subtitle_colors_match_their_names() {
		for (name, color) in SUBTITLE_COLORS {
			assert_eq!(name, format!("#{color:06x}"));
		}
	}
}
