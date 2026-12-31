// SPDX-License-Identifier: GPL-3.0-or-later
// Adapted from Audious (crates/audious-gui/src/ui), Copyright (c) 2026 mnstr0, Apache-2.0.

//! How the interface is drawn, apart from its colors: the shape of corners, which icons, how a
//! switch looks. Colors come from the theme, and any style goes with any theme.
//!
//! A [`Style`] is a list of parts, each on or off. Widgets ask about the part they draw
//! (`theme.style.pixel_icons`), never which style it is, so a new style needs no changes in them
//! unless it brings a part that doesn't exist yet.
//!
//! To add a style: add its name to `InterfaceStyle` in the library's settings, a list of parts
//! here, and the line that joins the two in `style_parts` in `crate::theme` (the compiler asks
//! for it). Then offer it in Settings → Appearance.

use gpui::Styled;

use super::Theme;

/// The parts a style is made of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Style {
	/// Corners are square rather than rounded (see [`Corners`]).
	pub square_corners: bool,
	/// Icons are the pixel versions in `assets/icons/pixel/`.
	pub pixel_icons: bool,
	/// All text is in the monospaced font, not just numbers and file details.
	pub mono_text: bool,
	/// Slanted lines fill the space between a dialog's title and its close button.
	pub hatched_titles: bool,
	/// A switch's knob looks like a gap in its track rather than a white dot.
	pub hollow_knobs: bool,
	/// The spectrum's bars are stacks of blocks.
	pub block_spectrum: bool,
	/// Covers can be drawn in two of the theme's colors: the small ones in track popups and the
	/// one in the now-playing panel, each if its setting is on.
	pub two_color_covers: bool,
}

impl Style {
	/// The normal look.
	pub const STANDARD: Self = Self {
		square_corners: false,
		pixel_icons: false,
		mono_text: false,
		hatched_titles: false,
		hollow_knobs: false,
		block_spectrum: false,
		two_color_covers: false,
	};

	/// Like an old screen.
	pub const RETRO: Self = Self {
		square_corners: true,
		pixel_icons: true,
		mono_text: true,
		hatched_titles: true,
		hollow_knobs: true,
		block_spectrum: true,
		two_color_covers: true,
	};
}

/// Rounded corners that are square in styles with square corners. Use these instead of GPUI's
/// `rounded_md()` and the like, which are round in every style.
pub trait Corners: Styled + Sized {
	fn corners_sm(self, theme: &Theme) -> Self {
		if theme.style.square_corners {
			self
		} else {
			self.rounded_sm()
		}
	}

	fn corners_md(self, theme: &Theme) -> Self {
		if theme.style.square_corners {
			self
		} else {
			self.rounded_md()
		}
	}

	fn corners_lg(self, theme: &Theme) -> Self {
		if theme.style.square_corners {
			self
		} else {
			self.rounded_lg()
		}
	}

	/// As round as possible: a circle, or a bar with round ends.
	fn corners_full(self, theme: &Theme) -> Self {
		if theme.style.square_corners {
			self
		} else {
			self.rounded_full()
		}
	}
}

/// Everything GPUI can style gets these methods.
impl<E: Styled> Corners for E {}
