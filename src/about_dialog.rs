// SPDX-License-Identifier: GPL-3.0-or-later
// Follows Audious (crates/audious-gui/src/about_dialog.rs),
// Copyright (c) 2026 mnstr0, Apache-2.0.

//! What Videous is and whose work is in it, for the About window and the settings. The license
//! texts are in `about.rs`.

use std::rc::Rc;

use gpui::{
	App, FontWeight, InteractiveElement, IntoElement, ParentElement, ScrollHandle, Styled, Window,
	div, px, uniform_list,
};

use crate::about::{NOTICES, Notice};
use crate::ui::button::{Button, keyed_focus, pressable};
use crate::ui::reveal::reveal_when_focused;
use crate::ui::{ActiveTheme, Corners, WindowExt, h_flex, rems_from_px, v_flex};

const WIDTH: f32 = 560.0;
/// License texts are broken into lines this long.
const COLUMNS: usize = 92;

struct Project {
	name: &'static str,
	about: &'static str,
	url: &'static str,
}

const fn project(name: &'static str, about: &'static str, url: &'static str) -> Project {
	Project { name, about, url }
}

const SECTIONS: &[(&str, &[Project])] = &[
	(
		"Built on two projects",
		&[
			project(
				"Haruna by George Florea Bănuș (video player)",
				"How Videous works comes from Haruna, KDE's video player: named actions with their own \
				 keys and mouse buttons, playlists in tabs, sorting and grouping, loading a whole \
				 folder, picking up where you stopped, and the preview above the seek bar. Several \
				 files are adapted from its code. Copyright 2020-2026 George Florea Bănuș, Copyright \
				 2025 Muhammet Sadık Uğursoy, GPL-3.0-or-later.",
				"https://invent.kde.org/multimedia/haruna",
			),
			project(
				"Audious by mnstr0 (music player)",
				"How Videous looks comes from Audious: its buttons, menus and dialogs, the retro look \
				 and its inks, the title bar with menus in it, the keys around W, A, S and D, and this \
				 window. That code is adapted from it, and the icons and theme files are copied. \
				 Copyright (c) 2026 mnstr0, Apache-2.0.",
				"https://github.com/mnstr0/audious",
			),
		],
	),
	(
		"Inspired by",
		&[
			project(
				"VLC by VideoLAN (media player)",
				"Videous shows video the way VLC shows HDR: on its own surface below the window. Only \
				 the idea is borrowed; no code was copied. Copyright VLC authors and VideoLAN, \
				 GPL-2.0-or-later.",
				"https://code.videolan.org/videolan/vlc",
			),
			project(
				"Audacious (music player)",
				"Audious took its menu bar, playlist tabs and settings window from Audacious, and \
				 Videous has them from there. Only the ideas are borrowed; no code was copied.",
				"https://github.com/audacious-media-player/audacious",
			),
		],
	),
	(
		"Runs on",
		&[
			project(
				"mpv (plays the files)",
				"Everything you see and hear is played by libmpv. GPL-2.0-or-later and \
				 LGPL-2.1-or-later.",
				"https://mpv.io",
			),
			project(
				"GPUI by Zed Industries (draws the window)",
				"The toolkit of the Zed code editor. Audious also took its look and feel from Zed, and \
				 the color themes below were made for it. Apache-2.0.",
				"https://github.com/zed-industries/zed",
			),
			project(
				"MpvQt by KDE",
				"By the author of Haruna. The drawing of the video is adapted from its code. LGPL-2.1 \
				 or LGPL-3.0.",
				"https://invent.kde.org/libraries/mpvqt",
			),
			project(
				"FFmpeg (reads the files)",
				"mpv decodes with it. LGPL-2.1-or-later or GPL, depending on how your system built it.",
				"https://ffmpeg.org",
			),
			project(
				"Wayland protocols",
				"How Videous asks the desktop for HDR and sharp scaling. MIT license.",
				"https://gitlab.freedesktop.org/wayland/wayland-protocols",
			),
		],
	),
	(
		"Icons and themes",
		&[
			project(
				"Lucide icons",
				"All icons except the window buttons, partly redrawn by Audious for the retro look. \
				 ISC, with icons from Feather by Cole Bemis under the MIT license.",
				"https://lucide.dev",
			),
			project(
				"Catppuccin",
				"Copyright (c) 2021 Catppuccin. MIT license.",
				"https://github.com/catppuccin/zed",
			),
			project(
				"Dracula",
				"Copyright (c) 2023 Dracula Theme. MIT license.",
				"https://github.com/dracula/zed",
			),
			project(
				"Nightfox",
				"Copyright (c) 2024 Christian Angermann. MIT license.",
				"https://github.com/cange/nightfox.zed",
			),
			project(
				"One Dark and One Light",
				"Copyright (c) 2014 GitHub Inc. MIT license.",
				"https://github.com/zed-industries/zed",
			),
			project(
				"Tokyo Night",
				"Copyright (c) 2024 Austin Saunders. MIT license.",
				"https://github.com/ssaunderss/zed-tokyo-night",
			),
		],
	),
];

pub fn open(window: &mut Window, cx: &mut App) {
	window.open_dialog(cx, |dialog, window, cx| {
		let scroll = dialog.body_scroll();
		dialog
			.title("About Videous")
			.w(px(WIDTH))
			.child(body(&scroll, window, cx))
	});
}

/// `scroll` belongs to the area around it, which follows the keyboard.
pub fn body(scroll: &ScrollHandle, window: &mut Window, cx: &mut App) -> impl IntoElement + use<> {
	let theme = cx.theme().clone();
	let muted = theme.muted_foreground;
	let mut warning = theme.warning;
	warning.a = 0.15;
	let mut links = 0_usize;
	let mut link = |url: &'static str, window: &mut Window, cx: &mut App| {
		links += 1;
		let focus = keyed_focus(("about-link", links), window, cx);
		let text = div()
			.id(("about-link", links))
			.text_sm()
			.text_color(theme.primary)
			.cursor_pointer()
			.hover(|text| text.underline())
			.child(url);
		// In a row, so that it is only as wide as its text.
		let text = pressable(text, &focus, |_, cx| cx.open_url(url), window, cx);
		let key = ("about-link", links);
		h_flex().child(reveal_when_focused(text, key, &focus, scroll, window, cx))
	};
	let mut sections = Vec::new();
	for (title, projects) in SECTIONS {
		let mut section = v_flex().gap_3().child(
			div()
				.text_sm()
				.font_weight(FontWeight::SEMIBOLD)
				.text_color(muted)
				.child(*title),
		);
		for project in *projects {
			section = section.child(
				v_flex()
					.gap_0p5()
					.child(div().font_weight(FontWeight::MEDIUM).child(project.name))
					.child(div().text_sm().child(project.about))
					.child(link(project.url, window, cx)),
			);
		}
		sections.push(section);
	}
	v_flex()
		.w_full()
		.gap_4()
		.child(
			v_flex()
				.gap_1()
				.p(px(14.0))
				.corners_lg(&theme)
				.bg(warning)
				.border_1()
				.border_color(theme.warning)
				.child(
					div()
						.text_xl()
						.font_weight(FontWeight::BOLD)
						.child("This app is vibecoded."),
				)
				.child(div().text_sm().child(
					"The code was written by an AI (Claude Code), with a human describing what they \
					 wanted and testing the result. The parts taken from other projects are listed \
					 below.",
				)),
		)
		.child(
			v_flex()
				.gap_1()
				.child(
					div()
						.text_lg()
						.font_weight(FontWeight::SEMIBOLD)
						.child(concat!("Videous ", env!("CARGO_PKG_VERSION"))),
				)
				.child(
					div()
						.text_sm()
						.text_color(muted)
						.child("Copyright (c) 2026 mnstr0"),
				)
				.child(div().text_sm().child(
					"A video player for Linux that plays your local files, with the graphics card doing \
					 the work. It is free software under the GNU General Public License, version 3 or \
					 later, and comes with no warranty.",
				)),
		)
		.children(sections)
		.child(
			h_flex().child(
				Button::new("licenses")
					.label("Show license texts")
					.outline()
					.small()
					.focusable()
					.on_click(|_, window, cx| open_licenses(window, cx)),
			),
		)
}

/// The list of license texts. A click shows one of them.
fn open_licenses(window: &mut Window, cx: &mut App) {
	window.open_dialog(cx, |dialog, _, _| {
		let rows = NOTICES.iter().enumerate().map(|(index, notice)| {
			v_flex()
				.gap_1()
				.child(
					h_flex().child(
						Button::new(("license", index))
							.label(notice.name)
							.outline()
							.small()
							.focusable()
							.on_click(move |_, window, cx| open_license(notice, window, cx)),
					),
				)
				.child(div().text_sm().child(notice.credit))
		});
		dialog
			.title("Licenses")
			.w(px(WIDTH))
			.child(v_flex().gap_3().children(rows))
	});
}

fn open_license(notice: &'static Notice, window: &mut Window, cx: &mut App) {
	let lines: Rc<[String]> = wrap(notice.license, COLUMNS).into();
	window.open_dialog(cx, move |dialog, window, cx| {
		let lines = lines.clone();
		let height = window.viewport_size().height * 0.7;
		let mono = cx.theme().mono_font_family.clone();
		// Only the lines in view are made. Some of the texts are very long.
		let list = uniform_list("license-text", lines.len(), move |range, _, _| {
			range
				.map(|line| {
					// A space, because an empty line would have no height.
					let text = if lines[line].is_empty() {
						" "
					} else {
						&lines[line]
					};
					div().whitespace_nowrap().child(text.to_owned())
				})
				.collect::<Vec<_>>()
		});
		dialog.title(notice.name).w(px(760.0)).child(
			div()
				.h(height)
				.font_family(mono)
				.text_size(rems_from_px(12.))
				.child(list.size_full()),
		)
	});
}

/// Breaks long lines between words.
fn wrap(text: &str, columns: usize) -> Vec<String> {
	let mut lines = Vec::new();
	for line in text.lines() {
		let mut rest = line.trim_end().replace('\t', "    ");
		while let Some((end, _)) = rest.char_indices().nth(columns) {
			// Text without spaces, such as an address, is broken anywhere.
			let cut = rest[..end].rfind(' ').filter(|cut| *cut > 0).unwrap_or(end);
			let next = rest[cut..].trim_start().to_owned();
			rest.truncate(cut);
			lines.push(rest);
			rest = next;
		}
		lines.push(rest);
	}
	lines
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn long_lines_are_broken_between_words() {
		assert_eq!(wrap("one two three", 8), ["one two", "three"]);
		assert_eq!(wrap("a\n\nb", 8), ["a", "", "b"]);
		assert_eq!(wrap("abcdefghij", 4), ["abcd", "efgh", "ij"]);
		assert_eq!(wrap("éééé éé", 5), ["éééé", "éé"]);
	}
}
