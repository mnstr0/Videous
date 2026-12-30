// SPDX-FileCopyrightText: 2025 George Florea Bănuș <georgefb899@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later
// Adapted from Haruna (src/Playlist/playlistsmanager.cpp).

//! All playlists, and how they are kept in `~/.config/videous`: each one as
//! `playlists/<name>.m3u8`, and the order of the tabs in `playlists.json`. (The video folders
//! of the library panel are in `library_tree.rs`.)

use std::collections::{HashMap, HashSet};
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::media::Entry;
use crate::playlist::{Item, Playlist};
use crate::playlists::file_name;
use crate::sorting::Rule;
use crate::{m3u, media, store};

const INDEX: &str = "playlists.json";
const FOLDER: &str = "playlists";
const ENDING: &str = ".m3u8";
/// Always the first playlist. Opened files go here.
const DEFAULT: &str = "Default";
/// File names can't be much longer than this.
const LONGEST_NAME: usize = 200;
/// The same for a name taken from a folder. Two of them and a number fit into one name.
const LONGEST_FOLDER: usize = 90;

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

	/// Makes a playlist of a folder's files and marks the first file as playing.
	pub fn open_folder(&mut self, folder: &str, entries: Vec<Entry>) {
		self.add_folder(folder, entries);
		self.active = self.visible;
		self.active_list().set_playing(Some(0));
	}

	/// Makes a playlist of a folder's files, named after it, and shows it. A playlist that was
	/// made from this folder before is used again, with its sorting, and brought up to date.
	pub fn add_folder(&mut self, folder: &str, entries: Vec<Entry>) {
		let index = self.list_for(folder);
		let list = &mut self.lists[index];
		list.set_search(String::new());
		let old: HashSet<&str> = list.items.iter().map(|i| i.entry.path.as_str()).collect();
		let new: HashSet<&str> = entries.iter().map(|entry| entry.path.as_str()).collect();
		// With the same files it stays as it is, because the user may have moved them.
		if old != new {
			let mut known: HashMap<String, Entry> = list
				.items
				.iter()
				.map(|item| (item.entry.path.clone(), item.entry.clone()))
				.collect();
			let entries = entries
				.into_iter()
				.map(|entry| known.remove(&entry.path).unwrap_or(entry))
				.collect();
			let playing = list.playing_item().map(|item| item.entry.path.clone());
			list.clear();
			list.insert(0, entries);
			if let Some(path) = playing {
				let is_playing = |item: &Item| item.entry.path == path;
				list.set_playing(list.items.iter().position(is_playing));
			}
		}
		self.visible = index;
	}

	/// The playlist for a folder: an earlier one, or a new one. Many folders are called
	/// `Season 1`, so if that name is taken, the folder around it is named too.
	fn list_for(&mut self, folder: &str) -> usize {
		let name = match name_for(folder) {
			own if own.is_empty() => "Library".to_owned(),
			own => own,
		};
		let around = folder.strip_suffix(file_name(folder)).unwrap_or_default();
		let long = match name_for(around.trim_end_matches('/')) {
			outer if outer.is_empty() => name.clone(),
			outer => format!("{outer} - {name}"),
		};
		let numbered = (2..).map(|number| format!("{long} {number}"));
		for name in [name, long.clone()].into_iter().chain(numbered) {
			if self.is_free(&name) {
				self.lists.push(Playlist::new(name, Vec::new()));
				return self.lists.len() - 1;
			}
			// One that has files from elsewhere is the user's own, and stays untouched. So does the
			// default playlist.
			let found = self.lists.iter().skip(1).position(|list| {
				let is_inside = |path: &str| media::is_inside(path, folder, false);
				list.name == name && list.items.iter().all(|item| is_inside(&item.entry.path))
			});
			if let Some(index) = found {
				return index + 1;
			}
		}
		unreachable!("there is always another number")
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
			// Leave room for the added words.
			let start = shortened(&list.name, LONGEST_NAME - 20);
			let name = self.free_name(&format!("{start} copy"));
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

	/// A file that should be looked at, first from the playlist on screen.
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

	/// Stores what is known about a file now.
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

/// The start of a text, without cutting a letter in half.
fn shortened(text: &str, longest: usize) -> &str {
	let mut end = text.len().min(longest);
	while !text.is_char_boundary(end) {
		end -= 1;
	}
	&text[..end]
}

/// A folder's own name, made fit for a playlist. Empty for `/`.
fn name_for(folder: &str) -> String {
	let name = file_name(folder).replace(char::is_control, " ");
	let name = name.trim_start_matches(|c: char| c == '.' || c.is_whitespace());
	shortened(name, LONGEST_FOLDER).trim_end().to_owned()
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
	fn folders_become_playlists() {
		let mut library = Library::default();
		let show_a = ["/A/Season 1/1.mkv", "/A/Season 1/2.mkv"];
		let show_b = ["/B/Season 1/1.mkv"];
		library.open_folder("/A/Season 1", entries(&show_a));
		library.open_folder("/B/Season 1", entries(&show_b));
		assert_eq!(names(&library), ["Default", "Season 1", "B - Season 1"]);
		assert_eq!((library.visible, library.active), (2, 2));
		assert_eq!(library.active_list().playing_row(), Some(0));

		// Playing one again uses its playlist, now with a new episode.
		let more = [show_a.as_slice(), &["/A/Season 1/3.mkv"]].concat();
		library.lists[1].items[0].entry.duration = 5.0;
		library.open_folder("/A/Season 1", entries(&more));
		assert_eq!((library.lists.len(), library.active), (3, 1));
		assert_eq!(library.lists[1].items.len(), 3);
		assert_eq!(library.lists[1].items[0].entry.duration, 5.0);

		// With a file from elsewhere, it is the user's own.
		library.lists[1].insert(0, entries(&["/x.mkv"]));
		library.open_folder("/A/Season 1", entries(&show_a));
		assert_eq!(library.lists[1].items.len(), 4);
		assert_eq!(library.active_list().name, "A - Season 1");
	}

	#[test]
	fn adding_a_folder_leaves_what_plays_alone() {
		let mut library = Library::default();
		library.open_folder("/A", entries(&["/A/2.mkv", "/A/3.mkv"]));
		library.add_folder("/B", entries(&["/B/1.mkv"]));
		assert_eq!(names(&library), ["Default", "A", "B"]);
		assert_eq!((library.visible, library.active), (2, 1));
		assert!(library.lists[2].playing_item().is_none());

		// The one that plays gets a new file before the one that is playing.
		library.add_folder("/A", entries(&["/A/1.mkv", "/A/2.mkv", "/A/3.mkv"]));
		assert_eq!((library.visible, library.active), (1, 1));
		assert_eq!(library.lists[1].playing_row(), Some(1));
	}

	#[test]
	fn a_folder_with_the_same_files_keeps_its_order() {
		let mut library = Library::default();
		let files = ["/A/1.mkv", "/A/2.mkv"];
		library.open_folder("/A", entries(&files));
		library.lists[1].select(1, crate::playlist::Select::Only);
		library.lists[1].move_selected(false);
		library.open_folder("/A", entries(&files));
		let first = library.active_list().playing_item();
		assert_eq!(first.map(|item| item.entry.path.as_str()), Some("/A/2.mkv"));
	}

	#[test]
	fn every_folder_gets_a_valid_name() {
		let mut library = Library::default();
		let long = format!("/{0}/{0}", "é".repeat(120));
		for folder in ["/", "/Default", "/. a\nb ", "/...", &long, &long] {
			let before = library.lists.len();
			library.open_folder(folder, entries(&["/elsewhere/x.mkv"]));
			assert_eq!(library.lists.len(), before + 1, "{folder}");
		}
		assert_eq!(library.lists[1].name, "Library");
		assert_eq!(library.lists[2].name, "Default 2");
		assert_eq!(library.lists[3].name, "a b");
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
