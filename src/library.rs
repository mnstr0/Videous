// SPDX-FileCopyrightText: 2025 George Florea Bănuș <georgefb899@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later
// Adapted from Haruna (src/Playlist/playlistsmanager.cpp).

//! All playlists, and how they are kept in `~/.config/videous`: each one as
//! `playlists/<name>.m3u8`, and the order of the tabs in `playlists.json`.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::media::Entry;
use crate::playlist::Playlist;
use crate::sorting::Rule;
use crate::{m3u, store};

const INDEX: &str = "playlists.json";
const FOLDER: &str = "playlists";
const ENDING: &str = ".m3u8";
/// Always the first playlist. Opened files go here.
const DEFAULT: &str = "Default";
/// File names can't be much longer than this.
const LONGEST_NAME: usize = 200;

pub struct Library {
	/// Never empty, because the default playlist can't be removed.
	pub lists: Vec<Playlist>,
	/// The playlist on screen.
	pub visible: usize,
	/// The playlist that plays.
	pub active: usize,
	/// Names whose files are no longer needed.
	discarded: Vec<String>,
}

/// What `playlists.json` holds.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Index {
	visible: usize,
	active: usize,
	playlists: Vec<IndexEntry>,
}

#[derive(Serialize, Deserialize)]
struct IndexEntry {
	name: String,
	/// The file that played last, by its line in the playlist file.
	#[serde(default)]
	playing: Option<usize>,
	/// Such as `name` or `-size`. See `sorting.rs`.
	#[serde(default)]
	sort: Vec<String>,
	#[serde(default)]
	groups: Vec<String>,
}

impl Default for Library {
	fn default() -> Self {
		Self {
			lists: vec![Playlist::new(DEFAULT.to_owned(), Vec::new())],
			visible: 0,
			active: 0,
			discarded: Vec::new(),
		}
	}
}

impl Library {
	pub fn load() -> Self {
		let index: Index = store::load(INDEX).unwrap_or_default();
		Self::from_index(index, store::list(FOLDER), |name| {
			let text = store::load_text(&file_of(name))?;
			Some(m3u::parse(&text, Path::new("/")))
		})
	}

	/// `files` are the names in the playlists folder. Playlists missing from the
	/// index are added too, so they aren't lost if the index is damaged.
	fn from_index(
		index: Index,
		files: Vec<String>,
		read: impl Fn(&str) -> Option<Vec<Entry>>,
	) -> Self {
		let mut library = Self {
			visible: index.visible,
			active: index.active,
			..Self::default()
		};
		let forgotten = files
			.iter()
			.filter_map(|file| file.strip_suffix(ENDING))
			.map(|name| IndexEntry {
				name: name.to_owned(),
				playing: None,
				sort: Vec::new(),
				groups: Vec::new(),
			});
		for entry in index.playlists.into_iter().chain(forgotten) {
			let name = entry.name;
			let is_default = name == DEFAULT && library.lists[0].items.is_empty();
			if !is_default && !library.is_free(&name) {
				continue;
			}
			let mut list = Playlist::new(name.clone(), read(&name).unwrap_or_default());
			list.unsaved = false;
			list.set_playing(entry.playing);
			list.set_order(read_rules(&entry.sort), read_rules(&entry.groups));
			if is_default {
				library.lists[0] = list;
			} else {
				library.lists.push(list);
			}
		}
		let last = library.lists.len() - 1;
		library.visible = library.visible.min(last);
		library.active = library.active.min(last);
		library
	}

	/// Writes what changed. What fails is tried again next time.
	pub fn save(&mut self) -> Result<(), String> {
		for list in self.lists.iter_mut().filter(|list| list.unsaved) {
			let text = m3u::write(list.own_order().iter().map(|item| &item.entry));
			store::save_text(&file_of(&list.name), &text)?;
			list.unsaved = false;
		}
		store::save(INDEX, &self.index())?;
		// Only after the rest is safely on disk.
		while let Some(name) = self.discarded.last() {
			// The name may have been given to another playlist since.
			if self.lists.iter().all(|list| list.name != *name) {
				store::remove(&file_of(name))?;
			}
			self.discarded.pop();
		}
		Ok(())
	}

	fn index(&self) -> Index {
		Index {
			visible: self.visible,
			active: self.active,
			playlists: self
				.lists
				.iter()
				.map(|list| IndexEntry {
					name: list.name.clone(),
					playing: list.playing_place(),
					sort: write_rules(list.rules()),
					groups: write_rules(list.groups()),
				})
				.collect(),
		}
	}

	pub fn visible_list(&mut self) -> &mut Playlist {
		&mut self.lists[self.visible]
	}

	pub fn active_list(&mut self) -> &mut Playlist {
		&mut self.lists[self.active]
	}

	/// Puts opened files in the default playlist and marks one as playing. The
	/// playlist stays sorted the way it was.
	pub fn open(&mut self, entries: Vec<Entry>, row: usize, replace: bool) {
		let list = &mut self.lists[0];
		if replace {
			list.clear();
			list.set_search(String::new());
		}
		list.insert_and_play(entries, row);
		self.visible = 0;
		self.active = 0;
	}

	// Tabs

	/// Whether a playlist can get this name. It becomes a file name.
	pub fn is_free(&self, name: &str) -> bool {
		!name.is_empty()
			&& name.trim() == name
			&& name.len() <= LONGEST_NAME
			&& !name.starts_with('.')
			&& !name.contains(|c: char| c == '/' || c.is_control())
			&& self.lists.iter().all(|list| list.name != name)
	}

	/// `Films`, or `Films 2` if that is taken, and so on.
	pub fn free_name(&self, name: &str) -> String {
		let taken = |name: &str| self.lists.iter().any(|list| list.name == name);
		let mut free = name.to_owned();
		let mut number = 2;
		while taken(&free) {
			free = format!("{name} {number}");
			number += 1;
		}
		free
	}

	pub fn create(&mut self, name: &str) {
		if self.is_free(name) {
			self.lists.push(Playlist::new(name.to_owned(), Vec::new()));
			self.visible = self.lists.len() - 1;
		}
	}

	pub fn copy(&mut self, index: usize) {
		if let Some(list) = self.lists.get(index) {
			// Leave room for the added words, without cutting a letter in half.
			let mut end = list.name.len().min(LONGEST_NAME - 20);
			while !list.name.is_char_boundary(end) {
				end -= 1;
			}
			let name = self.free_name(&format!("{} copy", &list.name[..end]));
			let copy = list.copy(name);
			self.lists.push(copy);
			self.visible = self.lists.len() - 1;
		}
	}

	pub fn rename(&mut self, index: usize, name: &str) {
		if index > 0 && index < self.lists.len() && self.is_free(name) {
			let list = &mut self.lists[index];
			self.discarded
				.push(std::mem::replace(&mut list.name, name.to_owned()));
			list.unsaved = true;
		}
	}

	/// Returns whether the removed playlist was the one that plays. The one
	/// before it then takes its place.
	pub fn remove(&mut self, index: usize) -> bool {
		if index == 0 || index >= self.lists.len() {
			return false;
		}
		let was_active = self.active == index;
		self.discarded.push(self.lists.remove(index).name);
		for place in [&mut self.visible, &mut self.active] {
			if *place >= index {
				*place -= 1;
			}
		}
		was_active
	}

	/// Moves a tab. The default playlist stays first.
	pub fn move_list(&mut self, from: usize, to: usize) {
		let to = to.clamp(1, self.lists.len().max(2) - 1);
		if from == 0 || from >= self.lists.len() || from == to {
			return;
		}
		let list = self.lists.remove(from);
		self.lists.insert(to, list);
		for place in [&mut self.visible, &mut self.active] {
			if *place == from {
				*place = to;
			} else if (from..=to).contains(place) {
				*place -= 1;
			} else if (to..from).contains(place) {
				*place += 1;
			}
		}
	}

	// Titles and lengths

	/// A file that `ffprobe` should look at, first from the playlist on screen.
	pub fn next_unchecked(&mut self) -> Option<String> {
		let visible = self.visible;
		let (before, rest) = self.lists.split_at_mut(visible);
		let item = rest
			.iter_mut()
			.chain(before)
			.flat_map(|list| &mut list.items)
			.find(|item| !item.checked)?;
		item.checked = true;
		Some(item.entry.path.clone())
	}

	/// Sorts again, now that more is known about the files.
	pub fn sort(&mut self) {
		for list in &mut self.lists {
			list.sort();
		}
	}

	/// Stores what `ffprobe` found out.
	pub fn set_details(&mut self, details: &Entry) {
		for list in &mut self.lists {
			for item in &mut list.items {
				if item.entry.path == details.path {
					item.checked = true;
					item.entry.info.clone_from(&details.info);
					// A file that can't be read, maybe because its disk isn't
					// plugged in, keeps the title and length it had.
					if details.duration > 0.0 {
						item.entry.title.clone_from(&details.title);
						item.entry.duration = details.duration;
						list.unsaved = true;
					}
				}
			}
		}
	}
}

pub fn read_rules(rules: &[String]) -> Vec<Rule> {
	rules.iter().filter_map(|rule| Rule::read(rule)).collect()
}

pub fn write_rules(rules: &[Rule]) -> Vec<String> {
	rules.iter().map(Rule::write).collect()
}

fn file_of(name: &str) -> String {
	format!("{FOLDER}/{name}{ENDING}")
}

#[cfg(test)]
mod tests {
	use super::*;

	fn entries(paths: &[&str]) -> Vec<Entry> {
		paths
			.iter()
			.map(|path| Entry::new((*path).to_owned()))
			.collect()
	}

	fn library(names: &[&str]) -> Library {
		let mut library = Library::default();
		for name in names {
			library.create(name);
		}
		library
	}

	fn names(library: &Library) -> Vec<&str> {
		library
			.lists
			.iter()
			.map(|list| list.name.as_str())
			.collect()
	}

	#[test]
	fn default_playlist_is_protected() {
		let mut library = library(&["A"]);
		assert!(!library.remove(0));
		library.rename(0, "Mine");
		library.move_list(0, 1);
		library.move_list(1, 0);
		assert_eq!(names(&library), ["Default", "A"]);
	}

	#[test]
	fn names_must_be_free_and_safe() {
		let mut library = library(&["A"]);
		for bad in ["", " B", "A", "Default", "../x", ".x", "a\nb"] {
			assert!(!library.is_free(bad), "{bad:?} was allowed");
		}
		library.create("A");
		library.rename(1, "Default");
		assert_eq!(names(&library), ["Default", "A"]);
		assert_eq!(library.free_name("A"), "A 2");
		let long = "é".repeat(LONGEST_NAME / 2);
		library.create(&long);
		library.copy(2);
		assert_eq!(library.lists.len(), 4, "long names can be copied");
	}

	#[test]
	fn removing_picks_the_tab_before() {
		let mut library = library(&["A", "B", "C"]);
		(library.visible, library.active) = (3, 2);
		assert!(library.remove(2));
		assert_eq!((library.visible, library.active), (2, 1));
		assert!(!library.remove(2));
		assert_eq!((library.visible, library.active), (1, 1));
	}

	#[test]
	fn moving_keeps_the_same_tabs_chosen() {
		let mut library = library(&["A", "B", "C"]);
		(library.visible, library.active) = (1, 2);
		library.move_list(1, 3);
		assert_eq!(names(&library), ["Default", "B", "C", "A"]);
		assert_eq!((library.visible, library.active), (3, 1));
		library.move_list(3, 1);
		assert_eq!(names(&library), ["Default", "A", "B", "C"]);
		assert_eq!((library.visible, library.active), (1, 2));
	}

	#[test]
	fn opening_replaces_or_adds() {
		let mut library = library(&["A"]);
		library.open(entries(&["a", "b"]), 1, true);
		assert_eq!((library.visible, library.active), (0, 0));
		assert_eq!(library.active_list().playing_row(), Some(1));
		library.open(entries(&["c", "d"]), 0, false);
		assert_eq!(library.active_list().items.len(), 4);
		assert_eq!(library.active_list().playing_row(), Some(2));
	}

	#[test]
	fn comes_back_as_it_was() {
		let mut library = library(&["A", "B"]);
		library.open(entries(&["a", "b"]), 1, true);
		library.move_list(2, 1);
		library.visible = 2;
		let files = vec!["A.m3u8".to_owned(), "Default.m3u8".to_owned()];
		let loaded = Library::from_index(library.index(), files, |name| {
			(name == DEFAULT).then(|| entries(&["a", "b"]))
		});
		assert_eq!(names(&loaded), ["Default", "B", "A"]);
		assert_eq!((loaded.visible, loaded.active), (2, 0));
		assert_eq!(loaded.lists[0].playing_row(), Some(1));
	}

	#[test]
	fn sorting_comes_back() {
		let mut library = Library::default();
		library.open(entries(&["b", "c", "a"]), 1, true);
		library.lists[0].set_order(read_rules(&["-name".to_owned()]), Vec::new());
		let saved = library.lists[0].own_order();
		let saved: Vec<&str> = saved.iter().map(|item| item.entry.path.as_str()).collect();
		assert_eq!(saved, ["b", "c", "a"], "the file keeps the user's order");
		let files = vec!["Default.m3u8".to_owned()];
		let loaded = Library::from_index(library.index(), files, |_| Some(entries(&saved)));
		let list = &loaded.lists[0];
		assert_eq!(list.items[0].entry.path, "c");
		assert_eq!(
			(list.playing_row(), list.playing_place()),
			(Some(0), Some(1))
		);
	}

	#[test]
	fn a_damaged_index_loses_no_playlists() {
		let index = Index {
			visible: 9,
			active: 9,
			playlists: vec![IndexEntry {
				name: "../../secret".to_owned(),
				playing: None,
				sort: Vec::new(),
				groups: Vec::new(),
			}],
		};
		let files = ["A.m3u8", "Default.m3u8", "x.json"].map(str::to_owned);
		let library = Library::from_index(index, files.into(), |_| Some(entries(&["a"])));
		assert_eq!(names(&library), ["Default", "A"]);
		assert_eq!((library.visible, library.active), (1, 1));
		assert_eq!(library.lists[0].items.len(), 1);
	}

	#[test]
	fn each_file_is_checked_once() {
		let mut library = library(&["A"]);
		library.open(entries(&["a"]), 0, true);
		library.lists[1].insert(0, entries(&["a", "b"]));
		library.visible = 1;
		assert_eq!(library.next_unchecked().as_deref(), Some("a"));
		library.set_details(&Entry {
			path: "a".to_owned(),
			title: "Title".to_owned(),
			duration: 5.0,
			info: None,
		});
		assert_eq!(library.next_unchecked().as_deref(), Some("b"));
		assert_eq!(library.next_unchecked(), None, "both copies of a are done");
		assert_eq!(library.lists[0].items[0].entry.title, "Title");
	}
}
