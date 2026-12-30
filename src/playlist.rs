// SPDX-FileCopyrightText: 2020 George Florea Bănuș <georgefb899@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later
// Adapted from Haruna (src/Playlist/playlistmodel.cpp and playlistfilterproxymodel.cpp).

//! One playlist: its files, which of them are selected, and what plays next.

use std::hash::{BuildHasher, RandomState};
use std::sync::atomic::{AtomicI64, Ordering};

use crate::media::{Entry, shown_title};
use crate::sorting::{self, Rule};

/// One row. The same file can be in a playlist twice, so rows have a number of
/// their own, which stays the same when they move.
pub struct Item {
	pub id: i64,
	pub entry: Entry,
	pub selected: bool,
	/// Whether `ffprobe` has been asked about this file.
	pub checked: bool,
	/// The heading this row stands under, when the playlist is grouped.
	pub heading: String,
	/// The place in the user's own order, which sorting leaves alone.
	place: usize,
}

impl Item {
	fn new(entry: Entry) -> Self {
		static NEXT_ID: AtomicI64 = AtomicI64::new(1);
		Self {
			id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
			checked: entry.duration > 0.0,
			selected: false,
			heading: String::new(),
			place: usize::MAX,
			entry,
		}
	}
}

/// What a click or key does to the selection.
#[derive(Clone, Copy, PartialEq)]
pub enum Select {
	/// Select this row and nothing else.
	Only,
	/// Add this row, or take it out again (Ctrl).
	Toggle,
	/// Select everything from the last clicked row to this one (Shift).
	Range,
}

/// Rows, as in the functions below, count only the files that match the search.
#[derive(Default)]
pub struct Playlist {
	pub name: String,
	/// In the order they are shown and played.
	pub items: Vec<Item>,
	/// Changed since it was last written to disk.
	pub unsaved: bool,
	/// The first rule counts most. Without any, the files are in the user's order.
	rules: Vec<Rule>,
	/// Files with the same values stand together under a heading.
	groups: Vec<Rule>,
	/// Only files with these words are shown.
	search: String,
	/// The item that plays, or played last.
	playing: Option<i64>,
	/// Where in `items` to go on when the playing one was removed.
	next_row: usize,
	/// The rows in the order shuffle plays them.
	shuffled: Vec<i64>,
	/// The row the keyboard is on.
	cursor: Option<i64>,
	/// Where a Shift selection starts.
	anchor: Option<i64>,
}

impl Playlist {
	pub fn new(name: String, entries: Vec<Entry>) -> Self {
		let mut list = Self {
			name,
			items: entries.into_iter().map(Item::new).collect(),
			unsaved: true,
			..Self::default()
		};
		list.keep_places();
		list
	}

	pub fn copy(&self, name: String) -> Self {
		let own_order = self.own_order();
		let entries = own_order.iter().map(|item| item.entry.clone()).collect();
		let mut copy = Self::new(name, entries);
		copy.set_playing(self.playing_place());
		copy.set_order(self.rules.clone(), self.groups.clone());
		copy
	}

	fn index_of(&self, id: Option<i64>) -> Option<usize> {
		let id = id?;
		self.items.iter().position(|item| item.id == id)
	}

	pub fn playing_item(&self) -> Option<&Item> {
		self.index_of(self.playing).map(|index| &self.items[index])
	}

	/// Marks an item as playing, by its index in `items`.
	pub fn set_playing(&mut self, index: Option<usize>) {
		self.playing = index
			.and_then(|index| self.items.get(index))
			.map(|item| item.id);
	}

	/// Puts files before `row`, or at the end. A sorted playlist sorts them in.
	pub fn insert(&mut self, row: usize, entries: Vec<Entry>) {
		let index = if self.can_move() {
			row.min(self.items.len())
		} else {
			self.items.len()
		};
		self.items
			.splice(index..index, entries.into_iter().map(Item::new));
		if self.is_sorted() {
			// The new ones have the highest place, so they come last there too.
			self.ask_for_info();
			self.sort();
			self.renumber();
		} else {
			self.keep_places();
		}
		self.unsaved = true;
	}

	/// Adds files at the end and marks one of them as playing.
	pub fn insert_and_play(&mut self, entries: Vec<Entry>, playing: usize) {
		let last_id = self.items.iter().map(|item| item.id).max().unwrap_or(0);
		self.insert(self.items.len(), entries);
		let mut new: Vec<i64> = self
			.items
			.iter()
			.map(|item| item.id)
			.filter(|id| *id > last_id)
			.collect();
		new.sort_unstable();
		self.playing = new.get(playing).copied();
	}

	/// The files at `paths` are gone, so take them off the list.
	pub fn forget(&mut self, paths: &[String]) {
		let gone = |item: &Item| paths.contains(&item.entry.path);
		self.remove(gone);
	}

	/// A file has a new name.
	pub fn rename_file(&mut self, old: &str, new: &str) {
		for item in &mut self.items {
			if item.entry.path == old {
				new.clone_into(&mut item.entry.path);
				self.unsaved = true;
			}
		}
	}

	// Searching

	pub fn search(&self) -> &str {
		&self.search
	}

	/// Shows only files whose title or name has all of these words.
	pub fn set_search(&mut self, text: String) {
		self.search = text;
		// Nothing out of sight should be selected, or Delete would remove it.
		let shown = self.shown();
		for (index, item) in self.items.iter_mut().enumerate() {
			item.selected &= shown.binary_search(&index).is_ok();
		}
	}

	/// The indexes in `items` of the rows on screen.
	pub fn shown(&self) -> Vec<usize> {
		let search = self.search.to_lowercase();
		let words: Vec<&str> = search.split_whitespace().collect();
		let matches = |item: &Item| {
			let name = item.entry.path.rsplit('/').next().unwrap_or_default();
			let text = format!("{}\n{name}", shown_title(&item.entry)).to_lowercase();
			words.iter().all(|word| text.contains(word))
		};
		(0..self.items.len())
			.filter(|index| words.is_empty() || matches(&self.items[*index]))
			.collect()
	}

	/// The index in `items` of a row on screen.
	pub fn index_at(&self, row: usize) -> Option<usize> {
		self.shown().get(row).copied()
	}

	fn row_of(&self, id: Option<i64>) -> Option<usize> {
		self.shown().binary_search(&self.index_of(id)?).ok()
	}

	/// The row that the keyboard is on.
	pub fn cursor_item(&self) -> Option<&Item> {
		self.index_of(self.cursor).map(|index| &self.items[index])
	}

	pub fn playing_row(&self) -> Option<usize> {
		self.row_of(self.playing)
	}

	pub fn cursor_row(&self) -> Option<usize> {
		self.row_of(self.cursor)
	}

	// Sorting

	pub fn rules(&self) -> &[Rule] {
		&self.rules
	}

	pub fn groups(&self) -> &[Rule] {
		&self.groups
	}

	fn is_sorted(&self) -> bool {
		!self.rules.is_empty() || !self.groups.is_empty()
	}

	/// Whether rows can be moved by hand.
	pub fn can_move(&self) -> bool {
		!self.is_sorted() && self.search.trim().is_empty()
	}

	pub fn set_order(&mut self, rules: Vec<Rule>, groups: Vec<Rule>) {
		self.rules = rules;
		self.groups = groups;
		self.ask_for_info();
		self.sort();
	}

	/// Makes the present order the user's own, ready for moving rows by hand.
	pub fn keep_order(&mut self) {
		self.keep_places();
		self.unsaved = true;
		self.set_order(Vec::new(), Vec::new());
	}

	/// Has files read whose facts are needed for sorting.
	fn ask_for_info(&mut self) {
		if self.groups.iter().chain(&self.rules).any(Rule::needs_info) {
			for item in self.items.iter_mut().filter(|i| i.entry.info.is_none()) {
				item.checked = false;
			}
		}
	}

	/// Puts the items in order: by group, then by the rules, then in the
	/// user's own order.
	pub fn sort(&mut self) {
		self.items.sort_by_key(|item| item.place);
		let rules = [self.groups.as_slice(), &self.rules].concat();
		let entries: Vec<&Entry> = self.items.iter().map(|item| &item.entry).collect();
		let mut places = vec![0; entries.len()];
		for (place, index) in sorting::sorted(&entries, &rules).into_iter().enumerate() {
			places[index] = place;
		}
		let mut items: Vec<_> = places.into_iter().zip(self.items.drain(..)).collect();
		items.sort_by_key(|(place, _)| *place);
		self.items = items.into_iter().map(|(_, item)| item).collect();
		for item in &mut self.items {
			item.heading = sorting::heading(&item.entry, &self.groups);
		}
	}

	/// The present order becomes the user's own order.
	fn keep_places(&mut self) {
		for (place, item) in self.items.iter_mut().enumerate() {
			item.place = place;
		}
	}

	/// Gives new items a place of their own after the others.
	fn renumber(&mut self) {
		let mut order: Vec<usize> = (0..self.items.len()).collect();
		// New items all have the same place, so the order they were added in counts.
		order.sort_by_key(|index| (self.items[*index].place, self.items[*index].id));
		for (place, index) in order.into_iter().enumerate() {
			self.items[index].place = place;
		}
	}

	/// The items in the user's own order, which is how they are saved.
	pub fn own_order(&self) -> Vec<&Item> {
		let mut items: Vec<&Item> = self.items.iter().collect();
		items.sort_by_key(|item| item.place);
		items
	}

	/// Where the playing item is in the user's own order.
	pub fn playing_place(&self) -> Option<usize> {
		let id = self.playing?;
		self.own_order().iter().position(|item| item.id == id)
	}

	// Playing

	/// Marks the item after (or before) the current one as playing, and gives
	/// its index. `None` at the end, unless `wrap` says to start over.
	/// Searching makes no difference to what plays next.
	pub fn step(&mut self, forward: bool, shuffle: bool, wrap: bool) -> Option<usize> {
		let index = if shuffle {
			self.update_shuffled();
			let here = self
				.shuffled
				.iter()
				.position(|id| Some(*id) == self.playing);
			let place = neighbor(here, 0, forward, wrap, self.shuffled.len())?;
			self.index_of(Some(self.shuffled[place]))
		} else {
			let here = self.index_of(self.playing);
			neighbor(here, self.next_row, forward, wrap, self.items.len())
		}?;
		self.set_playing(Some(index));
		Some(index)
	}

	/// Makes a new shuffle order next time.
	pub fn reshuffle(&mut self) {
		self.shuffled.clear();
	}

	/// Removed rows leave the shuffle order. New ones cause a fresh order, which
	/// starts at the playing file.
	fn update_shuffled(&mut self) {
		let items = &self.items;
		self.shuffled
			.retain(|id| items.iter().any(|item| item.id == *id));
		if self.shuffled.len() == items.len() {
			return;
		}
		self.shuffled = items.iter().map(|item| item.id).collect();
		// A RandomState scrambles numbers differently each time it is made.
		let random = RandomState::new();
		let playing = self.playing;
		self.shuffled
			.sort_by_cached_key(|id| (Some(*id) != playing, random.hash_one(id)));
	}

	// Selecting

	pub fn select(&mut self, row: usize, how: Select) {
		let shown = self.shown();
		let Some(&index) = shown.get(row) else {
			return;
		};
		let id = self.items[index].id;
		let anchor = self.row_of(self.anchor);
		match how {
			Select::Only => self.select_only(&[index]),
			Select::Toggle => self.items[index].selected = !self.items[index].selected,
			Select::Range => {
				let start = anchor.unwrap_or(row);
				self.select_only(&shown[start.min(row)..=start.max(row)]);
			}
		}
		self.cursor = Some(id);
		if how != Select::Range || anchor.is_none() {
			self.anchor = Some(id);
		}
	}

	/// `indexes` are in ascending order.
	fn select_only(&mut self, indexes: &[usize]) {
		for (index, item) in self.items.iter_mut().enumerate() {
			item.selected = indexes.binary_search(&index).is_ok();
		}
	}

	/// Moves the keyboard's row up or down by `distance`.
	pub fn move_cursor(&mut self, distance: isize, how: Select) {
		let Some(last) = self.shown().len().checked_sub(1) else {
			return;
		};
		let row = match self.cursor_row() {
			// The first step only shows where the keyboard is: at the playing file.
			None if distance.abs() == 1 => self.playing_row().unwrap_or(0),
			None => self
				.playing_row()
				.unwrap_or(0)
				.saturating_add_signed(distance),
			Some(row) => row.saturating_add_signed(distance),
		};
		let row = row.min(last);
		self.select(row, how);
	}

	pub fn select_all(&mut self, selected: bool) {
		for index in self.shown() {
			self.items[index].selected = selected;
		}
	}

	pub fn invert_selection(&mut self) {
		for index in self.shown() {
			self.items[index].selected = !self.items[index].selected;
		}
	}

	pub fn selected_paths(&self) -> Vec<String> {
		let selected = self.items.iter().filter(|item| item.selected);
		selected.map(|item| item.entry.path.clone()).collect()
	}

	/// Has the selected files read again.
	pub fn refresh_selected(&mut self) {
		for item in self.items.iter_mut().filter(|item| item.selected) {
			item.checked = false;
		}
	}

	// Changing

	/// Takes the selected files off the list. The files on disk stay.
	pub fn remove_selected(&mut self) {
		let first = self
			.shown()
			.iter()
			.position(|index| self.items[*index].selected);
		let Some(first) = first else {
			return;
		};
		self.remove(|item| item.selected);
		// Select what moved up into the gap, so Delete can be pressed again.
		if let Some(last) = self.shown().len().checked_sub(1) {
			self.select(first.min(last), Select::Only);
		}
	}

	pub fn clear(&mut self) {
		self.remove(|_| true);
	}

	fn remove(&mut self, gone: impl Fn(&Item) -> bool) {
		if let Some(playing) = self.index_of(self.playing)
			&& gone(&self.items[playing])
		{
			let before = self.items[..playing].iter();
			self.next_row = before.filter(|item| !gone(item)).count();
			self.playing = None;
		}
		let count = self.items.len();
		self.items.retain(|item| !gone(item));
		self.unsaved |= self.items.len() != count;
	}

	/// Moves the selected rows so that they stand before `row`. Does nothing
	/// while the playlist is sorted or searched.
	pub fn move_selected_to(&mut self, row: usize) {
		if !self.can_move() {
			return;
		}
		let row = row.min(self.items.len());
		let unselected_before = |item: &&Item| !item.selected;
		let target = self.items[..row].iter().filter(unselected_before).count();
		let (selected, mut rest): (Vec<_>, Vec<_>) =
			self.items.drain(..).partition(|item| item.selected);
		self.unsaved |= !selected.is_empty();
		rest.splice(target..target, selected);
		self.items = rest;
		self.keep_places();
	}

	/// Moves the selected rows one place up or down.
	pub fn move_selected(&mut self, down: bool) {
		let mut rows = (0..self.items.len()).filter(|row| self.items[*row].selected);
		let target = if down {
			rows.next_back().map(|last| last + 2)
		} else {
			rows.next().map(|first| first.saturating_sub(1))
		};
		if let Some(row) = target {
			self.move_selected_to(row);
		}
	}
}

/// The place after or before `here` in a list of `count`. When nothing plays,
/// `next` is the place that comes next.
fn neighbor(
	here: Option<usize>,
	next: usize,
	forward: bool,
	wrap: bool,
	count: usize,
) -> Option<usize> {
	let target = match (here, forward) {
		(Some(here), true) => Some(here + 1),
		(None, true) => Some(next),
		(Some(here), false) => here.checked_sub(1),
		(None, false) => next.checked_sub(1),
	};
	let other_end = if forward {
		Some(0)
	} else {
		count.checked_sub(1)
	};
	target
		.filter(|place| *place < count)
		.or(other_end.filter(|_| wrap && count > 0))
}

#[cfg(test)]
mod tests {
	use super::*;

	fn playlist(paths: &str) -> Playlist {
		let entries = paths.chars().map(|c| Entry::new(c.to_string())).collect();
		Playlist::new("Test".to_owned(), entries)
	}

	fn order(list: &Playlist) -> String {
		list.items
			.iter()
			.map(|item| item.entry.path.as_str())
			.collect()
	}

	fn selected(list: &Playlist) -> String {
		let chosen = list.items.iter().filter(|item| item.selected);
		chosen.map(|item| item.entry.path.as_str()).collect()
	}

	/// The files played by pressing "next" or "previous" until the list ends.
	fn play_all(list: &mut Playlist, forward: bool, shuffle: bool) -> String {
		let mut played = String::new();
		while let Some(row) = list.step(forward, shuffle, false) {
			played += &list.items[row].entry.path;
		}
		played
	}

	#[test]
	fn plays_in_order_and_stops() {
		let mut list = playlist("abc");
		assert_eq!(play_all(&mut list, true, false), "abc");
		assert_eq!(play_all(&mut list, false, false), "ba");
	}

	#[test]
	fn wraps_around_only_when_asked() {
		let mut list = playlist("abc");
		list.set_playing(Some(2));
		assert_eq!(list.step(true, false, false), None);
		assert_eq!(list.playing_row(), Some(2), "it stays at the last file");
		assert_eq!(list.step(true, false, true), Some(0));
		assert_eq!(list.step(false, false, true), Some(2));
		assert_eq!(playlist("").step(true, false, true), None);
		assert_eq!(playlist("").step(false, true, true), None);
	}

	#[test]
	fn shuffle_plays_everything_once_starting_here() {
		let mut list = playlist("abcdefgh");
		list.set_playing(Some(3));
		let played = play_all(&mut list, true, true);
		assert_eq!(played.len(), 7);
		assert!(!played.contains('d'), "d was already playing");
		let mut letters: Vec<char> = played.chars().collect();
		letters.sort_unstable();
		assert_eq!(letters.iter().collect::<String>(), "abcefgh");
		let back: String = play_all(&mut list, false, true);
		let expected: String = "d".chars().chain(played.chars()).rev().skip(1).collect();
		assert_eq!(back, expected, "previous walks the same way back");
	}

	#[test]
	fn removing_keeps_the_shuffle_order() {
		let mut list = playlist("abcdef");
		list.set_playing(Some(0));
		list.step(true, true, false);
		let before = list.shuffled.clone();
		let gone = list.items.len() - 1;
		let id = list.items[gone].id;
		list.select(gone, Select::Only);
		list.remove_selected();
		list.update_shuffled();
		let expected: Vec<i64> = before.into_iter().filter(|other| *other != id).collect();
		assert_eq!(list.shuffled, expected);
	}

	#[test]
	fn goes_on_after_the_playing_file_is_removed() {
		let mut list = playlist("abcd");
		list.set_playing(Some(1));
		list.select(1, Select::Only);
		list.remove_selected();
		assert_eq!(list.playing_row(), None);
		assert_eq!(play_all(&mut list, true, false), "cd");
	}

	#[test]
	fn selects_like_a_file_manager() {
		let mut list = playlist("abcdef");
		list.select(1, Select::Only);
		list.select(3, Select::Range);
		assert_eq!(selected(&list), "bcd");
		list.select(0, Select::Range);
		assert_eq!(selected(&list), "ab", "the start of the range stays");
		list.select(5, Select::Toggle);
		list.select(0, Select::Toggle);
		assert_eq!(selected(&list), "bf");
		list.invert_selection();
		assert_eq!(selected(&list), "acde");
		list.select(99, Select::Only);
		assert_eq!(selected(&list), "acde", "there is no such row");
	}

	#[test]
	fn keyboard_starts_at_the_playing_file() {
		let mut list = playlist("abcd");
		list.set_playing(Some(2));
		list.move_cursor(1, Select::Only);
		assert_eq!(selected(&list), "c");
		list.move_cursor(-1, Select::Range);
		assert_eq!(selected(&list), "bc");
		list.move_cursor(-100, Select::Only);
		assert_eq!(selected(&list), "a");
		let mut fresh = playlist("abcd");
		fresh.move_cursor(4, Select::Only);
		assert_eq!(selected(&fresh), "d", "End works at once");
	}

	#[test]
	fn moves_rows() {
		let mut list = playlist("abcdef");
		list.set_playing(Some(4));
		list.select(1, Select::Only);
		list.select(4, Select::Toggle);
		list.move_selected_to(3);
		assert_eq!(order(&list), "acbedf");
		assert_eq!(list.playing_row(), Some(3), "e still plays");
		list.move_selected(true);
		assert_eq!(order(&list), "acdbef");
		list.move_selected(true);
		list.move_selected(true);
		assert_eq!(order(&list), "acdfbe", "it stops at the end");
		list.move_selected(false);
		assert_eq!(order(&list), "acdbef");
	}

	fn rules(text: &str) -> Vec<Rule> {
		text.split_whitespace().filter_map(Rule::read).collect()
	}

	#[test]
	fn sorting_can_be_undone() {
		let mut list = playlist("cab");
		list.set_playing(Some(0));
		list.set_order(rules("name"), Vec::new());
		assert_eq!(order(&list), "abc");
		assert_eq!(list.playing_row(), Some(2), "c still plays");
		assert_eq!(list.playing_place(), Some(0));
		list.insert(0, vec![Entry::new("B".into()), Entry::new("A".into())]);
		assert_eq!(order(&list), "AaBbc", "new files are sorted in");
		list.set_order(Vec::new(), Vec::new());
		assert_eq!(order(&list), "cabBA", "and come last in the user's order");
	}

	#[test]
	fn a_sorted_order_can_be_kept() {
		let mut list = playlist("cab");
		list.set_order(rules("-name"), Vec::new());
		list.select(0, Select::Only);
		list.move_selected(true);
		assert_eq!(order(&list), "cba", "sorted rows stay where they are");
		list.keep_order();
		list.move_selected(true);
		assert_eq!(order(&list), "bca");
		assert_eq!(list.own_order()[0].entry.path, "b");
	}

	#[test]
	fn groups_stand_together() {
		let mut list = Playlist::default();
		let paths = ["/b/1.mkv", "/a/2.mkv", "/b/3.mkv"].map(|path| Entry::new(path.into()));
		list.insert(0, paths.into());
		list.set_order(rules("-name"), rules("folder"));
		assert_eq!(order(&list), "/a/2.mkv/b/3.mkv/b/1.mkv");
		let headings: Vec<&str> = list.items.iter().map(|i| i.heading.as_str()).collect();
		assert_eq!(headings, ["/a", "/b", "/b"]);
		list.set_order(Vec::new(), Vec::new());
		assert_eq!(list.items[0].heading, "");
	}

	#[test]
	fn a_search_hides_rows_from_everything_but_playing() {
		let names = ["/x/Red one", "/x/Blue", "/x/red Two", "/x/Red three"];
		let entries = names.map(|name| Entry::new(name.into())).into();
		let mut list = Playlist::new("Test".to_owned(), entries);
		list.set_playing(Some(0));
		list.select_all(true);
		list.set_search("RED t".to_owned());
		assert_eq!(list.shown(), [2, 3]);
		assert_eq!(list.selected_paths(), ["/x/red Two", "/x/Red three"]);
		assert_eq!((list.playing_row(), list.index_at(1)), (None, Some(3)));
		list.move_cursor(1, Select::Only);
		assert_eq!(selected(&list), "/x/red Two");
		list.remove_selected();
		assert_eq!(selected(&list), "/x/Red three");
		assert_eq!(list.step(true, false, false), Some(1), "Blue plays next");
		list.set_search(String::new());
		assert_eq!(list.shown().len(), 3);
	}

	#[test]
	fn follows_files_on_disk() {
		let mut list = playlist("abab");
		list.unsaved = false;
		list.rename_file("a", "c");
		assert_eq!(order(&list), "cbcb");
		assert!(list.unsaved);
		list.forget(&["b".to_owned()]);
		assert_eq!(order(&list), "cc");
	}

	#[test]
	fn delete_can_be_pressed_again() {
		let mut list = playlist("abc");
		list.select(1, Select::Only);
		list.remove_selected();
		assert_eq!((order(&list), selected(&list)), ("ac".into(), "c".into()));
		list.remove_selected();
		assert_eq!((order(&list), selected(&list)), ("a".into(), "a".into()));
		list.remove_selected();
		assert_eq!(order(&list), "");
	}
}
