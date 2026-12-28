// SPDX-License-Identifier: GPL-3.0-or-later

//! The files played lately and how far each one was watched, kept in
//! `~/.config/videous/history.json`.

use qtbridge::qobject;
use serde::{Deserialize, Serialize};

use crate::store;

const FILE: &str = "history.json";
/// How many files to remember.
const MAX_FILES: usize = 300;
/// Closer than this to the start or the end, in seconds, a file starts from
/// the beginning next time.
const EDGE: f64 = 15.0;

#[derive(Serialize, Deserialize)]
struct Entry {
	path: String,
	/// Seconds from the start.
	#[serde(default)]
	position: f64,
}

pub struct History {
	/// The newest file first.
	entries: Vec<Entry>,
}

impl Default for History {
	fn default() -> Self {
		Self {
			entries: store::load(FILE).unwrap_or_default(),
		}
	}
}

impl History {
	/// Moves a file to the top, adding it if it is new.
	fn move_to_top(&mut self, path: String) {
		let known = self.entries.iter().position(|entry| entry.path == path);
		let entry = match known {
			Some(index) => self.entries.remove(index),
			None => Entry {
				path,
				position: 0.0,
			},
		};
		self.entries.insert(0, entry);
		self.entries.truncate(MAX_FILES);
	}

	fn store_position(&mut self, path: &str, position: f64, duration: f64) {
		if let Some(entry) = self.entries.iter_mut().find(|entry| entry.path == path) {
			entry.position = position_to_keep(position, duration);
		}
	}

	/// Keeps the position of a file whose name was changed.
	fn rename(&mut self, old: &str, new: &str) {
		// The new name may be left from a file that used to have it.
		self.entries.retain(|entry| entry.path != new);
		if let Some(entry) = self.entries.iter_mut().find(|entry| entry.path == old) {
			new.clone_into(&mut entry.path);
		}
	}

	fn save(&self) {
		if let Err(error) = store::save(FILE, &self.entries) {
			eprintln!("Cannot save the history: {error}");
		}
	}
}

/// 0 means "start from the beginning".
fn position_to_keep(position: f64, duration: f64) -> f64 {
	if position >= EDGE && position <= duration - EDGE {
		position
	} else {
		0.0
	}
}

#[qobject(Singleton)]
impl History {
	#[qsignal]
	fn changed(&mut self);

	/// A file starts playing.
	#[qslot]
	fn opened(&mut self, path: String) {
		self.move_to_top(path);
		self.save();
		self.changed();
	}

	/// Remembers how far a file was watched.
	#[qslot(qml_name = "setPosition")]
	fn set_position(&mut self, path: String, position: f64, duration: f64) {
		self.store_position(&path, position, duration);
		self.save();
	}

	#[qslot(qml_name = "fileRenamed")]
	fn file_renamed(&mut self, old: String, new: String) {
		self.rename(&old, &new);
		self.save();
		self.changed();
	}

	/// Where to continue a file, in seconds.
	#[qslot]
	fn position(&self, path: String) -> f64 {
		self.entries
			.iter()
			.find(|entry| entry.path == path)
			.map_or(0.0, |entry| entry.position)
	}

	/// The newest files, at most `count`.
	#[qslot]
	fn recent(&self, count: i32) -> Vec<String> {
		self.entries
			.iter()
			.take(usize::try_from(count).unwrap_or(0))
			.map(|entry| entry.path.clone())
			.collect()
	}

	/// Forgets everything.
	#[qslot]
	fn clear(&mut self) {
		self.entries.clear();
		self.save();
		self.changed();
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn paths(history: &History) -> Vec<&str> {
		history.entries.iter().map(|e| e.path.as_str()).collect()
	}

	#[test]
	fn newest_file_comes_first_and_only_once() {
		let mut history = History { entries: vec![] };
		for path in ["a", "b", "a"] {
			history.move_to_top(path.to_owned());
		}
		assert_eq!(paths(&history), ["a", "b"]);
	}

	#[test]
	fn reopening_keeps_the_position() {
		let mut history = History { entries: vec![] };
		history.move_to_top("a".to_owned());
		history.store_position("a", 100.0, 1000.0);
		history.move_to_top("b".to_owned());
		history.move_to_top("a".to_owned());
		assert_eq!(history.entries[0].position, 100.0);
	}

	#[test]
	fn renamed_files_keep_their_position() {
		let mut history = History { entries: vec![] };
		history.move_to_top("a".to_owned());
		history.store_position("a", 100.0, 1000.0);
		history.move_to_top("b".to_owned());
		history.rename("a", "b");
		assert_eq!(paths(&history), ["b"]);
		assert_eq!(history.entries[0].position, 100.0);
	}

	#[test]
	fn old_files_are_forgotten() {
		let mut history = History { entries: vec![] };
		for number in 0..MAX_FILES + 5 {
			history.move_to_top(number.to_string());
		}
		assert_eq!(history.entries.len(), MAX_FILES);
	}

	#[test]
	fn start_and_end_are_not_kept() {
		assert_eq!(position_to_keep(5.0, 1000.0), 0.0);
		assert_eq!(position_to_keep(995.0, 1000.0), 0.0);
		assert_eq!(position_to_keep(500.0, 1000.0), 500.0);
		assert_eq!(position_to_keep(500.0, 0.0), 0.0, "unknown length");
	}
}
