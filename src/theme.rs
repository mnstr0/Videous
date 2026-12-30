// SPDX-License-Identifier: GPL-3.0-or-later
// Adapted from Audious (crates/audious-gui/src/retro.rs and src/theme.rs),
// Copyright (c) 2026 mnstr0, Apache-2.0.

//! The window's colors, fonts and shapes.
//!
//! There are two looks. "Standard" has round corners and a theme's colors.
//! "Retro" has square corners, pixel icons and fixed-width text, in one ink
//! color on black or in a theme's colors.

use std::collections::HashMap;
use std::sync::OnceLock;

use gpui::{App, Hsla, Rgba, rgb};
use serde::Deserialize;

use crate::store;
use crate::ui::{Style, Theme, mix};

const BLACK: u32 = 0x0f100b;
const WHITE: u32 = 0xffffff;

/// The retro look's own colors.
const INKS: [(&str, u32); 9] = [
	("amber", 0xf59653),
	("green", 0x5fe07a),
	("cyan", 0x5cd3e6),
	("blue", 0x8aabff),
	("indigo", 0xa59eff),
	("violet", 0xc792ff),
	("pink", 0xf28ac6),
	("red", 0xff8778),
	("white", 0xe8e8de),
];

/// The theme files built into the program.
const THEME_FILES: [&str; 5] = [
	include_str!("../assets/themes/catppuccin.json"),
	include_str!("../assets/themes/dracula.json"),
	include_str!("../assets/themes/nightfox.json"),
	include_str!("../assets/themes/one.json"),
	include_str!("../assets/themes/tokyo-night.json"),
];
const DEFAULT_THEME: &str = "One Dark";

#[derive(Deserialize)]
struct ThemeFile {
	themes: Vec<ColorTheme>,
}

/// One theme of a theme file.
#[derive(Deserialize)]
struct ColorTheme {
	name: String,
	/// `dark` or `light`.
	appearance: String,
	/// Made for see-through windows. Videous can't offer those, because the
	/// video lies below the window.
	#[serde(default)]
	blur: bool,
	/// Colors by name (see `ui::COLOR_KEYS`), as `#rrggbbaa` text.
	colors: HashMap<String, String>,
}

/// Changes the look of the whole window. `ink` is only used by the retro look.
/// When it is empty (or unknown), the colors come from the theme called `theme`.
pub fn apply(retro: bool, ink: &str, theme: &str, cx: &mut App) {
	cx.set_global(look(retro, ink, theme));
	cx.refresh_windows();
}

/// The name of every theme, and whether it is dark.
pub fn names() -> Vec<(&'static str, bool)> {
	themes()
		.iter()
		.map(|theme| (theme.name.as_str(), theme.appearance != "light"))
		.collect()
}

/// The name and the color of every ink.
pub fn inks() -> impl Iterator<Item = (&'static str, Hsla)> {
	INKS.iter().map(|(name, ink)| (*name, rgb(*ink).into()))
}

/// Whether the retro look uses this ink instead of a theme's colors.
pub fn is_ink(name: &str) -> bool {
	INKS.iter().any(|(ink, _)| *ink == name)
}

fn look(retro: bool, ink: &str, theme: &str) -> Theme {
	let mut look = match INKS.iter().find(|(name, _)| *name == ink) {
		Some((_, ink)) if retro => from_ink(*ink),
		_ => from_theme(find_theme(theme)),
	};
	// Nothing is behind the window but the video, which only shows through where
	// the workspace leaves a hole for it.
	for color in [
		&mut look.window_background,
		&mut look.background,
		&mut look.title_bar,
		&mut look.status_bar,
		&mut look.sidebar,
		&mut look.popover,
	] {
		color.a = 1.0;
	}
	let (font, mono) = desktop_fonts();
	if retro {
		look.style = Style::RETRO;
		look.font_family = mono.clone().into();
	} else {
		look.font_family = font.clone().into();
	}
	look.mono_font_family = mono.clone().into();
	look
}

/// One ink on black, like an old screen.
fn from_ink(ink: u32) -> Theme {
	let (black, ink) = (Hsla::from(rgb(BLACK)), Hsla::from(rgb(ink)));
	let shade = |amount| mix(black, ink, amount);
	Theme::from_colors(true, |name| {
		Some(match name {
			"window_background" | "background" | "sidebar" | "popover" => black,
			"foreground" | "bar" => ink,
			"muted_foreground" => shade(0.82),
			"primary" => mix(ink, rgb(WHITE).into(), 0.45),
			"primary_track" | "list_active" => shade(0.22),
			"border" => shade(0.45),
			"list_hover" => shade(0.11),
			_ => return None,
		})
	})
}

/// A theme's colors. Those it leaves out are worked out from the others.
fn from_theme(theme: &ColorTheme) -> Theme {
	Theme::from_colors(theme.appearance != "light", |name| {
		theme.colors.get(name).and_then(|text| parse(text))
	})
}

/// Every built-in theme, sorted by name. The files are read once.
fn themes() -> &'static [ColorTheme] {
	static THEMES: OnceLock<Vec<ColorTheme>> = OnceLock::new();
	THEMES.get_or_init(|| {
		let mut themes: Vec<ColorTheme> = THEME_FILES
			.iter()
			.flat_map(|text| {
				let file: ThemeFile =
					serde_json::from_str(text).expect("the built-in theme files are valid");
				file.themes
			})
			.filter(|theme| !theme.blur)
			.map(|mut theme| {
				// Only tells it apart from the see-through version left out above.
				theme.name = theme.name.replace(" - opaque", "");
				theme
			})
			.collect();
		themes.sort_by_key(|theme| theme.name.to_lowercase());
		themes
	})
}

/// The theme with this name, or One Dark if there is none.
fn find_theme(name: &str) -> &'static ColorTheme {
	let find = |name| themes().iter().find(|theme| theme.name == name);
	find(name)
		.or_else(|| find(DEFAULT_THEME))
		.expect("One Dark is built in")
}

/// Reads `#rrggbb` or `#rrggbbaa`.
fn parse(text: &str) -> Option<Hsla> {
	let digits = text.strip_prefix('#')?;
	let value = u32::from_str_radix(digits, 16).ok()?;
	let [r, g, b, a] = match digits.len() {
		6 => value << 8 | 0xff,
		8 => value,
		_ => return None,
	}
	.to_be_bytes()
	.map(|part| f32::from(part) / 255.0);
	Some(Rgba { r, g, b, a }.into())
}

/// The normal and the fixed-width font chosen in KDE's settings, or else the system's usual ones.
/// Read once.
fn desktop_fonts() -> &'static (String, String) {
	static FONTS: OnceLock<(String, String)> = OnceLock::new();
	FONTS.get_or_init(|| {
		let text = store::config_dir()
			.and_then(|folder| std::fs::read_to_string(folder.join("kdeglobals")).ok())
			.unwrap_or_default();
		(
			font_in(&text, "font=").unwrap_or_else(|| usual_font("sans-serif")),
			font_in(&text, "fixed=").unwrap_or_else(|| usual_font("monospace")),
		)
	})
}

/// The font that the system uses for `sans-serif` or `monospace`. GPUI only knows fonts by their
/// own names.
fn usual_font(kind: &str) -> String {
	std::process::Command::new("fc-match")
		.args(["--format", "%{family[0]}", kind])
		.output()
		.ok()
		.and_then(|output| String::from_utf8(output.stdout).ok())
		.filter(|name| !name.is_empty())
		.unwrap_or_else(|| kind.to_owned())
}

/// Finds `fixed=IBM Plex Mono,10,…` in the `[General]` part of kdeglobals.
fn font_in(kdeglobals: &str, key: &str) -> Option<String> {
	let family = kdeglobals
		.lines()
		.skip_while(|line| line.trim() != "[General]")
		.skip(1)
		.take_while(|line| !line.starts_with('['))
		.find_map(|line| line.strip_prefix(key))?
		.split(',')
		.next()?
		.trim();
	(!family.is_empty()).then(|| family.to_owned())
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::ui::COLOR_KEYS;

	#[test]
	fn reading_colors() {
		assert_eq!(parse("#ffffff"), Some(rgb(WHITE).into()));
		assert_eq!(parse("#ffffff00").map(|color| color.a), Some(0.0));
		assert_eq!(parse("#0102"), None);
		assert_eq!(parse("red"), None);
	}

	#[test]
	fn every_theme_color_can_be_read() {
		assert!(themes().len() > 10);
		for theme in themes() {
			assert!(["dark", "light"].contains(&theme.appearance.as_str()));
			for (name, color) in &theme.colors {
				assert!(
					COLOR_KEYS.contains(&name.as_str()),
					"{}: {name}",
					theme.name
				);
				assert!(parse(color).is_some(), "{}: {name} {color}", theme.name);
			}
		}
	}

	#[test]
	fn unknown_names_give_the_default_theme() {
		assert_eq!(find_theme("no such theme").name, DEFAULT_THEME);
	}

	#[test]
	fn ink_only_colors_the_retro_look() {
		let ink = Hsla::from(rgb(INKS[1].1));
		assert_eq!(look(true, "green", DEFAULT_THEME).foreground, ink);
		assert_ne!(look(false, "green", DEFAULT_THEME).foreground, ink);
		assert_ne!(look(true, "", DEFAULT_THEME).foreground, ink);
	}

	#[test]
	fn the_window_hides_what_is_behind_it() {
		for theme in themes() {
			let look = look(false, "", &theme.name);
			assert_eq!(look.background.a, 1.0, "{}", theme.name);
			assert_eq!(look.title_bar.a, 1.0, "{}", theme.name);
		}
	}

	#[test]
	fn finds_the_desktop_fonts() {
		let text = "[Other]\nfixed=Wrong,9\n\n[General]\nfont=Sans,10\nfixed=IBM Plex Mono,10,-1\n";
		assert_eq!(font_in(text, "fixed=").as_deref(), Some("IBM Plex Mono"));
		assert_eq!(font_in(text, "font=").as_deref(), Some("Sans"));
		assert_eq!(
			font_in("[General]\nfont=Sans\n[Other]\nfixed=Wrong", "fixed="),
			None
		);
		assert_eq!(font_in("", "font="), None);
	}
}
