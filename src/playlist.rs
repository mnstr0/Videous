// SPDX-FileCopyrightText: 2020 George Florea Bănuș <georgefb899@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later
// Adapted from Haruna (src/Playlist/playlistmodel.cpp and playlistfilterproxymodel.cpp).

//! One playlist: its files, which of them are selected, and what plays next.

use std::hash::{BuildHasher, RandomState};
use std::sync::atomic::{AtomicI64, Ordering};

use crate::media::Entry;

/// One row. The same file can be in a playlist twice, so rows have a number of
/// their own, which stays the same when they move.
pub struct Item {
	pub id: i64,
	pub entry: Entry,
	pub selected: bool,
	/// Whether `ffprobe` has been asked about this file.
	pub checked: bool,
}

impl Item {
	fn new(entry: Entry) -> Self {
		static NEXT_ID: AtomicI64 = AtomicI64::new(1);
		Self {
			id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
			checked: entry.duration > 0.0,
			selected: false,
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

#[derive(Default)]
pub struct Playlist {
	pub name: String,
	pub items: Vec<Item>,
	/// Changed since it was last written to disk.
	pub unsaved: bool,
	/// The row that plays, or played last.
	playing: Option<i64>,
	/// Where to go on when the playing row was removed.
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
		Self {
			name,
			items: entries.into_iter().map(Item::new).collect(),
			unsaved: true,
			..Self::default()
		}
	}

	pub fn copy(&self, name: String) -> Self {
		let entries = self.items.iter().map(|item| item.entry.clone()).collect();
		let mut copy = Self::new(name, entries);
		copy.set_playing(self.playing_row());
		copy
	}

	fn row_of(&self, id: Option<i64>) -> Option<usize> {
		let id = id?;
		self.items.iter().position(|item| item.id == id)
	}

	pub fn playing_row(&self) -> Option<usize> {
		self.row_of(self.playing)
	}

	pub fn cursor_row(&self) -> Option<usize> {
		self.row_of(self.cursor)
	}

	pub fn set_playing(&mut self, row: Option<usize>) {
		self.playing = row.and_then(|row| self.items.get(row)).map(|item| item.id);
	}

	/// Puts files before `row`, or at the end.
	pub fn insert(&mut self, row: usize, entries: Vec<Entry>) {
		let row = row.min(self.items.len());
		self.items
			.splice(row..row, entries.into_iter().map(Item::new));
		self.unsaved = true;
	}

	// Playing

	/// The row to play after (or before) the current one. `None` at the end,
	/// unless `wrap` says to start over.
	pub fn step(&mut self, forward: bool, shuffle: bool, wrap: bool) -> Option<usize> {
		let row = if shuffle {
			self.update_shuffled();
			let here = self
				.shuffled
				.iter()
				.position(|id| Some(*id) == self.playing);
			let place = neighbor(here, 0, forward, wrap, self.shuffled.len())?;
			self.row_of(Some(self.shuffled[place]))
		} else {
			let here = self.playing_row();
			neighbor(here, self.next_row, forward, wrap, self.items.len())
		}?;
		self.set_playing(Some(row));
		Some(row)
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
		let Some(id) = self.items.get(row).map(|item| item.id) else {
			return;
		};
		match how {
			Select::Only => self.select_rows(row, row),
			Select::Toggle => self.items[row].selected = !self.items[row].selected,
			Select::Range => {
				let start = self.row_of(self.anchor).unwrap_or(row);
				self.select_rows(start.min(row), start.max(row));
			}
		}
		self.cursor = Some(id);
		if how != Select::Range || self.row_of(self.anchor).is_none() {
			self.anchor = Some(id);
		}
	}

	fn select_rows(&mut self, first: usize, last: usize) {
		for (row, item) in self.items.iter_mut().enumerate() {
			item.selected = (first..=last).contains(&row);
		}
	}

	/// Moves the keyboard's row up or down by `distance`.
	pub fn move_cursor(&mut self, distance: isize, how: Select) {
		let Some(last) = self.items.len().checked_sub(1) else {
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
		for item in &mut self.items {
			item.selected = selected;
		}
	}

	pub fn invert_selection(&mut self) {
		for item in &mut self.items {
			item.selected = !item.selected;
		}
	}

	// Changing

	/// Takes the selected files off the list. The files on disk stay.
	pub fn remove_selected(&mut self) {
		let Some(first) = self.items.iter().position(|item| item.selected) else {
			return;
		};
		if let Some(playing) = self.playing_row().filter(|row| self.items[*row].selected) {
			self.next_row = self.items[..playing]
				.iter()
				.filter(|item| !item.selected)
				.count();
			self.playing = None;
		}
		self.items.retain(|item| !item.selected);
		self.unsaved = true;
		// Select what moved up into the gap, so Delete can be pressed again.
		if let Some(last) = self.items.len().checked_sub(1) {
			self.select(first.min(last), Select::Only);
		}
	}

	/// Moves the selected rows so that they stand before `row`.
	pub fn move_selected_to(&mut self, row: usize) {
		let row = row.min(self.items.len());
		let unselected_before = |item: &&Item| !item.selected;
		let target = self.items[..row].iter().filter(unselected_before).count();
		let (selected, mut rest): (Vec<_>, Vec<_>) =
			self.items.drain(..).partition(|item| item.selected);
		self.unsaved |= !selected.is_empty();
		rest.splice(target..target, selected);
		self.items = rest;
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
