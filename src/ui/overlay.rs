// SPDX-License-Identifier: GPL-3.0-or-later
// Adapted from Audious (crates/audious-gui/src/ui), Copyright (c) 2026 mnstr0, Apache-2.0.

//! The layer above the workspace that shows dialogs.
//!
//! The workspace owns one [`Overlay`] and draws it last, so it sits on top of everything.
//! Code anywhere that has the window can then call `window.open_dialog(...)` through the
//! [`WindowExt`] trait, which finds the window's overlay in a small app-wide registry.

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;

use gpui::{
	AnchoredPositionMode, Animation, AnimationExt, AnyElement, App, BoxShadow, Context, Entity,
	FocusHandle, FontWeight, Global, Hsla, InteractiveElement, IntoElement, MouseButton,
	ParentElement, Pixels, Render, ScrollHandle, StatefulInteractiveElement, Styled, WeakEntity,
	Window, WindowId, actions, anchored, div, hsla, pattern_slash, point, prelude::FluentBuilder,
	px, relative, rems,
};

use super::button::Button;
use super::dialog::{CloseHandler, Dialog};
use super::keys::bind;
use super::rems_from_px;
use super::{ActiveTheme, Corners, IconName, Scrollbar, Theme, h_flex, mix, v_flex};

/// Space between a dialog's edge and its contents, in pixels. The dialog's scrollbar sits in
/// the right-hand strip of it.
const DIALOG_PADDING: f32 = 16.0;
/// The height of a dialog title's line, in rems: GPUI's default line height (1.618 times the
/// font size) for the title's 1 rem text. A note beside the title uses it too, to line up.
const TITLE_LINE_HEIGHT: f32 = 1.618;
/// A dialog never gets wider than this share of the window, however magnified the interface.
const MAX_DIALOG_WIDTH_SHARE: f32 = 0.95;

/// The room a dialog `width` pixels wide has for its contents, for contents that arrange
/// themselves by it. Less than usual in a narrow window. Both are in pixels at normal size.
pub fn dialog_content_width(width: f32, window: &Window) -> f32 {
	let unit = rems_from_px(1.).to_pixels(window.rem_size());
	let widest = window.viewport_size().width * MAX_DIALOG_WIDTH_SHARE / unit;
	// 2 for the border.
	width.min(widest) - 2. * DIALOG_PADDING - 2.
}

/// Set when a dialog is about to be opened by a mouse click on a menu entry. Opening a dialog
/// reads and clears it: a dialog opened by mouse waits for Tab before the keyboard drives it.
#[derive(Default)]
struct OpenedByMouse(bool);

impl Global for OpenedByMouse {}

/// Note that the next dialog to open was asked for with the mouse.
pub fn mark_opened_by_mouse(cx: &mut App) {
	cx.set_global(OpenedByMouse(true));
}

/// Forget [`mark_opened_by_mouse`] (the entry clicked did not open a dialog after all).
pub fn clear_opened_by_mouse(cx: &mut App) {
	cx.set_global(OpenedByMouse(false));
}

actions!(audious_ui, [CloseDialog, FocusNext, FocusPrevious]);

/// The key context that is active while a dialog has keyboard focus. Named after the app so it
/// can't clash with another library's "Dialog" bindings.
const DIALOG_CONTEXT: &str = "AudiousDialog";

/// Like [`DIALOG_CONTEXT`], but off while a text box in the dialog has the keyboard, so letter
/// keys still type there.
const DIALOG_NOT_TYPING: &str = "AudiousDialog && !AudiousInput";

/// Binds Esc to close the open dialog, and Tab / Shift+Tab, W/S and ↑/↓ to move between its
/// controls. W/S and the arrows also work before any control has focus (a dialog opened with
/// the mouse), so they are a way into the dialog, and they don't reach the playlist behind
/// it. Call once at startup.
pub fn init(cx: &mut App) {
	cx.bind_keys([
		bind("escape", CloseDialog, Some(DIALOG_CONTEXT)),
		bind("tab", FocusNext, Some(DIALOG_CONTEXT)),
		bind("shift-tab", FocusPrevious, Some(DIALOG_CONTEXT)),
		bind("w", FocusPrevious, Some(DIALOG_NOT_TYPING)),
		bind("up", FocusPrevious, Some(DIALOG_NOT_TYPING)),
		bind("s", FocusNext, Some(DIALOG_NOT_TYPING)),
		bind("down", FocusNext, Some(DIALOG_NOT_TYPING)),
	]);
}

/// Builds a dialog's contents. Called every time the dialog is drawn, so what it shows stays
/// up to date (e.g. the list of music folders after one is added).
type BuildDialog = Rc<dyn Fn(Dialog, &mut Window, &mut App) -> Dialog>;

/// The dialog (at most one) shown over the workspace.
pub struct Overlay {
	dialog: Option<BuildDialog>,
	/// The open dialog's close handler, from the last time it was drawn.
	on_close: Option<CloseHandler>,
	/// What had keyboard focus before the dialog opened, to give it back afterwards.
	restore_focus: Option<FocusHandle>,
	/// Keyboard focus for the dialog, so Esc reaches it.
	focus: FocusHandle,
	/// Scroll position of the open dialog's contents, for its scrollbar. Replaced for each new
	/// dialog, so it opens scrolled to the top.
	body_scroll: ScrollHandle,
	/// Whether the dialog's scrollbar thumb is being dragged (see [`Scrollbar::new`]).
	body_dragging: Rc<Cell<bool>>,
}

impl Overlay {
	/// An empty overlay.
	pub fn new(cx: &mut Context<Self>) -> Self {
		Self {
			dialog: None,
			on_close: None,
			restore_focus: None,
			focus: cx.focus_handle(),
			body_scroll: ScrollHandle::new(),
			body_dragging: Rc::new(Cell::new(false)),
		}
	}

	/// Whether a dialog is open.
	pub fn has_dialog(&self) -> bool {
		self.dialog.is_some()
	}

	/// Show a dialog, replacing any that is open.
	fn open_dialog(&mut self, build: BuildDialog, window: &mut Window, cx: &mut Context<Self>) {
		self.close_dialog(window, cx);
		self.restore_focus = window.focused(cx);
		self.dialog = Some(build);
		self.body_scroll = ScrollHandle::new();
		window.focus(&self.focus, cx);
		// The dialog's controls only exist once it has been drawn, so wait two frames, then move
		// focus to the first one. If the dialog put focus somewhere itself (a text box) or the
		// user already clicked elsewhere, leave it alone.
		// Not done when the dialog was opened with the mouse: then Tab starts the navigation.
		let by_mouse = std::mem::take(&mut cx.default_global::<OpenedByMouse>().0);
		let dialog_focus = self.focus.clone();
		if !by_mouse {
			window.on_next_frame(move |window, _| {
				window.refresh();
				window.on_next_frame(move |window, cx| {
					if dialog_focus.is_focused(window) {
						window.focus_next(cx);
					}
				});
			});
		}
		cx.notify();
	}

	/// Close the open dialog, if any: run its close handler and give focus back.
	pub fn close_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
		if self.dialog.take().is_none() {
			return;
		}
		if let Some(on_close) = self.on_close.take() {
			on_close(window, cx);
		}
		if let Some(previous) = self.restore_focus.take() {
			window.focus(&previous, cx);
		}
		cx.notify();
	}

	/// The dimmed backdrop and the dialog box. `window_width` caps the dialog's width, so a
	/// wide one still fits the window when the interface is magnified.
	fn render_dialog(
		&self,
		dialog: Dialog,
		window_width: Pixels,
		theme: &Theme,
		cx: &mut Context<Self>,
	) -> impl IntoElement {
		let widest = window_width * MAX_DIALOG_WIDTH_SHARE;
		let max_width = dialog.max_width.map_or(widest, |width| width.min(widest));
		div()
			.id("dialog-backdrop")
			.absolute()
			.top_0()
			.left_0()
			.size_full()
			// Block the mouse from reaching the workspace underneath.
			.occlude()
			.bg(hsla(0., 0., 0., 0.45))
			.flex()
			.flex_col()
			.items_center()
			.justify_center()
			.on_mouse_down(
				MouseButton::Left,
				cx.listener(|this, _, window, cx| this.close_dialog(window, cx)),
			)
			.child(
				v_flex()
					.id("dialog")
					.key_context(DIALOG_CONTEXT)
					.track_focus(&self.focus)
					.on_action(cx.listener(|this, _: &CloseDialog, window, cx| {
						this.close_dialog(window, cx)
					}))
					// Controls that are tab stops (see `setting.rs`) receive the focus.
					.on_action(|_: &FocusNext, window, cx| window.focus_next(cx))
					.on_action(|_: &FocusPrevious, window, cx| window.focus_prev(cx))
					// A click inside the dialog must not reach the backdrop and close it.
					.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
					.when_some(dialog.width, |d, w| d.w(w))
					.max_w(max_width)
					.max_h(relative(0.9))
					.overflow_hidden()
					.gap_3()
					.p(rems_from_px(DIALOG_PADDING))
					// Solid even in see-through (blurred) themes, so the window underneath
					// doesn't show through the text.
					.bg(solid(theme.background))
					.border_1()
					.border_color(theme.border)
					.corners_lg(theme)
					.shadow_xl()
					.child(
						h_flex()
							.justify_between()
							.gap_2()
							.child(
								h_flex()
									.gap_2()
									.items_center()
									.child(
										div()
											.text_base()
											.font_weight(FontWeight::SEMIBOLD)
											.children(dialog.title),
									)
									.children(dialog.title_note.map(|note| {
										// GPUI can't line up the text of two boxes by their
										// baselines, so the note gets the title's line height
										// (GPUI's default, 1.618 times the title's 1 rem) and
										// both are centred: the smaller letters then sit on
										// the title's line instead of below it.
										div()
											.text_sm()
											.line_height(rems(TITLE_LINE_HEIGHT))
											.italic()
											.text_color(theme.muted_foreground)
											.child(note)
									})),
							)
							.when(theme.style.hatched_titles, |row| row.child(hatching(theme)))
							.child(
								Button::new("dialog-close")
									.icon(IconName::Close)
									.ghost()
									.xsmall()
									.tooltip_for_action("Close", &CloseDialog, DIALOG_CONTEXT)
									.on_click(cx.listener(|this, _, window, cx| {
										this.close_dialog(window, cx)
									})),
							),
					)
					// The content starts at its full height, so the dialog grows to fit it. Only
					// when that is taller than the dialog may be (90% of the window) does it
					// shrink and scroll, with the player's scrollbar, while the title row stays
					// put.
					.child(
						v_flex()
							.relative()
							.flex_shrink_1()
							.min_h_0()
							// Reach into the dialog's right padding, so the scrollbar sits there
							// instead of over the content; the content keeps its place.
							.mr(rems_from_px(-DIALOG_PADDING))
							.child(
								v_flex()
									.id("dialog-body")
									.flex_shrink_1()
									.min_h_0()
									.overflow_y_scroll()
									.track_scroll(&self.body_scroll)
									.pr(rems_from_px(DIALOG_PADDING))
									.children(dialog.children),
							)
							.child(Scrollbar::for_scroll_handle(
								"dialog-scrollbar",
								&self.body_scroll,
								&self.body_dragging,
							)),
					),
			)
	}
}

/// The slanted lines between a dialog's title and its close button, in styles with hatched titles.
fn hatching(theme: &Theme) -> impl IntoElement + use<> {
	// Some themes' borders are nearly invisible, so the lines have a color of their own.
	let line = mix(solid(theme.background), theme.foreground, 0.45);
	div()
		.flex_1()
		.h(rems_from_px(8.))
		.bg(pattern_slash(line, 1.5, 4.5))
}

impl Render for Overlay {
	fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let theme = cx.theme().clone();
		let dialog = self.dialog.clone().map(|build| {
			let dialog = Dialog {
				body_scroll: self.body_scroll.clone(),
				..Dialog::new()
			};
			build(dialog, window, cx)
		});
		self.on_close = dialog.as_ref().and_then(|d| d.on_close.clone());
		if dialog.is_some() {
			// A button that vanished when it was pressed takes the keyboard focus along. Then the
			// dialog itself gets it, or Esc would no longer close it. This can only be seen once
			// the dialog has been drawn.
			let focus = self.focus.clone();
			window.defer(cx, move |window, cx| {
				if !focus.contains_focused(window, cx) {
					window.focus(&focus, cx);
				}
			});
		}
		div()
			// GPUI places absolute children relative to their direct parent, so the overlay must
			// cover the whole window itself for the backdrop to have a size.
			// With nothing to show, it takes no space at all.
			.when(dialog.is_some(), |d| {
				d.absolute().top_0().left_0().size_full()
			})
			.when_some(dialog, |d, dialog| {
				d.child(self.render_dialog(dialog, window.viewport_size().width, &theme, cx))
			})
	}
}

/// Which overlay belongs to which window. A *global* is a value the app keeps once, readable
/// from anywhere that has the app.
#[derive(Default)]
struct Overlays(HashMap<WindowId, WeakEntity<Overlay>>);

impl Global for Overlays {}

/// Tell the registry that `overlay` shows the dialogs for `window`.
pub fn register(window: &Window, overlay: &Entity<Overlay>, cx: &mut App) {
	let id = window.window_handle().window_id();
	cx.default_global::<Overlays>()
		.0
		.insert(id, overlay.downgrade());
}

/// The overlay for `window`, if one was registered and still exists.
fn overlay_for(window: &Window, cx: &App) -> Option<Entity<Overlay>> {
	let id = window.window_handle().window_id();
	cx.try_global::<Overlays>()?.0.get(&id)?.upgrade()
}

/// Lets code with a window open dialogs.
pub trait WindowExt {
	/// Show a dialog built by `build`, replacing any open one. `build` runs every time the
	/// dialog is drawn.
	fn open_dialog(
		&mut self,
		cx: &mut App,
		build: impl Fn(Dialog, &mut Window, &mut App) -> Dialog + 'static,
	);

	/// Close the open dialog, if any, and give the keyboard back.
	fn close_dialog(&mut self, cx: &mut App);
}

impl WindowExt for Window {
	fn open_dialog(
		&mut self,
		cx: &mut App,
		build: impl Fn(Dialog, &mut Window, &mut App) -> Dialog + 'static,
	) {
		match overlay_for(self, cx) {
			Some(overlay) => overlay.update(cx, |overlay, cx| {
				overlay.open_dialog(Rc::new(build), self, cx)
			}),
			None => log::warn!("no overlay registered for this window; dialog not shown"),
		}
	}

	fn close_dialog(&mut self, cx: &mut App) {
		if let Some(overlay) = overlay_for(self, cx) {
			overlay.update(cx, |overlay, cx| overlay.close_dialog(self, cx));
		}
	}
}

/// `color` with any transparency removed. Blurred themes use see-through backgrounds so the
/// desktop shows through the window; a dialog must hide what's underneath it instead.
fn solid(color: Hsla) -> Hsla {
	Hsla { a: 1.0, ..color }
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn solid_removes_transparency_and_keeps_the_color() {
		let see_through = hsla(0.6, 0.2, 0.9, 0.4);
		assert_eq!(solid(see_through), hsla(0.6, 0.2, 0.9, 1.0));
	}
}
