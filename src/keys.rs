// SPDX-License-Identifier: GPL-3.0-or-later

//! Writes pressed keys the way `actions.rs` and the user's `shortcuts.json` do: `Ctrl+Shift+S`,
//! `Space`, `#`. (This is Qt's notation, which Videous has always used for them.)

use gpui::Keystroke;

pub fn text(key: &Keystroke) -> String {
	let name = match key.key.as_str() {
		"space" => "Space",
		"backspace" => "Backspace",
		"escape" => "Esc",
		"enter" => "Return",
		"tab" => "Tab",
		"delete" => "Del",
		"insert" => "Ins",
		"home" => "Home",
		"end" => "End",
		"pageup" => "PgUp",
		"pagedown" => "PgDown",
		"left" => "Left",
		"right" => "Right",
		"up" => "Up",
		"down" => "Down",
		"menu" => "Menu",
		// Letters and the F keys. Signs have no capital letters, so they stay as they are.
		other => &other.to_uppercase(),
	};
	let held = &key.modifiers;
	let mut text = String::new();
	for (is_held, modifier) in [
		(held.platform, "Meta+"),
		(held.control, "Ctrl+"),
		(held.alt, "Alt+"),
		(held.shift, "Shift+"),
	] {
		if is_held {
			text += modifier;
		}
	}
	text + name
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::actions::ACTIONS;

	fn parse(key: &'static str) -> String {
		text(&Keystroke::parse(key).expect("GPUI knows this key"))
	}

	#[test]
	fn matches_the_default_keys() {
		for (pressed, action) in [
			("space", "playPause"),
			("shift-space", "stop"),
			("ctrl-shift-s", "settings"),
			("ctrl-right", "seekForwardMedium"),
			("shift-d", "next"),
			("f11", "toggleFullscreen"),
			("escape", "exitFullscreen"),
			("backspace", "speedReset"),
			("menu", "contextMenu"),
			("#", "audioNext"),
			("[", "speedDown"),
			(".", "frameForward"),
		] {
			let name = parse(pressed);
			let found = ACTIONS.iter().find(|a| a.keys.contains(&name.as_str()));
			assert_eq!(found.map(|a| a.name), Some(action), "{pressed} is {name}");
		}
	}
}
