// SPDX-License-Identifier: GPL-3.0-or-later
// Adapted from Audious (crates/audious-gui/src/retro.rs, src/theme.rs and
// src/ui/theme.rs), Copyright (c) 2026 mnstr0, Apache-2.0.

//! The window's colors, fonts and shapes.
//!
//! There are two looks. "Standard" has round corners and a theme's colors.
//! "Retro" has square corners, pixel icons and fixed-width text, in one ink
//! color on black or in a theme's colors.

use std::collections::HashMap;
use std::sync::OnceLock;

use qtbridge::qobject;
use serde::Deserialize;

use crate::store;

/// Red, green, blue and opacity.
type Color = [u8; 4];

const BLACK: Color = [0x0f, 0x10, 0x0b, 0xff];
const WHITE: Color = [0xff; 4];
const SUCCESS: Color = [0x8c, 0xba, 0x5e, 0xff];
const WARNING: Color = [0xdb, 0xb7, 0x70, 0xff];
const DANGER: Color = [0xcc, 0x66, 0x66, 0xff];

/// The retro look's own colors.
const INKS: [(&str, Color); 9] = [
	("amber", [0xf5, 0x96, 0x53, 0xff]),
	("green", [0x5f, 0xe0, 0x7a, 0xff]),
	("cyan", [0x5c, 0xd3, 0xe6, 0xff]),
	("blue", [0x8a, 0xab, 0xff, 0xff]),
	("indigo", [0xa5, 0x9e, 0xff, 0xff]),
	("violet", [0xc7, 0x92, 0xff, 0xff]),
	("pink", [0xf2, 0x8a, 0xc6, 0xff]),
	("red", [0xff, 0x87, 0x78, 0xff]),
	("white", [0xe8, 0xe8, 0xde, 0xff]),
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
	/// Made for see-through windows, which Videous doesn't have.
	#[serde(default)]
	blur: bool,
	/// Colors by name, as `#rrggbbaa` text.
	colors: HashMap<String, String>,
}

/// What QML draws with. Colors are `#aarrggbb` text, as Qt writes them.
#[derive(Clone, PartialEq)]
pub struct Theme {
	background: String,
	/// Behind popups and menus.
	popover: String,
	text: String,
	muted_text: String,
	accent: String,
	bar: String,
	track: String,
	border: String,
	hover: String,
	pressed: String,
	/// Dimmed drawings: the paused seek bar, the lines beside a popup's title.
	hatch: String,
	success: String,
	warning: String,
	danger: String,
	retro: bool,
	/// How round buttons and list rows are.
	small_radius: i32,
	/// How round popups and boxes are.
	radius: i32,
	icon_folder: String,
	font_family: String,
	/// For times and technical details.
	mono_font_family: String,
}

impl Default for Theme {
	fn default() -> Self {
		Self::new(false, "", DEFAULT_THEME)
	}
}

impl Theme {
	/// `ink` is only used by the retro look. When it is empty (or unknown), the
	/// colors come from the theme called `theme`.
	fn new(retro: bool, ink: &str, theme: &str) -> Self {
		let colors = match INKS.iter().find(|(name, _)| *name == ink) {
			Some((_, ink)) if retro => Self::from_ink(*ink),
			_ => Self::from_theme(find_theme(theme)),
		};
		if retro { colors.squared() } else { colors }
	}

	/// The same colors with the retro look's shapes and font.
	fn squared(self) -> Self {
		Self {
			retro: true,
			small_radius: 0,
			radius: 0,
			icon_folder: "qrc:/icons/pixel/".to_owned(),
			font_family: self.mono_font_family.clone(),
			..self
		}
	}

	/// One ink on black, like an old screen.
	fn from_ink(ink: Color) -> Self {
		let (font, mono) = desktop_fonts();
		let shade = |amount| hex(mix(BLACK, ink, amount));
		Self {
			background: hex(BLACK),
			popover: hex(BLACK),
			text: hex(ink),
			muted_text: shade(0.82),
			accent: hex(mix(ink, WHITE, 0.45)),
			bar: hex(ink),
			track: shade(0.22),
			border: shade(0.45),
			hover: shade(0.11),
			pressed: shade(0.22),
			hatch: shade(0.45),
			success: hex(SUCCESS),
			warning: hex(WARNING),
			danger: hex(DANGER),
			retro: false,
			small_radius: 4,
			radius: 8,
			icon_folder: "qrc:/icons/".to_owned(),
			font_family: font.clone(),
			mono_font_family: mono.clone(),
		}
	}

	/// A theme's colors. Those it leaves out are worked out from the others.
	fn from_theme(theme: &ColorTheme) -> Self {
		let pick = |name: &str, fallback| {
			let color = theme.colors.get(name).and_then(|text| parse(text));
			color.unwrap_or(fallback)
		};
		let (paper, ink) = if theme.appearance == "light" {
			([0xfa, 0xfa, 0xfa, 0xff], [0x29, 0x29, 0x29, 0xff])
		} else {
			([0x29, 0x29, 0x29, 0xff], [0xfa, 0xfa, 0xfa, 0xff])
		};
		let (font, mono) = desktop_fonts();
		let background = solid(pick("window_background", paper));
		let text = pick("foreground", ink);
		let muted_text = pick("muted_foreground", faded(text, 0.7));
		let accent = pick("primary", text);
		Self {
			background: hex(background),
			popover: hex(solid(pick("popover", pick("sidebar", background)))),
			text: hex(text),
			muted_text: hex(muted_text),
			accent: hex(accent),
			bar: hex(pick("bar", accent)),
			track: hex(pick("primary_track", faded(accent, 0.2))),
			border: hex(pick("border", faded(muted_text, 0.3))),
			hover: hex(pick("list_hover", faded(text, 0.08))),
			pressed: hex(pick("list_active", faded(text, 0.15))),
			hatch: hex(mix(background, text, 0.45)),
			success: hex(pick("success", SUCCESS)),
			warning: hex(pick("warning", WARNING)),
			danger: hex(pick("danger", DANGER)),
			retro: false,
			small_radius: 4,
			radius: 8,
			icon_folder: "qrc:/icons/".to_owned(),
			font_family: font.clone(),
			mono_font_family: mono.clone(),
		}
	}
}

#[qobject(Singleton)]
impl Theme {
	qproperty!("background", Member = background, Notify = changed);
	qproperty!("popover", Member = popover, Notify = changed);
	qproperty!("text", Member = text, Notify = changed);
	qproperty!("mutedText", Member = muted_text, Notify = changed);
	qproperty!("accent", Member = accent, Notify = changed);
	qproperty!("bar", Member = bar, Notify = changed);
	qproperty!("track", Member = track, Notify = changed);
	qproperty!("border", Member = border, Notify = changed);
	qproperty!("hover", Member = hover, Notify = changed);
	qproperty!("pressed", Member = pressed, Notify = changed);
	qproperty!("hatch", Member = hatch, Notify = changed);
	qproperty!("success", Member = success, Notify = changed);
	qproperty!("warning", Member = warning, Notify = changed);
	qproperty!("danger", Member = danger, Notify = changed);
	qproperty!("retro", Member = retro, Notify = changed);
	qproperty!("fontFamily", Member = font_family, Notify = changed);
	qproperty!(
		"monoFontFamily",
		Member = mono_font_family,
		Notify = changed
	);
	qproperty!("smallRadius", Member = small_radius, Notify = changed);
	qproperty!("radius", Member = radius, Notify = changed);
	qproperty!("iconFolder", Member = icon_folder, Notify = changed);

	#[qsignal]
	fn changed(&mut self);

	/// Changes the look of the whole window.
	#[qslot]
	fn apply(&mut self, retro: bool, ink: String, theme: String) {
		let look = Self::new(retro, &ink, &theme);
		if look != *self {
			*self = look;
			self.changed();
		}
	}

	#[qslot]
	fn names(&self) -> Vec<String> {
		themes().iter().map(|theme| theme.name.clone()).collect()
	}

	/// `dark` or `light`.
	#[qslot]
	fn appearance(&self, name: String) -> String {
		find_theme(&name).appearance.clone()
	}

	#[qslot(qml_name = "inkNames")]
	fn ink_names(&self) -> Vec<String> {
		INKS.iter().map(|(name, _)| (*name).to_owned()).collect()
	}

	#[qslot(qml_name = "inkColors")]
	fn ink_colors(&self) -> Vec<String> {
		INKS.iter().map(|(_, color)| hex(*color)).collect()
	}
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

/// A color part way between two others: 0.0 gives `from`, 1.0 gives `to`.
fn mix(from: Color, to: Color, amount: f32) -> Color {
	std::array::from_fn(|i| {
		let (from, to) = (f32::from(from[i]), f32::from(to[i]));
		(from + (to - from) * amount).round() as u8
	})
}

fn faded([red, green, blue, opacity]: Color, amount: f32) -> Color {
	let opacity = (f32::from(opacity) * amount).round() as u8;
	[red, green, blue, opacity]
}

fn solid([red, green, blue, _]: Color) -> Color {
	[red, green, blue, 0xff]
}

/// Reads `#rrggbb` or `#rrggbbaa`.
fn parse(text: &str) -> Option<Color> {
	let digits = text.strip_prefix('#')?;
	let value = u32::from_str_radix(digits, 16).ok()?;
	match digits.len() {
		6 => Some((value << 8 | 0xff).to_be_bytes()),
		8 => Some(value.to_be_bytes()),
		_ => None,
	}
}

/// Writes a color the way Qt reads it, with the opacity first.
fn hex([red, green, blue, opacity]: Color) -> String {
	format!("#{opacity:02x}{red:02x}{green:02x}{blue:02x}")
}

/// The normal and the fixed-width font chosen in KDE's settings, read once.
fn desktop_fonts() -> &'static (String, String) {
	static FONTS: OnceLock<(String, String)> = OnceLock::new();
	FONTS.get_or_init(|| {
		let text = store::config_dir()
			.and_then(|folder| std::fs::read_to_string(folder.join("kdeglobals")).ok())
			.unwrap_or_default();
		(
			font_in(&text, "font=").unwrap_or_else(|| "sans-serif".to_owned()),
			font_in(&text, "fixed=").unwrap_or_else(|| "monospace".to_owned()),
		)
	})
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

	#[test]
	fn mixing_colors() {
		let ink = INKS[0].1;
		assert_eq!(mix(BLACK, ink, 0.0), BLACK);
		assert_eq!(mix(BLACK, ink, 1.0), ink);
		assert_eq!(hex(mix([0, 0, 0, 0xff], WHITE, 0.5)), "#ff808080");
	}

	#[test]
	fn reading_colors() {
		assert_eq!(parse("#010203"), Some([1, 2, 3, 0xff]));
		assert_eq!(parse("#01020304"), Some([1, 2, 3, 4]));
		assert_eq!(parse("#0102"), None);
		assert_eq!(parse("red"), None);
	}

	#[test]
	fn every_theme_color_can_be_read() {
		assert!(themes().len() > 10);
		for theme in themes() {
			assert!(["dark", "light"].contains(&theme.appearance.as_str()));
			for (name, color) in &theme.colors {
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
		let ink = hex(INKS[1].1);
		assert_eq!(Theme::new(true, "green", DEFAULT_THEME).text, ink);
		assert_ne!(Theme::new(false, "green", DEFAULT_THEME).text, ink);
		assert_ne!(Theme::new(true, "", DEFAULT_THEME).text, ink);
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
