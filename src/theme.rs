// SPDX-License-Identifier: GPL-3.0-or-later
// Adapted from Audious (crates/audious-gui/src/retro.rs and src/ui/theme.rs),
// Copyright (c) 2026 mnstr0, Apache-2.0.

//! The window's colors and font: Audious's retro look in amber, one ink on
//! black. More themes come with the settings.

use std::path::PathBuf;

use qtbridge::qobject;

type Rgb = [u8; 3];

const INK: Rgb = [0xf5, 0x96, 0x53];
const PAPER: Rgb = [0x0f, 0x10, 0x0b];
const WHITE: Rgb = [0xff, 0xff, 0xff];

/// The colors QML draws with, as `#rrggbb` text.
pub struct Theme {
	background: String,
	text: String,
	muted_text: String,
	accent: String,
	bar: String,
	track: String,
	border: String,
	hover: String,
	pressed: String,
	success: String,
	warning: String,
	danger: String,
	font_family: String,
}

impl Default for Theme {
	fn default() -> Self {
		let shade = |amount| hex(mix(PAPER, INK, amount));
		Self {
			background: hex(PAPER),
			text: hex(INK),
			muted_text: shade(0.82),
			accent: hex(mix(INK, WHITE, 0.45)),
			bar: hex(INK),
			track: shade(0.22),
			border: shade(0.45),
			hover: shade(0.11),
			pressed: shade(0.22),
			success: "#8cba5e".to_owned(),
			warning: "#dbb770".to_owned(),
			danger: "#cc6666".to_owned(),
			font_family: desktop_fixed_font().unwrap_or_else(|| "monospace".to_owned()),
		}
	}
}

#[qobject(Singleton)]
impl Theme {
	qproperty!("background", Member = background, Constant);
	qproperty!("text", Member = text, Constant);
	qproperty!("mutedText", Member = muted_text, Constant);
	qproperty!("accent", Member = accent, Constant);
	qproperty!("bar", Member = bar, Constant);
	qproperty!("track", Member = track, Constant);
	qproperty!("border", Member = border, Constant);
	qproperty!("hover", Member = hover, Constant);
	qproperty!("pressed", Member = pressed, Constant);
	qproperty!("success", Member = success, Constant);
	qproperty!("warning", Member = warning, Constant);
	qproperty!("danger", Member = danger, Constant);
	qproperty!("fontFamily", Member = font_family, Constant);
}

/// A color part way between two others: 0.0 gives `from`, 1.0 gives `to`.
fn mix(from: Rgb, to: Rgb, amount: f32) -> Rgb {
	std::array::from_fn(|i| {
		let (from, to) = (f32::from(from[i]), f32::from(to[i]));
		(from + (to - from) * amount).round() as u8
	})
}

fn hex([red, green, blue]: Rgb) -> String {
	format!("#{red:02x}{green:02x}{blue:02x}")
}

/// The fixed-width font chosen in KDE's settings, if there is one.
fn desktop_fixed_font() -> Option<String> {
	let config_dir = std::env::var_os("XDG_CONFIG_HOME")
		.map(PathBuf::from)
		.or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".config")))?;
	let text = std::fs::read_to_string(config_dir.join("kdeglobals")).ok()?;
	fixed_font_in(&text)
}

/// Finds `fixed=IBM Plex Mono,10,…` in the `[General]` part of kdeglobals.
fn fixed_font_in(kdeglobals: &str) -> Option<String> {
	let family = kdeglobals
		.lines()
		.skip_while(|line| line.trim() != "[General]")
		.skip(1)
		.take_while(|line| !line.starts_with('['))
		.find_map(|line| line.strip_prefix("fixed="))?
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
		assert_eq!(mix(PAPER, INK, 0.0), PAPER);
		assert_eq!(mix(PAPER, INK, 1.0), INK);
		assert_eq!(hex(mix([0, 0, 0], WHITE, 0.5)), "#808080");
	}

	#[test]
	fn finds_the_desktop_font() {
		let text = "[Other]\nfixed=Wrong,9\n\n[General]\nfont=Sans,10\nfixed=IBM Plex Mono,10,-1\n";
		assert_eq!(fixed_font_in(text).as_deref(), Some("IBM Plex Mono"));
		assert_eq!(
			fixed_font_in("[General]\nfont=Sans\n[Other]\nfixed=Wrong"),
			None
		);
		assert_eq!(fixed_font_in(""), None);
	}
}
