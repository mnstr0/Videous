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
	/// menus. A sign that needs Shift is written as itself: `#`, not `shift-3`.
	pub keys: &'static [&'static str],
}

const fn action(name: &'static str, text: &'static str, keys: &'static [&'static str]) -> Action {
	Action { name, text, keys }
}

pub const ACTIONS: &[Action] = &[
	action("openFile", "Open File…", &["ctrl-o"]),
	action("openFolder", "Open Folder…", &[]),
	action("addFiles", "Add Files…", &[]),
	action("addFolder", "Add Folder…", &[]),
	action("addLibrary", "Add Library…", &[]),
	action("savePlaylist", "Save a Copy…", &[]),
	action("settings", "Settings…", &["ctrl-shift-s"]),
	action("selectTheme", "Select Theme…", &["shift-t"]),
	action("about", "About Videous…", &[]),
	action("quit", "Quit", &["ctrl-q"]),
	action("playPause", "Play / Pause", &["space"]),
	action("stop", "Stop", &["shift-space"]),
	action("next", "Next File", &["shift-d"]),
	action("previous", "Previous File", &["shift-a"]),
	action("repeat", "Change Repeat", &["r"]),
	action("shuffle", "Shuffle", &["shift-r"]),
	action("seekForwardSmall", "Forward {small} s", &["d", "right"]),
	action("seekBackwardSmall", "Back {small} s", &["a", "left"]),
	action("seekForwardMedium", "Forward {medium} s", &["ctrl-right"]),
	action("seekBackwardMedium", "Back {medium} s", &["ctrl-left"]),
	action("seekForwardBig", "Forward {big} s", &["w", "up"]),
	action("seekBackwardBig", "Back {big} s", &["s", "down"]),
	action("frameForward", "Next Frame", &["."]),
	action("frameBackward", "Previous Frame", &[","]),
	action("speedUp", "Faster", &["]"]),
	action("speedDown", "Slower", &["["]),
	action("speedReset", "Normal Speed", &["backspace"]),
	action("screenshot", "Take Screenshot", &["shift-p"]),
	action("volumeUp", "Volume Up", &["shift-w", "shift-up"]),
	action("volumeDown", "Volume Down", &["shift-s", "shift-down"]),
	action("mute", "Mute", &["v"]),
	action("audioNext", "Next Audio Track", &["#"]),
	action("audioPrevious", "Previous Audio Track", &["@"]),
	action("exclusive", "Exclusive Output", &["ctrl-shift-x"]),
	action("subtitleToggle", "Show Subtitles", &["ctrl-s"]),
	action("subtitleNext", "Next Subtitle Track", &["j"]),
	action("subtitlePrevious", "Previous Subtitle Track", &["shift-j"]),
	action("subtitleLater", "Subtitles 0.1 s Later", &["shift-z"]),
	action("subtitleEarlier", "Subtitles 0.1 s Earlier", &["z"]),
	action("addSubtitle", "Add Subtitle File…", &["ctrl-shift-o"]),
	action("library", "Library", &["ctrl-b"]),
	action("playlist", "Playlist", &["ctrl-p"]),
	action("nowPlaying", "Now Playing", &["ctrl-shift-b"]),
	action("contextMenu", "Video Menu", &["menu"]),
	action("toggleFullscreen", "Full Screen", &["f11", "f"]),
	action("exitFullscreen", "Leave Full Screen", &["escape"]),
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
