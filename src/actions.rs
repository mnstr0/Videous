// SPDX-License-Identifier: GPL-3.0-or-later

//! Everything the player can be told to do.
//!
//! As in Haruna, each action has a name, and buttons, menus and keys all use
//! that name. What an action does is in `src/qml/Actions.qml`. The default
//! keys follow Audious.

pub struct Action {
	pub name: &'static str,
	/// The text shown in menus and tooltips.
	pub text: &'static str,
	/// The keys that run it, in Qt's notation. The first is shown in menus.
	pub keys: &'static [&'static str],
}

const fn action(name: &'static str, text: &'static str, keys: &'static [&'static str]) -> Action {
	Action { name, text, keys }
}

pub const ACTIONS: &[Action] = &[
	action("openFile", "Open File…", &["Ctrl+O"]),
	action("quit", "Quit", &["Ctrl+Q"]),
	action("playPause", "Play / Pause", &["Space"]),
	action("stop", "Stop", &["Shift+Space"]),
	action("seekForwardSmall", "Forward 5 s", &["D", "Right"]),
	action("seekBackwardSmall", "Back 5 s", &["A", "Left"]),
	action("seekForwardMedium", "Forward 15 s", &["Ctrl+Right"]),
	action("seekBackwardMedium", "Back 15 s", &["Ctrl+Left"]),
	action("seekForwardBig", "Forward 30 s", &["W", "Up"]),
	action("seekBackwardBig", "Back 30 s", &["S", "Down"]),
	action("volumeUp", "Volume Up", &["Shift+W", "Shift+Up"]),
	action("volumeDown", "Volume Down", &["Shift+S", "Shift+Down"]),
	action("mute", "Mute", &["V"]),
	action("toggleFullscreen", "Full Screen", &["F11", "F"]),
	action("exitFullscreen", "Leave Full Screen", &["Esc"]),
];

pub fn find(name: &str) -> Option<&'static Action> {
	ACTIONS.iter().find(|action| action.name == name)
}

#[cfg(test)]
mod tests {
	use super::*;
	use std::collections::HashSet;

	#[test]
	fn names_and_keys_are_used_once() {
		let mut seen = HashSet::new();
		for action in ACTIONS {
			assert!(seen.insert(action.name), "{} is listed twice", action.name);
			for key in action.keys {
				assert!(seen.insert(key), "{key} has two actions");
			}
		}
	}

	#[test]
	fn qml_can_run_every_action() {
		let qml = include_str!("qml/Actions.qml");
		for action in ACTIONS {
			let case = format!("case \"{}\":", action.name);
			assert!(qml.contains(&case), "Actions.qml has no {case}");
		}
	}
}
