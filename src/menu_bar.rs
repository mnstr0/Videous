// SPDX-License-Identifier: GPL-3.0-or-later
// Adapted from Audious (crates/audious-gui/src/menu_bar.rs), Copyright (c) 2026 mnstr0, Apache-2.0.

//! The menus in the title bar.
//!
//! A click on a title opens its menu, and another click closes it. While one is open, pointing
//! at another title or pressing A/D or the left and right arrow keys changes to that menu. F10
//! opens the first one.

use std::cell::Cell;
use std::path::Path;
use std::rc::Rc;

use gpui::{
	Anchor, AnyElement, App, Context, DismissEvent, Entity, FocusHandle, Focusable,
	InteractiveElement, IntoElement, MouseButton, ParentElement, Pixels, Render,
	StatefulInteractiveElement, Styled, Subscription, WeakEntity, Window, actions, anchored,
	canvas, deferred, div, prelude::FluentBuilder, px,
};

use crate::player::Track;
use crate::state::AppState;
use crate::ui::button::Button;
use crate::ui::h_flex;
use crate::ui::keys::bind;
use crate::ui::menu::{PopupMenu, PopupMenuItem};
use crate::ui::window_frame::SHADOW;
use crate::workspace::Workspace;

actions!(videous_menu_bar, [PreviousMenu, NextMenu]);

/// An open menu sits inside this key context, so the keys below reach the bar.
const CONTEXT: &str = "VideousMenuBar";

pub fn init(cx: &mut App) {
	cx.bind_keys([
		bind("a", PreviousMenu, Some(CONTEXT)),
		bind("left", PreviousMenu, Some(CONTEXT)),
		bind("d", NextMenu, Some(CONTEXT)),
		bind("right", NextMenu, Some(CONTEXT)),
	]);
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
	File,
	Playback,
	Audio,
	Subtitles,
	View,
	About,
	/// The files played lately. It opens in the place of the File menu.
	Recent,
}

impl Kind {
	/// The menus with a title, from left to right.
	const TITLED: [Kind; 6] = [
		Kind::File,
		Kind::Playback,
		Kind::Audio,
		Kind::Subtitles,
		Kind::View,
		Kind::About,
	];

	/// The menu whose title this one hangs from.
	fn titled(self) -> Kind {
		if self == Kind::Recent {
			Kind::File
		} else {
			self
		}
	}

	fn title(self) -> &'static str {
		match self {
			Kind::File | Kind::Recent => "File",
			Kind::Playback => "Playback",
			Kind::Audio => "Audio",
			Kind::Subtitles => "Subtitles",
			Kind::View => "View",
			Kind::About => "About",
		}
	}

	/// The menu beside this one. It goes round at the ends.
	fn neighbor(self, forward: bool) -> Kind {
		let count = Self::TITLED.len();
		let index = Self::TITLED
			.iter()
			.position(|kind| *kind == self.titled())
			.unwrap_or(0);
		let step = if forward { 1 } else { count - 1 };
		Self::TITLED[(index + step) % count]
	}
}

struct OpenMenu {
	kind: Kind,
	popup: Entity<PopupMenu>,
	_closing: Subscription,
}

pub struct MenuBar {
	state: Entity<AppState>,
	workspace: WeakEntity<Workspace>,
	/// Gets the keyboard back when a menu closes.
	focus: FocusHandle,
	open: Option<OpenMenu>,
	/// How wide the titles are together, for the title bar.
	width: Rc<Cell<Pixels>>,
	/// Whether the library, the playlist and Now Playing are on screen, which the settings don't say in full
	/// screen. The workspace keeps this up to date.
	pub panels_shown: (bool, bool, bool),
}

impl MenuBar {
	pub fn new(
		state: Entity<AppState>,
		workspace: WeakEntity<Workspace>,
		focus: FocusHandle,
	) -> Self {
		Self {
			state,
			workspace,
			focus,
			open: None,
			width: Rc::default(),
			panels_shown: (false, false, false),
		}
	}

	pub fn width(&self) -> Rc<Cell<Pixels>> {
		self.width.clone()
	}

	pub fn is_open(&self) -> bool {
		self.open.is_some()
	}

	/// Opens the first menu, ready for the keyboard, or closes the open one.
	pub fn toggle_from_keyboard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
		if self.is_open() {
			self.close(window, cx);
		} else {
			self.show(Kind::File, true, window, cx);
		}
	}

	fn step(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
		if let Some(open) = &self.open {
			self.show(open.kind.neighbor(forward), true, window, cx);
		}
	}

	/// Whether this title's menu is open.
	fn shows(&self, title: Kind) -> bool {
		self.open
			.as_ref()
			.is_some_and(|open| open.kind.titled() == title)
	}

	/// Opens a menu in the place of the open one. The entries are made each time, so they are
	/// up to date.
	fn show(
		&mut self,
		kind: Kind,
		from_keyboard: bool,
		window: &mut Window,
		cx: &mut Context<Self>,
	) {
		let groups = self.groups(kind, cx);
		let tallest = window.viewport_size().height - px(2.0 * SHADOW + 60.0);
		let focus = self.focus.clone();
		let popup = PopupMenu::build(window, cx, |menu, _, _| {
			let menu = menu.action_context(focus).max_height(tallest);
			fill(menu, groups)
		});
		let closing = cx.subscribe_in(
			&popup,
			window,
			|this, popup, _: &DismissEvent, window, cx| {
				// It may have been replaced by another menu already.
				if this.open.as_ref().is_some_and(|open| open.popup == *popup) {
					this.close(window, cx);
				}
			},
		);
		if from_keyboard {
			popup.update(cx, |menu, _| menu.select_first());
		}
		window.focus(&popup.focus_handle(cx), cx);
		self.open = Some(OpenMenu {
			kind,
			popup,
			_closing: closing,
		});
		cx.notify();
	}

	fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
		if let Some(open) = self.open.take() {
			// An entry may have opened something that has the keyboard now.
			if open.popup.focus_handle(cx).is_focused(window) || window.focused(cx).is_none() {
				window.focus(&self.focus, cx);
			}
		}
		cx.notify();
	}

	// The entries

	fn groups(&self, kind: Kind, cx: &mut Context<Self>) -> Vec<Vec<PopupMenuItem>> {
		let state = self.state.read(cx);
		let item = |name| action_item(state, &self.workspace, name);
		let items =
			|names: &[&'static str]| names.iter().map(|name| item(name)).collect::<Vec<_>>();
		let player = &state.player;
		match kind {
			Kind::File => {
				let bar = cx.entity().downgrade();
				let recent = PopupMenuItem::new("Open Recent…")
					.disabled(self.recent_files(cx).is_empty())
					.on_click(move |window, cx| {
						let _ = bar.update(cx, |bar, cx| {
							bar.show(Kind::Recent, true, window, cx);
						});
					});
				let mut open = items(&["openFile", "openFolder"]);
				open.push(recent);
				vec![
					open,
					items(&["addLibrary"]),
					items(&["settings"]),
					items(&["quit"]),
				]
			}
			Kind::Recent => vec![
				self.recent_files(cx)
					.into_iter()
					.map(|path| {
						let state = self.state.clone();
						let name = Path::new(&path)
							.file_name()
							.map_or_else(|| path.clone(), |name| name.to_string_lossy().into());
						PopupMenuItem::new(name).on_click(move |_, cx| {
							state.update(cx, |state, cx| state.open(vec![path.clone()], cx));
						})
					})
					.collect(),
			],
			Kind::Playback => vec![
				items(&["playPause", "stop", "next", "previous"]),
				vec![
					PopupMenuItem::new(format!("Repeat: {}", state.repeat_text()))
						.keys(state.first_key("repeat"))
						.on_click(run(&self.workspace, "repeat")),
					item("shuffle").checked(state.settings.shuffle),
				],
				items(&[
					"seekForwardSmall",
					"seekBackwardSmall",
					"seekForwardMedium",
					"seekBackwardMedium",
					"seekForwardBig",
					"seekBackwardBig",
					"frameForward",
					"frameBackward",
				]),
				items(&["speedUp", "speedDown", "speedReset"]),
				items(&["screenshot"]),
			],
			Kind::Audio => vec![
				self.tracks(&player.audio_tracks(), AppState::set_audio_track),
				items(&["audioNext", "audioPrevious"]),
				vec![
					item("volumeUp"),
					item("volumeDown"),
					item("mute").checked(state.settings.muted),
				],
				vec![item("exclusive").checked(state.settings.exclusive)],
			],
			Kind::Subtitles => {
				let tracks = player.subtitle_tracks();
				let shown = if player.has_file() {
					tracks.iter().any(|track| track.selected)
				} else {
					state.settings.show_subtitles
				};
				vec![
					self.tracks(&tracks, AppState::set_subtitle_track),
					vec![item("addSubtitle").disabled(!player.has_file())],
					vec![
						item("subtitleToggle").checked(shown),
						item("subtitleNext"),
						item("subtitlePrevious"),
						item("subtitleEarlier"),
						item("subtitleLater"),
					],
				]
			}
			Kind::View => vec![
				vec![
					item("library").checked(self.panels_shown.0),
					item("playlist").checked(self.panels_shown.1),
					item("nowPlaying").checked(self.panels_shown.2),
				],
				items(&["toggleFullscreen", "selectTheme"]),
			],
			Kind::About => vec![items(&["about"])],
		}
	}

	fn recent_files(&self, cx: &App) -> Vec<String> {
		let state = self.state.read(cx);
		let count = usize::try_from(state.settings.recent_files).unwrap_or(0);
		state.history.recent(count)
	}

	fn tracks(
		&self,
		tracks: &[&Track],
		choose: fn(&mut AppState, i64, &mut Context<AppState>),
	) -> Vec<PopupMenuItem> {
		if tracks.is_empty() {
			return vec![PopupMenuItem::new("No Tracks").disabled(true)];
		}
		tracks
			.iter()
			.map(|track| {
				let (state, id) = (self.state.clone(), track.id);
				PopupMenuItem::new(track.label())
					.checked(track.selected)
					.on_click(move |_, cx| state.update(cx, |state, cx| choose(state, id, cx)))
			})
			.collect()
	}

	fn render_title(&self, kind: Kind, cx: &mut Context<Self>) -> AnyElement {
		let shown = self.shows(kind);
		div()
			.id(kind.title())
			.child(
				Button::new("menu-title")
					.label(kind.title())
					.ghost()
					.xsmall()
					.selected(shown)
					.on_mouse_down(
						MouseButton::Left,
						cx.listener(move |this, _, window, cx| {
							// It shouldn't start to move the window.
							window.prevent_default();
							cx.stop_propagation();
							if this.shows(kind) {
								this.close(window, cx);
							} else {
								this.show(kind, false, window, cx);
							}
						}),
					),
			)
			.on_hover(cx.listener(move |this, over: &bool, window, cx| {
				if *over && this.is_open() && !this.shows(kind) {
					this.show(kind, false, window, cx);
				}
			}))
			.when_some(self.open.as_ref().filter(|_| shown), |title, open| {
				title.child(deferred(
					anchored()
						.anchor(Anchor::TopLeft)
						.snap_to_window_with_margin(px(SHADOW + 4.0))
						.child(div().occlude().top_1().child(open.popup.clone())),
				))
			})
			.into_any_element()
	}
}

impl Render for MenuBar {
	fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let width = self.width.clone();
		let measure = canvas(
			move |bounds, window, cx| {
				if width.replace(bounds.size.width) != bounds.size.width {
					// Not while drawing, where it would be ignored.
					window.defer(cx, |window, _| window.refresh());
				}
			},
			|_, (), _, _| {},
		)
		.absolute()
		.inset_0();
		h_flex()
			.h_full()
			.key_context(CONTEXT)
			.on_action(cx.listener(|this, _: &PreviousMenu, window, cx| {
				this.step(false, window, cx);
			}))
			.on_action(cx.listener(|this, _: &NextMenu, window, cx| {
				this.step(true, window, cx);
			}))
			.child(
				h_flex()
					.relative()
					.flex_none()
					.gap_0p5()
					.children(Kind::TITLED.map(|kind| self.render_title(kind, cx)))
					.child(measure),
			)
	}
}

/// A menu entry that runs an action.
pub fn action_item(
	state: &AppState,
	workspace: &WeakEntity<Workspace>,
	name: &'static str,
) -> PopupMenuItem {
	PopupMenuItem::new(state.action_text(name))
		.keys(state.first_key(name))
		.on_click(run(workspace, name))
}

fn run(
	workspace: &WeakEntity<Workspace>,
	name: &'static str,
) -> impl Fn(&mut Window, &mut App) + 'static {
	let workspace = workspace.clone();
	move |window, cx| {
		let _ = workspace.update(cx, |workspace, cx| workspace.trigger(name, window, cx));
	}
}

/// Adds the entries, with lines between the groups.
pub fn fill(mut menu: PopupMenu, groups: Vec<Vec<PopupMenuItem>>) -> PopupMenu {
	for (index, group) in groups.into_iter().enumerate() {
		if index > 0 {
			menu = menu.separator();
		}
		menu = group.into_iter().fold(menu, PopupMenu::item);
	}
	menu
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn neighbors_go_round_at_the_ends() {
		assert_eq!(Kind::File.neighbor(true), Kind::Playback);
		assert_eq!(Kind::File.neighbor(false), Kind::About);
		assert_eq!(Kind::About.neighbor(true), Kind::File);
		assert_eq!(Kind::Recent.neighbor(true), Kind::Playback);
	}
}
