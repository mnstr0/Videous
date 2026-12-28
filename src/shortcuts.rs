// SPDX-License-Identifier: GPL-3.0-or-later

//! Which keys and mouse buttons run which actions, kept in
//! `~/.config/videous/shortcuts.json`.
//!
//! The file only holds what the user changed, so new defaults still reach
//! people who changed something else.

use std::collections::{BTreeMap, HashSet};

use qtbridge::qobject;
use serde::{Deserialize, Serialize};

use crate::actions::{self, ACTIONS};
use crate::store;

const FILE: &str = "shortcuts.json";

/// Something the mouse can do over the video.
struct Input {
	name: &'static str,
	text: &'static str,
	/// The usual action. Empty means nothing happens.
	action: &'static str,
}

const fn input(name: &'static str, text: &'static str, action: &'static str) -> Input {
	Input { name, text, action }
}

/// `Main.qml` builds the same names from the mouse events.
const INPUTS: &[Input] = &[
	input("Left", "Left click", "playPause"),
	input("DoubleLeft", "Left double-click", "toggleFullscreen"),
	input("Middle", "Middle click", "mute"),
	input("DoubleMiddle", "Middle double-click", "settings"),
	input("Right", "Right click", "contextMenu"),
	input("Back", "Back button", "seekBackwardSmall"),
	input("Forward", "Forward button", "seekForwardSmall"),
	input("WheelUp", "Scroll up", "volumeUp"),
	input("WheelDown", "Scroll down", "volumeDown"),
	input("AltWheelUp", "Alt + scroll up", "seekForwardSmall"),
	input("AltWheelDown", "Alt + scroll down", "seekBackwardSmall"),
	input("ShiftWheelUp", "Shift + scroll up", ""),
	input("ShiftWheelDown", "Shift + scroll down", ""),
	input("CtrlWheelUp", "Ctrl + scroll up", ""),
	input("CtrlWheelDown", "Ctrl + scroll down", ""),
];

fn find_input(name: &str) -> Option<&'static Input> {
	INPUTS.iter().find(|input| input.name == name)
}

/// The user's changes.
#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Changes {
	/// All keys of each changed action.
	keys: BTreeMap<String, Vec<String>>,
	/// The action of each changed mouse input. Empty means nothing happens.
	mouse: BTreeMap<String, String>,
}

impl Changes {
	/// Drops what a file edited by hand, or by another version, may have wrong.
	fn cleaned(mut self) -> Self {
		let mut seen = HashSet::new();
		self.keys.retain(|name, keys| {
			keys.retain(|key| !key.is_empty() && seen.insert(key.clone()));
			actions::find(name).is_some()
		});
		self.mouse.retain(|name, action| {
			find_input(name).is_some() && (action.is_empty() || actions::find(action).is_some())
		});
		self
	}

	/// The keys that run an action. A default key that the user gave to
	/// another action is left out, so no key ever has two actions.
	fn keys_of(&self, name: &str) -> Vec<String> {
		if let Some(keys) = self.keys.get(name) {
			return keys.clone();
		}
		default_keys(name)
			.into_iter()
			.filter(|key| !self.keys.values().any(|keys| keys.contains(key)))
			.collect()
	}

	/// The action that a key runs.
	fn owner(&self, key: &str) -> Option<&'static str> {
		ACTIONS
			.iter()
			.map(|action| action.name)
			.find(|name| self.keys_of(name).iter().any(|owned| owned == key))
	}

	/// Puts `new` in the place of `old`, taking it from the action that had it.
	/// An empty `old` adds a key and an empty `new` removes one.
	fn replace_key(&mut self, name: &str, old: &str, new: &str) {
		if old == new {
			return;
		}
		if let Some(owner) = self.owner(new) {
			let mut keys = self.keys_of(owner);
			keys.retain(|key| key != new);
			self.set_keys(owner, keys);
		}
		let mut keys = self.keys_of(name);
		match keys.iter().position(|key| key == old) {
			Some(index) if new.is_empty() => {
				keys.remove(index);
			}
			Some(index) => new.clone_into(&mut keys[index]),
			None if new.is_empty() => {}
			None => keys.push(new.to_owned()),
		}
		self.set_keys(name, keys);
	}

	fn set_keys(&mut self, name: &str, keys: Vec<String>) {
		if keys == default_keys(name) {
			self.keys.remove(name);
		} else {
			self.keys.insert(name.to_owned(), keys);
		}
	}

	fn mouse_action(&self, input: &str) -> String {
		self.mouse.get(input).cloned().unwrap_or_else(|| {
			find_input(input).map_or_else(String::new, |input| input.action.to_owned())
		})
	}

	fn set_mouse_action(&mut self, input: &str, action: String) {
		if find_input(input).is_some_and(|usual| usual.action == action) {
			self.mouse.remove(input);
		} else {
			self.mouse.insert(input.to_owned(), action);
		}
	}
}

fn default_keys(name: &str) -> Vec<String> {
	actions::find(name).map_or_else(Vec::new, |action| {
		action.keys.iter().map(|key| (*key).to_owned()).collect()
	})
}

pub struct Shortcuts {
	changes: Changes,
}

/// QML creates its `Shortcuts` object with this, so it reads the file.
impl Default for Shortcuts {
	fn default() -> Self {
		Self {
			changes: store::load::<Changes>(FILE).unwrap_or_default().cleaned(),
		}
	}
}

impl Shortcuts {
	fn save(&mut self) {
		if let Err(problem) = store::save(FILE, &self.changes) {
			self.problem(format!("The shortcuts could not be saved: {problem}"));
		}
		self.changed();
	}
}

#[qobject(Singleton, ConvertToCamelCase)]
impl Shortcuts {
	#[qsignal]
	fn changed(&mut self);

	#[qsignal]
	fn problem(&mut self, text: String);

	#[qslot]
	fn keys(&self, action: String) -> Vec<String> {
		self.changes.keys_of(&action)
	}

	/// The action that a key runs, or nothing.
	#[qslot]
	fn owner(&self, key: String) -> String {
		self.changes.owner(&key).unwrap_or_default().to_owned()
	}

	/// See `Changes::replace_key`.
	#[qslot]
	fn replace_key(&mut self, action: String, old: String, new: String) {
		self.changes.replace_key(&action, &old, &new);
		self.save();
	}

	#[qslot]
	fn has_changed_keys(&self, action: String) -> bool {
		self.changes.keys.contains_key(&action)
	}

	#[qslot]
	fn reset_keys(&mut self, action: String) {
		self.changes.keys.remove(&action);
		self.save();
	}

	#[qslot]
	fn reset_all_keys(&mut self) {
		self.changes.keys.clear();
		self.save();
	}

	#[qslot]
	fn mouse_inputs(&self) -> Vec<String> {
		INPUTS.iter().map(|input| input.name.to_owned()).collect()
	}

	#[qslot]
	fn mouse_text(&self, input: String) -> String {
		find_input(&input).map_or_else(String::new, |input| input.text.to_owned())
	}

	#[qslot]
	fn mouse_action(&self, input: String) -> String {
		self.changes.mouse_action(&input)
	}

	#[qslot]
	fn set_mouse_action(&mut self, input: String, action: String) {
		self.changes.set_mouse_action(&input, action);
		self.save();
	}

	#[qslot]
	fn reset_mouse(&mut self) {
		self.changes.mouse.clear();
		self.save();
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn mouse_defaults_are_actions() {
		for input in INPUTS {
			let known = input.action.is_empty() || actions::find(input.action).is_some();
			assert!(known, "{} runs an unknown action", input.name);
		}
	}

	#[test]
	fn a_key_can_be_added_changed_and_removed() {
		let mut changes = Changes::default();
		changes.replace_key("mute", "", "M");
		assert_eq!(changes.keys_of("mute"), ["V", "M"]);
		changes.replace_key("mute", "V", "Ctrl+M");
		assert_eq!(changes.keys_of("mute"), ["Ctrl+M", "M"]);
		changes.replace_key("mute", "Ctrl+M", "");
		changes.replace_key("mute", "M", "");
		assert!(changes.keys_of("mute").is_empty());
	}

	#[test]
	fn a_key_is_taken_from_its_old_action() {
		let mut changes = Changes::default();
		changes.replace_key("stop", "", "V");
		assert_eq!(changes.owner("V"), Some("stop"));
		assert!(changes.keys_of("mute").is_empty());
		// Taking it back leaves nothing changed.
		changes.replace_key("mute", "", "V");
		assert_eq!(changes, Changes::default());
	}

	#[test]
	fn resetting_does_not_give_a_key_two_actions() {
		let mut changes = Changes::default();
		changes.replace_key("mute", "V", "M");
		changes.replace_key("stop", "", "V");
		changes.keys.remove("mute");
		assert!(changes.keys_of("mute").is_empty());
		changes.keys.remove("stop");
		assert_eq!(changes.keys_of("mute"), ["V"]);
	}

	#[test]
	fn choosing_the_same_key_again_changes_nothing() {
		let mut changes = Changes::default();
		changes.replace_key("mute", "V", "V");
		changes.replace_key("mute", "", "V");
		assert_eq!(changes, Changes::default());
	}

	#[test]
	fn mouse_inputs_can_be_changed_and_turned_off() {
		let mut changes = Changes::default();
		changes.set_mouse_action("Left", String::new());
		assert_eq!(changes.mouse_action("Left"), "");
		changes.set_mouse_action("Left", "playPause".to_owned());
		assert_eq!(changes, Changes::default());
	}

	#[test]
	fn mistakes_in_the_file_are_dropped() {
		let text = r#"{"keys": {"nonsense": ["X"], "mute": ["M", ""], "stop": ["M", "B"]},
			"mouse": {"Left": "nonsense", "Nose": "mute", "Right": ""}}"#;
		let changes: Changes = serde_json::from_str(text).expect("the text is valid");
		let changes = changes.cleaned();
		assert_eq!(changes.keys_of("mute"), ["M"]);
		assert_eq!(changes.keys_of("stop"), ["B"]);
		assert_eq!(changes.mouse_action("Left"), "playPause");
		assert_eq!(changes.mouse_action("Right"), "");
		assert_eq!(changes.mouse.len(), 1);
	}
}
