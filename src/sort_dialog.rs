// SPDX-FileCopyrightText: 2025 Muhammet Sadık Uğursoy <sadikugursoy@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later
// Follows Haruna (src/Playlist/PlaylistAdvancedSortWindow.qml).

//! Sorting by several things, and grouping. Changes apply at once.

use gpui::{
	Anchor, App, Entity, FontWeight, InteractiveElement, IntoElement, ParentElement, Styled,
	Window, div, px,
};

use crate::sorting::{FIELDS, Field};
use crate::state::AppState;
use crate::ui::button::Button;
use crate::ui::menu::{PopupMenu, PopupMenuItem};
use crate::ui::{ActiveTheme, Corners, IconName, WindowExt, dialog_content_width, h_flex, v_flex};

const WIDTH: f32 = 460.0;
/// The least room below the lists, so the menu to add a rule doesn't cover its own button.
const HEIGHT: f32 = 360.0;

pub fn open(state: &Entity<AppState>, window: &mut Window, cx: &mut App) {
	let state = state.clone();
	window.open_dialog(cx, move |dialog, window, cx| {
		let width = dialog_content_width(WIDTH, window);
		dialog.title("Sort and Group").w(px(WIDTH)).child(
			v_flex()
				.w(px(width))
				.min_h(px(HEIGHT))
				.gap_6()
				.text_sm()
				.child(rules(false, &state, cx))
				.child(rules(true, &state, cx)),
		)
	});
}

/// What to call a rule in the window, without its direction.
pub fn label(rule: &str) -> &'static str {
	let id = rule.trim_start_matches('-');
	FIELDS
		.iter()
		.find(|field| field.id == id)
		.map_or("", |field| field.label)
}

/// `-size` for `size`, and the other way round.
pub fn reversed(rule: &str) -> String {
	match rule.strip_prefix('-') {
		Some(name) => name.to_owned(),
		None => format!("-{rule}"),
	}
}

/// Changes the rules for sorting or for groups.
fn change(
	groups: bool,
	state: &Entity<AppState>,
	cx: &mut App,
	edit: impl FnOnce(&mut Vec<String>),
) {
	state.update(cx, |state, cx| {
		let (mut sort, mut group) = state.order();
		edit(if groups { &mut group } else { &mut sort });
		state.set_order(&sort, &group, cx);
	});
}

/// The rules, the most important first, and a button to add another.
fn rules(groups: bool, state: &Entity<AppState>, cx: &App) -> impl IntoElement + use<> {
	let theme = cx.theme().clone();
	let (sort, group) = state.read(cx).order();
	let names = if groups { group } else { sort };
	let (id, title, description) = if groups {
		(
			"groups",
			"Group by",
			"Files with the same value stand together under a heading.",
		)
	} else {
		(
			"sort",
			"Sort by",
			"The first counts most. The next ones decide between files that are equal in it.",
		)
	};
	let button = |id: &'static str, icon, tip| {
		Button::new(id)
			.icon(icon)
			.ghost()
			.xsmall()
			.focusable()
			.tooltip(tip)
	};
	let rows = names.iter().enumerate().map(|(index, name)| {
		let descending = name.starts_with('-');
		let (up, turn, remove) = (state.clone(), state.clone(), state.clone());
		let (icon, tip) = if descending {
			(IconName::SortDescending, "Descending")
		} else {
			(IconName::SortAscending, "Ascending")
		};
		h_flex()
			.id(("rule", index))
			.h(px(32.0))
			.px_2()
			.gap_1()
			.border_1()
			.border_color(theme.border)
			.corners_md(&theme)
			.child(
				div()
					.flex_1()
					.child(format!("{}. {}", index + 1, label(name))),
			)
			.children((index > 0).then(|| {
				button("up", IconName::ChevronUp, "More Important").on_click(move |_, _, cx| {
					change(groups, &up, cx, |rules| rules.swap(index, index - 1));
				})
			}))
			.child(button("turn", icon, tip).on_click(move |_, _, cx| {
				change(groups, &turn, cx, |rules| {
					rules[index] = reversed(&rules[index]);
				});
			}))
			.child(
				button("remove", IconName::Close, "Remove").on_click(move |_, _, cx| {
					change(groups, &remove, cx, |rules| {
						rules.remove(index);
					});
				}),
			)
	});
	let unused: Vec<&'static Field> = FIELDS
		.iter()
		.filter(|field| field.groups || !groups)
		.filter(|field| {
			names
				.iter()
				.all(|name| name.trim_start_matches('-') != field.id)
		})
		.collect();
	let adding = state.clone();
	let add = Button::new("add")
		.label("Add…")
		.trailing_icon(IconName::ChevronDown)
		.outline()
		.small()
		.focusable()
		.disabled(unused.is_empty())
		.dropdown_menu_with_anchor(Anchor::TopLeft, move |menu, _, _| {
			unused
				.iter()
				.fold(menu.max_height(px(260.0)), |menu: PopupMenu, field| {
					let (state, id) = (adding.clone(), field.id);
					menu.item(PopupMenuItem::new(field.label).on_click(move |_, cx| {
						change(groups, &state, cx, |rules| rules.push(id.to_owned()));
					}))
				})
		});

	v_flex()
		.id(id)
		.w_full()
		.gap_2()
		.child(div().font_weight(FontWeight::SEMIBOLD).child(title))
		.child(
			div()
				.text_xs()
				.text_color(theme.muted_foreground)
				.child(description),
		)
		.children(rows)
		.child(h_flex().child(add))
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn rules_have_names_and_directions() {
		assert_eq!(label("-size"), "Size");
		assert_eq!(label("size"), "Size");
		assert_eq!(reversed("size"), "-size");
		assert_eq!(reversed("-size"), "size");
	}
}
