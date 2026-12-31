// SPDX-License-Identifier: GPL-3.0-or-later

//! Keys as text, the way GPUI and Zed write them: `ctrl-shift-s`, `space`, `#`. The actions, the
//! panels and the user's `shortcuts.json` all use this. People see [`label`] instead.

use gpui::{Keystroke, OperatingSystem};

use crate::ui::keys::parse_key;
use crate::ui::menu::shortcut_text;

/// A pressed key as text. The same keys always give the same text, so it can be compared.
pub fn text(key: &Keystroke) -> String {
	key.unparse(OperatingSystem::Linux)
}

/// A key typed by hand, written as [`text`] does: `Shift-Ctrl-S` becomes `ctrl-shift-s`. `None`
/// if it can't be a key.
pub fn tidy(key: &str) -> Option<String> {
	let key = parse_key(key).ok()?;
	// GPUI takes any word for the name of a key, also a whole `Ctrl+S`.
	let is_name = key.key.chars().count() == 1
		|| (key.key.chars()).all(|letter| letter.is_alphanumeric() || letter == '_');
	(is_name && !key.key.is_empty()).then(|| text(&key))
}

/// How a key is shown in the window: `Ctrl+Shift+S`.
pub fn label(key: &str) -> String {
	parse_key(key).map_or_else(|_| key.to_owned(), |key| shortcut_text(&[key]))
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::actions::ACTIONS;

	#[test]
	fn default_keys_are_written_as_gpui_does() {
		for action in ACTIONS {
			for key in action.keys {
				assert_eq!(tidy(key).as_deref(), Some(*key), "{}", action.name);
			}
		}
	}

	#[test]
	fn keys_typed_by_hand_are_tidied() {
		for (typed, tidied) in [
			("Shift-Ctrl-S", Some("ctrl-shift-s")),
			("cmd-shift-alt-F5", Some("alt-super-shift-f5")),
			("ctrl--", Some("ctrl--")),
			("-", Some("-")),
			("+", Some("+")),
			("ü", Some("ü")),
			("shift-kp_enter", Some("shift-kp_enter")),
			("", None),
			("Ctrl+S", None),
			("ctrl-a-b", None),
		] {
			assert_eq!(tidy(typed).as_deref(), tidied, "{typed}");
		}
	}

	#[test]
	fn labels_are_for_people() {
		for (key, shown) in [
			("ctrl-shift-s", "Ctrl+Shift+S"),
			("alt-shift-w", "Alt+Shift+W"),
			("ctrl-right", "Ctrl+→"),
			("escape", "Esc"),
			("f11", "F11"),
			("#", "#"),
			("ctrl--", "Ctrl+-"),
		] {
			assert_eq!(label(key), shown);
		}
	}
}
