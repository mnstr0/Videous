// SPDX-License-Identifier: GPL-3.0-or-later
// Follows Audious (crates/audious-gui/src/about_dialog.rs),
// Copyright (c) 2026 mnstr0, Apache-2.0.

//! The license texts behind "Show license texts" in the About window. They ask
//! to go along with the program. The credits themselves are in
//! `src/qml/AboutText.qml`.

/// Work from another project that is part of the program.
pub struct Notice {
	pub name: &'static str,
	/// Who made it and how Videous uses it.
	pub credit: &'static str,
	pub license: &'static str,
}

const fn notice(name: &'static str, credit: &'static str, license: &'static str) -> Notice {
	Notice {
		name,
		credit,
		license,
	}
}

pub const NOTICES: &[Notice] = &[
	notice(
		"Which file came from where",
		"",
		include_str!("../THIRD_PARTY.md"),
	),
	notice(
		"Videous and Haruna",
		"Haruna: Copyright 2020-2026 George Florea Bănuș, Copyright 2025 Muhammet Sadık Uğursoy. \
		 Both are under the GNU General Public License, version 3 or later.",
		include_str!("../LICENSE"),
	),
	notice(
		"Audious",
		"Copyright (c) 2026 mnstr0. Changed for Videous. Under the Apache License 2.0.",
		concat!(
			include_str!("../assets/licenses/NOTICE-audious"),
			"\n",
			include_str!("../assets/licenses/LICENSE-audious")
		),
	),
	notice(
		"Lucide icons",
		"https://lucide.dev. Audious redrew the retro ones.",
		include_str!("../assets/icons/LICENSE-LUCIDE"),
	),
	notice(
		"Catppuccin",
		"Color themes, converted by Audious.",
		include_str!("../assets/themes/LICENSE-catppuccin"),
	),
	notice(
		"Dracula",
		"Color theme, converted by Audious.",
		include_str!("../assets/themes/LICENSE-dracula"),
	),
	notice(
		"Nightfox",
		"Color themes, converted by Audious.",
		include_str!("../assets/themes/LICENSE-nightfox"),
	),
	notice(
		"One Dark and One Light",
		"Color themes, converted by Audious.",
		include_str!("../assets/themes/LICENSE-one"),
	),
	notice(
		"Tokyo Night",
		"Color themes, converted by Audious.",
		include_str!("../assets/themes/LICENSE-tokyo-night"),
	),
	notice(
		"MpvQt",
		"Copyright 2023 George Florea Bănuș. The drawing of HDR video is adapted from it. Under the \
		 GNU Lesser General Public License, version 3, which adds to the GNU General Public License \
		 shown above.",
		include_str!("../assets/licenses/LICENSE-qtbridge"),
	),
	notice(
		"Wayland protocols",
		"Descriptions of how to show HDR video on the desktop.",
		include_str!("../assets/licenses/LICENSE-wayland-protocols"),
	),
	notice(
		"Qt Bridge for Rust",
		"Copyright (C) 2025-2026 The Qt Company Ltd. Under the GNU Lesser General Public License, \
		 version 3, which adds to the GNU General Public License shown above.",
		include_str!("../assets/licenses/LICENSE-qtbridge"),
	),
	notice(
		"Other Rust libraries",
		"Each group of libraries is followed by its license text.",
		include_str!("../assets/licenses/LICENSE-rust-crates"),
	),
];

pub fn find(name: &str) -> Option<&'static Notice> {
	NOTICES.iter().find(|notice| notice.name == name)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn every_project_is_credited_in_both_places() {
		let credits = include_str!("qml/AboutText.qml");
		for name in [
			"Haruna",
			"Audious",
			"Lucide",
			"Catppuccin",
			"Dracula",
			"Nightfox",
			"One Dark and One Light",
			"Tokyo Night",
			"MpvQt",
			"Wayland protocols",
			"Qt Bridge",
		] {
			assert!(credits.contains(name), "AboutText.qml doesn't name {name}");
			let listed = NOTICES.iter().any(|notice| notice.name.contains(name));
			assert!(listed, "{name} has no license text");
		}
	}

	/// Only ideas come from these, so they need no license text.
	#[test]
	fn every_inspiration_is_credited() {
		let credits = include_str!("qml/AboutText.qml");
		for name in ["VLC by VideoLAN", "Audacious", "Zed (code editor)"] {
			assert!(credits.contains(name), "AboutText.qml doesn't name {name}");
		}
		assert!(include_str!("../THIRD_PARTY.md").contains("## VLC"));
	}

	/// If this fails, run `scripts/update-crate-licenses.py`.
	#[test]
	fn every_rust_library_we_chose_has_a_license_text() {
		let texts = find("Other Rust libraries").map_or("", |notice| notice.license);
		for name in ["cc", "libc", "serde", "serde_json"] {
			let start = format!("{name} (");
			assert!(
				texts.lines().any(|line| line.starts_with(&start)),
				"{name} has no license text"
			);
		}
	}
}
