// SPDX-License-Identifier: GPL-3.0-or-later

//! Small dialogs that ask for a name, or whether to go ahead.

use std::rc::Rc;

use gpui::{
	App, AppContext, Entity, Focusable, ParentElement, SharedString, Styled, Window, div,
	prelude::FluentBuilder, px,
};

use crate::ui::button::{Button, button_row};
use crate::ui::text_input::{Input, InputEvent, InputState};
use crate::ui::{ActiveTheme, WindowExt, dialog_content_width, v_flex};

const NAME_WIDTH: f32 = 360.0;
const QUESTION_WIDTH: f32 = 400.0;

/// A name to ask for.
pub struct Name {
	pub title: &'static str,
	/// What the field starts with.
	pub start: String,
	/// The start is the name it has now, so leaving it changes nothing.
	pub is_current: bool,
	/// How much of the start is selected, for typing over it.
	pub selected: usize,
}

type Check = Rc<dyn Fn(&str, &App) -> bool>;
type Action = Rc<dyn Fn(&str, &mut Window, &mut App)>;

/// Asks for a name. `check` tells whether one can be used, and `action` gets a new one.
pub fn name(
	name: Name,
	check: impl Fn(&str, &App) -> bool + 'static,
	action: impl Fn(&str, &mut Window, &mut App) + 'static,
	window: &mut Window,
	cx: &mut App,
) {
	let Name {
		title,
		start,
		is_current,
		selected,
	} = name;
	let input = cx.new(|cx| {
		let mut input = InputState::new(cx);
		input.set_value(&start, cx);
		input.select_first(selected, cx);
		input
	});
	let current = is_current.then_some(start);
	let is_same = move |name: &str| current.as_deref() == Some(name);
	let same = Rc::new(is_same);
	let check: Check = {
		let same = same.clone();
		Rc::new(move |name, cx| same(name) || check(name, cx))
	};
	let action: Action = Rc::new(action);
	let accept = {
		let (input, check) = (input.clone(), check.clone());
		Rc::new(move |window: &mut Window, cx: &mut App| {
			let name = typed(&input, cx);
			if name.is_empty() || !check(&name, cx) {
				return;
			}
			window.close_dialog(cx);
			if !same(&name) {
				action(&name, window, cx);
			}
		})
	};
	let by_key = accept.clone();
	let following = window.subscribe(&input, cx, move |_, event, window, cx| match event {
		InputEvent::PressEnter { .. } => by_key(window, cx),
		InputEvent::Escape => window.close_dialog(cx),
		InputEvent::Change => window.refresh(),
	});
	let field = input.clone();
	window.open_dialog(cx, move |dialog, window, cx| {
		// Lives as long as the dialog.
		let _ = &following;
		let name = typed(&input, cx);
		let usable = check(&name, cx);
		let accept = accept.clone();
		let width = dialog_content_width(NAME_WIDTH, window);
		dialog.title(title).w(px(NAME_WIDTH)).child(
			v_flex()
				.w(px(width))
				.gap_2()
				.child(Input::new(&input))
				.child(
					div()
						.h(px(18.0))
						.text_xs()
						.text_color(cx.theme().danger)
						.when(!name.is_empty() && !usable, |line| {
							line.child("This name is taken or can't be used")
						}),
				)
				.child(
					button_row().justify_end().child(
						Button::new("ok")
							.label("OK")
							.outline()
							.small()
							.focusable()
							.disabled(name.is_empty() || !usable)
							.on_click(move |_, window, cx| accept(window, cx)),
					),
				),
		)
	});
	let focus = field.focus_handle(cx);
	window.focus(&focus, cx);
}

fn typed(input: &Entity<InputState>, cx: &App) -> String {
	input.read(cx).value().trim().to_owned()
}

/// Asks before something is removed.
pub fn confirm(
	title: &'static str,
	question: impl Into<SharedString>,
	button: &'static str,
	action: impl Fn(&mut Window, &mut App) + 'static,
	window: &mut Window,
	cx: &mut App,
) {
	let question = question.into();
	let action = Rc::new(action);
	window.open_dialog(cx, move |dialog, window, _| {
		let action = action.clone();
		let width = dialog_content_width(QUESTION_WIDTH, window);
		dialog.title(title).w(px(QUESTION_WIDTH)).child(
			v_flex()
				.w(px(width))
				.gap_4()
				.text_sm()
				.child(div().w_full().child(question.clone()))
				.child(
					button_row()
						.justify_end()
						.gap_2()
						// First, so that Enter doesn't remove anything by accident.
						.child(
							Button::new("cancel")
								.label("Cancel")
								.outline()
								.small()
								.focusable()
								.on_click(|_, window, cx| window.close_dialog(cx)),
						)
						.child(
							Button::new("confirm")
								.label(button)
								.outline()
								.small()
								.focusable()
								.on_click(move |_, window, cx| {
									window.close_dialog(cx);
									action(window, cx);
								}),
						),
				),
		)
	});
}
