// SPDX-License-Identifier: GPL-3.0-or-later

//! Everything the player can be told to do.
//!
//! As in Haruna, each action has a name, and buttons, menus and keys all use
//! that name. What an action does is in `src/state.rs` and `src/workspace.rs`. The default
//! keys follow Audious, and `src/shortcuts.rs` has the user's own.

pub struct Action {
	pub name: &'static str,
	/// The text shown in menus and tooltips. `AppState::action_text` replaces `{small}`,
	/// `{medium}` and `{big}` with the seek steps from the settings.
	pub text: &'static str,
	/// The keys that usually run it, as in `keys.rs`. The first is shown in
	/// menus. A sign that needs Shift is written as itself: `#`, not `Shift+3`.
	pub keys: &'static [&'static str],
}

const fn action(name: &'static str, text: &'static str, keys: &'static [&'static str]) -> Action {
	Action { name, text, keys }
}

pub const ACTIONS: &[Action] = &[
	action("openFile", "Open File…", &["Ctrl+O"]),
	action("openFolder", "Open Folder…", &[]),
	action("addFiles", "Add Files…", &[]),
	action("addFolder", "Add Folder…", &[]),
	action("addLibrary", "Add Library…", &[]),
	action("savePlaylist", "Save a Copy…", &[]),
	action("settings", "Settings…", &["Ctrl+Shift+S"]),
	action("selectTheme", "Select Theme…", &["Shift+T"]),
	action("about", "About Videous…", &[]),
	action("quit", "Quit", &["Ctrl+Q"]),
	action("playPause", "Play / Pause", &["Space"]),
	action("stop", "Stop", &["Shift+Space"]),
	action("next", "Next File", &["Shift+D"]),
	action("previous", "Previous File", &["Shift+A"]),
	action("repeat", "Change Repeat", &["R"]),
	action("shuffle", "Shuffle", &["Shift+R"]),
	action("seekForwardSmall", "Forward {small} s", &["D", "Right"]),
	action("seekBackwardSmall", "Back {small} s", &["A", "Left"]),
	action("seekForwardMedium", "Forward {medium} s", &["Ctrl+Right"]),
	action("seekBackwardMedium", "Back {medium} s", &["Ctrl+Left"]),
	action("seekForwardBig", "Forward {big} s", &["W", "Up"]),
	action("seekBackwardBig", "Back {big} s", &["S", "Down"]),
	action("frameForward", "Next Frame", &["."]),
	action("frameBackward", "Previous Frame", &[","]),
	action("speedUp", "Faster", &["]"]),
	action("speedDown", "Slower", &["["]),
	action("speedReset", "Normal Speed", &["Backspace"]),
	action("screenshot", "Take Screenshot", &["Shift+P"]),
	action("volumeUp", "Volume Up", &["Shift+W", "Shift+Up"]),
	action("volumeDown", "Volume Down", &["Shift+S", "Shift+Down"]),
	action("mute", "Mute", &["V"]),
	action("audioNext", "Next Audio Track", &["#"]),
	action("audioPrevious", "Previous Audio Track", &["@"]),
	action("exclusive", "Exclusive Output", &["Ctrl+Shift+X"]),
	action("subtitleToggle", "Show Subtitles", &["Ctrl+S"]),
	action("subtitleNext", "Next Subtitle Track", &["J"]),
	action("subtitlePrevious", "Previous Subtitle Track", &["Shift+J"]),
	action("subtitleLater", "Subtitles 0.1 s Later", &["Shift+Z"]),
	action("subtitleEarlier", "Subtitles 0.1 s Earlier", &["Z"]),
	action("addSubtitle", "Add Subtitle File…", &["Ctrl+Shift+O"]),
	action("library", "Library", &["Ctrl+B"]),
	action("playlist", "Playlist", &["Ctrl+P"]),
	action("nowPlaying", "Now Playing", &["Ctrl+Shift+B"]),
	action("contextMenu", "Video Menu", &["Menu"]),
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
	fn every_action_does_something() {
		let code = concat!(include_str!("state.rs"), include_str!("workspace.rs"));
		for action in ACTIONS {
			let case = format!("\"{}\" =>", action.name);
			let shared = format!("\"{}\"\n", action.name);
			let shared_line = format!("\"{}\" |", action.name);
			let last = format!("| \"{}\" =>", action.name);
			assert!(
				code.contains(&case)
					|| code.contains(&shared)
					|| code.contains(&shared_line)
					|| code.contains(&last),
				"nothing runs {}",
				action.name
			);
		}
	}
}
