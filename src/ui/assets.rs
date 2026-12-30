// SPDX-License-Identifier: GPL-3.0-or-later
// Adapted from Audious (crates/audious-gui/src/ui), Copyright (c) 2026 mnstr0, Apache-2.0.

//! Files built into the program that GPUI loads by path, such as icons.
//!
//! GPUI asks an *asset source* for files like `"icons/play.svg"`. Ours serves the icons in
//! `assets/icons/`, copied into the program when it is compiled (see
//! [`IconName::svg`]).

use std::borrow::Cow;

use gpui::{AssetSource, Result, SharedString};

use super::IconName;

/// The app's asset source: our embedded icons.
pub struct Assets;

/// Our embedded icon at `path` (e.g. `"icons/play.svg"`), if we have one.
fn our_icon(path: &str) -> Option<&'static [u8]> {
	let file = path.strip_prefix("icons/")?;
	let (file, pixel) = match file.strip_prefix("pixel/") {
		Some(file) => (file, true),
		None => (file, false),
	};
	let icon = IconName::ALL.iter().find(|icon| icon.file() == file)?;
	Some(if pixel { icon.pixel_svg() } else { icon.svg() })
}

impl AssetSource for Assets {
	fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
		match our_icon(path) {
			Some(bytes) => Ok(Some(Cow::Borrowed(bytes))),
			None => Ok(None),
		}
	}

	fn list(&self, path: &str) -> Result<Vec<SharedString>> {
		Ok(IconName::ALL
			.iter()
			.flat_map(|icon| [icon.path(), icon.pixel_path()])
			.filter(|full| full.starts_with(path))
			.collect())
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn every_icon_name_has_embedded_svg() {
		for &icon in IconName::ALL {
			let bytes =
				our_icon(&icon.path()).unwrap_or_else(|| panic!("{icon:?} has no embedded file"));
			assert!(bytes.starts_with(b"<svg"), "{icon:?} is not an SVG");
			let pixel = our_icon(&icon.pixel_path())
				.unwrap_or_else(|| panic!("{icon:?} has no embedded pixel version"));
			assert!(pixel.starts_with(b"<svg"), "{icon:?}'s pixels are no SVG");
			assert_ne!(pixel, bytes, "{icon:?}'s pixel version is the normal one");
		}
	}

	#[test]
	fn unknown_paths_are_not_ours() {
		assert!(our_icon("icons/nope.svg").is_none());
		assert!(our_icon("play.svg").is_none());
	}
}
