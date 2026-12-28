// SPDX-License-Identifier: GPL-3.0-or-later

//! What QML sees of the playlists. `Playlists` is itself the list of rows on
//! screen, and its functions are what the buttons and keys call.

use std::path::Path;

use qtbridge::{QListModel, QListModelBase, QModelItem, QmlObject, qobject};

use crate::library::{Library, read_rules, write_rules};
use crate::media::{self, Entry, shown_title};
use crate::playlist::{Item, Playlist, Select};
use crate::sorting::FIELDS;
use crate::{format, m3u, store};

/// How many files are looked at by `ffprobe` at the same time.
const MAX_CHECKS: usize = 3;

/// When more rows than this are replaced, the whole list is redrawn instead.
const MAX_ROW_CHANGES: usize = 200;

/// A row as it is drawn.
#[derive(Clone, Default, PartialEq, QModelItem)]
pub struct Row {
	id: i64,
	title: String,
	path: String,
	length: String,
	selected: bool,
	/// Rows with the same heading stand together under it.
	heading: String,
}

impl Row {
	fn new(item: &Item) -> Self {
		let Entry { path, duration, .. } = &item.entry;
		Self {
			id: item.id,
			title: shown_title(&item.entry),
			path: path.clone(),
			length: if *duration > 0.0 {
				format::time(*duration)
			} else {
				String::new()
			},
			selected: item.selected,
			heading: item.heading.clone(),
		}
	}
}

/// The rows on screen.
fn rows(list: &Playlist) -> Vec<Row> {
	let shown = list.shown();
	shown.iter().map(|i| Row::new(&list.items[*i])).collect()
}

/// `3 files · 1:02:03`, or `2 of 3 files · 0:51:02` while searching.
fn summary(list: &Playlist) -> String {
	let shown = list.shown();
	let items = shown.iter().map(|index| &list.items[*index]);
	let seconds: f64 = items.map(|item| item.entry.duration).sum();
	let files = match list.items.len() {
		0 => return String::new(),
		count if count != shown.len() => format!("{} of {count} files", shown.len()),
		1 => "1 file".to_owned(),
		count => format!("{count} files"),
	};
	if seconds > 0.0 {
		format!("{files} · {}", format::time(seconds))
	} else {
		files
	}
}

/// The small facts QML shows about the playlists. Rows count from 0, and -1
/// means "none".
#[derive(Default, PartialEq)]
struct Facts {
	visible_index: i32,
	active_index: i32,
	/// The row marked as playing, in the playlist on screen.
	playing_row: i32,
	cursor_row: i32,
	selected_count: i32,
	summary: String,
	/// Whether rows can be moved by hand.
	can_move: bool,
	search: String,
	/// Such as `name` or `-size`. See `sorting.rs`.
	sort: Vec<String>,
	groups: Vec<String>,
	/// The title of the file that plays, or played last.
	playing_title: String,
}

#[derive(Default)]
pub struct Playlists {
	library: Library,
	rows: Vec<Row>,
	names: Vec<String>,
	facts: Facts,
	/// How many `ffprobe` programs are running.
	checks: usize,
	/// Set when `ffprobe` can't be started, so we don't keep trying.
	cannot_check: bool,
	/// Counts the calls to `open`, so that only the latest one plays.
	opened: usize,
}

impl QListModel for Playlists {
	type Item = Row;

	fn len(&self) -> usize {
		self.rows.len()
	}

	fn get(&self, index: usize) -> Option<&Row> {
		self.rows.get(index)
	}

	fn set_unnotified(&mut self, index: usize, value: Row) -> bool {
		let Some(row) = self.rows.get_mut(index) else {
			return false;
		};
		*row = value;
		true
	}

	fn insert_unnotified(&mut self, index: usize, value: Row) {
		self.rows.insert(index, value);
	}

	fn remove_unnotified(&mut self, index: usize) -> Row {
		self.rows.remove(index)
	}

	fn reset_unnotified(&mut self) {
		self.rows = rows(self.library.visible_list());
	}
}

/// A row number from QML. Negative numbers become a row that doesn't exist.
fn index(row: i32) -> usize {
	usize::try_from(row).unwrap_or(usize::MAX)
}

/// A row number for QML.
fn number(row: Option<usize>) -> i32 {
	row.and_then(|row| i32::try_from(row).ok()).unwrap_or(-1)
}

fn select_mode(toggle: bool, range: bool) -> Select {
	if range {
		Select::Range
	} else if toggle {
		Select::Toggle
	} else {
		Select::Only
	}
}

impl Playlists {
	/// Brings the window up to date after any change to the library.
	fn show(&mut self) {
		self.show_rows();
		let names: Vec<String> = self.library.lists.iter().map(|l| l.name.clone()).collect();
		let facts = self.current_facts();
		if names != self.names {
			self.names = names;
			// The tabs are rebuilt first, so the chosen one exists.
			self.facts = facts;
			self.names_changed();
			self.changed();
		} else if facts != self.facts {
			self.facts = facts;
			self.changed();
		}
		self.start_checks();
	}

	fn current_facts(&mut self) -> Facts {
		let (visible_index, active_index) = (self.library.visible, self.library.active);
		let active = self.library.active_list();
		let playing_title = active
			.playing_item()
			.map(|item| shown_title(&item.entry))
			.unwrap_or_default();
		let list = self.library.visible_list();
		Facts {
			visible_index: number(Some(visible_index)),
			active_index: number(Some(active_index)),
			playing_row: number(list.playing_row()),
			cursor_row: number(list.cursor_row()),
			selected_count: number(Some(list.items.iter().filter(|i| i.selected).count())),
			summary: summary(list),
			can_move: list.can_move(),
			search: list.search().to_owned(),
			sort: write_rules(list.rules()),
			groups: write_rules(list.groups()),
			playing_title,
		}
	}

	/// Tells the list on screen only about the rows that changed, so it keeps
	/// its scroll position.
	fn show_rows(&mut self) {
		let new = rows(self.library.visible_list());
		let same = |(old, new): &(&Row, &Row)| old.id == new.id;
		let start = self.rows.iter().zip(&new).take_while(same).count();
		let longest_end = self.rows.len().min(new.len()) - start;
		let end = self
			.rows
			.iter()
			.rev()
			.zip(new.iter().rev())
			.take(longest_end)
			.take_while(same)
			.count();
		let (removed, added) = (self.rows.len() - start - end, new.len() - start - end);
		if start + end == 0 || removed.min(added) > MAX_ROW_CHANGES {
			// Another playlist, or a new order.
			self.reset();
			return;
		}
		for row in (start..self.rows.len() - end).rev() {
			self.remove(row);
		}
		for (row, value) in new.iter().enumerate().take(new.len() - end).skip(start) {
			self.insert(row, value.clone());
		}
		for (row, value) in new.into_iter().enumerate() {
			if self.rows[row] != value {
				self.set(row, value);
			}
		}
	}

	/// Asks `ffprobe` about files whose length isn't known yet, a few at a time.
	fn start_checks(&mut self) {
		while self.checks < MAX_CHECKS && !self.cannot_check {
			let Some(path) = self.library.next_unchecked() else {
				return;
			};
			self.checks += 1;
			let window = self.get_thread_handle();
			std::thread::spawn(move || {
				let result = media::probe(path);
				window.invoke_mut(move |playlists| playlists.checked(result));
			});
		}
	}

	fn checked(&mut self, result: std::io::Result<Entry>) {
		self.checks -= 1;
		match result {
			Ok(details) => self.library.set_details(&details),
			Err(error) => {
				self.cannot_check = true;
				eprintln!("Cannot start ffprobe, so lengths stay unknown: {error}");
			}
		}
		self.start_checks();
		if self.checks == 0 {
			// Only sorted once all is known, so rows don't jump around all the time.
			self.library.sort();
		}
		self.show();
		self.edited();
	}

	/// Shows and plays the file that is marked as playing.
	fn play_marked(&mut self) {
		let list = self.library.active_list();
		let path = list.playing_item().map(|item| item.entry.path.clone());
		self.show();
		self.edited();
		if let Some(path) = path {
			self.play_requested(path);
		}
	}

	/// The folders have been searched after `open`.
	fn finish_opening(&mut self, entries: Vec<Entry>, row: usize, replace: bool) {
		if entries.is_empty() {
			self.problem("There is nothing to play in there".to_owned());
			return;
		}
		self.library.open(entries, row, replace);
		self.play_marked();
	}

	/// The folders have been searched after `add`.
	fn finish_adding(&mut self, entries: Vec<Entry>, name: &str, row: usize) {
		if entries.is_empty() {
			self.problem("There are no videos or music in there".to_owned());
			return;
		}
		// The user may have changed tabs in the meantime.
		if let Some(list) = self.library.lists.iter_mut().find(|list| list.name == name) {
			list.insert(row, entries);
			self.show();
			self.edited();
		}
	}

	/// Runs `change` on the playlist on screen.
	fn edit(&mut self, change: impl FnOnce(&mut Playlist)) {
		change(self.library.visible_list());
		self.show();
		self.edited();
	}
}

/// Dropped files arrive as `file://` addresses, others as plain paths.
fn plain_paths(paths: Vec<String>) -> Vec<String> {
	paths
		.into_iter()
		.filter_map(|path| {
			if path.starts_with('/') {
				Some(path)
			} else {
				m3u::path_from_url(&path)
			}
		})
		.collect()
}

#[qobject(Singleton, Base = QListModel, ConvertToCamelCase)]
impl Playlists {
	qproperty!("names", Member = names, Notify = names_changed);
	qproperty!("visibleIndex", Read = visible_index, Notify = changed);
	qproperty!("activeIndex", Read = active_index, Notify = changed);
	qproperty!("playingRow", Read = playing_row, Notify = changed);
	qproperty!("cursorRow", Read = cursor_row, Notify = changed);
	qproperty!("selectedCount", Read = selected_count, Notify = changed);
	qproperty!("summary", Read = summary_text, Notify = changed);
	qproperty!("canMove", Read = can_move, Notify = changed);
	qproperty!("search", Read = search, Notify = changed);
	qproperty!("sortRules", Read = sort_rules, Notify = changed);
	qproperty!("groupRules", Read = group_rules, Notify = changed);
	qproperty!("playingTitle", Read = playing_title, Notify = changed);

	fn visible_index(&self) -> i32 {
		self.facts.visible_index
	}
	fn active_index(&self) -> i32 {
		self.facts.active_index
	}
	fn playing_row(&self) -> i32 {
		self.facts.playing_row
	}
	fn cursor_row(&self) -> i32 {
		self.facts.cursor_row
	}
	fn selected_count(&self) -> i32 {
		self.facts.selected_count
	}
	fn summary_text(&self) -> String {
		self.facts.summary.clone()
	}
	fn can_move(&self) -> bool {
		self.facts.can_move
	}
	fn search(&self) -> String {
		self.facts.search.clone()
	}
	fn sort_rules(&self) -> Vec<String> {
		self.facts.sort.clone()
	}
	fn group_rules(&self) -> Vec<String> {
		self.facts.groups.clone()
	}
	fn playing_title(&self) -> String {
		self.facts.playing_title.clone()
	}

	#[qsignal]
	fn names_changed(&mut self);
	#[qsignal]
	fn changed(&mut self);
	/// Something may need saving.
	#[qsignal]
	fn edited(&mut self);
	#[qsignal]
	fn play_requested(&mut self, path: String);
	/// Something worth telling the user.
	#[qsignal]
	fn problem(&mut self, text: String);

	/// Reads the playlists from disk. Called once, when the window is ready.
	#[qslot]
	fn load(&mut self) {
		self.library = Library::load();
		self.show();
	}

	/// Writes the playlists to disk. Returns what went wrong, or nothing.
	#[qslot]
	fn save(&mut self) -> String {
		self.library.save().err().unwrap_or_default()
	}

	/// Writes the playlist on screen to a file of the user's choice.
	#[qslot]
	fn save_copy(&mut self, path: String) -> String {
		let items = &self.library.visible_list().items;
		let text = m3u::write(items.iter().map(|item| &item.entry));
		store::write(Path::new(&path), &text).map_or_else(|e| e.to_string(), |()| String::new())
	}

	/// Puts files in the default playlist and plays the first. A single one
	/// replaces what was there, and with `siblings` brings along its folder.
	#[qslot]
	fn open(&mut self, paths: Vec<String>, siblings: bool) {
		let paths = plain_paths(paths);
		self.opened += 1;
		let opened = self.opened;
		let window = self.get_thread_handle();
		// Searching folders can take a while, so the window doesn't wait for it.
		std::thread::spawn(move || {
			let replace = paths.len() == 1;
			let (entries, row) = match paths.as_slice() {
				[path] => media::open(path, siblings),
				_ => (media::collect(&paths), 0),
			};
			window.invoke_mut(move |playlists| {
				if playlists.opened == opened {
					playlists.finish_opening(entries, row, replace);
				}
			});
		});
	}

	/// Adds files to the playlist on screen, before `row` or at the end (-1).
	#[qslot]
	fn add(&mut self, paths: Vec<String>, row: i32) {
		let paths = plain_paths(paths);
		let name = self.library.visible_list().name.clone();
		let window = self.get_thread_handle();
		std::thread::spawn(move || {
			let entries = media::collect(&paths);
			window.invoke_mut(move |playlists| {
				playlists.finish_adding(entries, &name, index(row));
			});
		});
	}

	// Playing

	/// Plays a row of the playlist on screen.
	#[qslot]
	fn play(&mut self, row: i32) {
		let list = self.library.visible_list();
		if let Some(item) = list.index_at(index(row)) {
			list.set_playing(Some(item));
			self.library.active = self.library.visible;
			self.play_marked();
		}
	}

	/// Plays the file that played last, or the first one.
	#[qslot]
	fn play_last(&mut self) {
		if self.library.active_list().playing_item().is_some() {
			self.play_marked();
		} else {
			self.step(true, false, false);
		}
	}

	/// Plays the next or previous file. Returns false when there is none.
	#[qslot]
	fn step(&mut self, forward: bool, shuffle: bool, wrap: bool) -> bool {
		let found = self
			.library
			.active_list()
			.step(forward, shuffle, wrap)
			.is_some();
		if found {
			self.play_marked();
		}
		found
	}

	#[qslot]
	fn reshuffle(&mut self) {
		for list in &mut self.library.lists {
			list.reshuffle();
		}
	}

	// Selecting

	#[qslot]
	fn select(&mut self, row: i32, toggle: bool, range: bool) {
		let mode = select_mode(toggle, range);
		self.library.visible_list().select(index(row), mode);
		self.show();
	}

	#[qslot]
	fn move_cursor(&mut self, distance: i32, range: bool) {
		let mode = select_mode(false, range);
		let distance = isize::try_from(distance).unwrap_or(0);
		self.library.visible_list().move_cursor(distance, mode);
		self.show();
	}

	#[qslot]
	fn select_all(&mut self, selected: bool) {
		self.library.visible_list().select_all(selected);
		self.show();
	}

	#[qslot]
	fn invert_selection(&mut self) {
		self.library.visible_list().invert_selection();
		self.show();
	}

	// Changing

	#[qslot]
	fn remove_selected(&mut self) {
		self.edit(|list| list.remove_selected());
	}

	#[qslot]
	fn clear(&mut self) {
		self.edit(Playlist::clear);
	}

	/// Moves the selected rows so that they stand before `row`.
	#[qslot]
	fn move_selected_to(&mut self, row: i32) {
		self.edit(|list| list.move_selected_to(index(row)));
	}

	#[qslot]
	fn move_selected(&mut self, down: bool) {
		self.edit(|list| list.move_selected(down));
	}

	// Searching and sorting

	#[qslot]
	fn set_search(&mut self, text: String) {
		self.library.visible_list().set_search(text);
		self.show();
	}

	/// `sort` and `groups` are names from `field_names`, with a `-` in front for
	/// descending. The first counts most.
	#[qslot]
	fn set_order(&mut self, sort: Vec<String>, groups: Vec<String>) {
		self.edit(|list| list.set_order(read_rules(&sort), read_rules(&groups)));
	}

	/// Makes the sorted order the user's own, which can be changed by hand.
	#[qslot]
	fn keep_order(&mut self) {
		self.edit(Playlist::keep_order);
	}

	/// Everything to sort by, or only what makes sense for groups.
	#[qslot]
	fn field_names(&self, groups: bool) -> Vec<String> {
		FIELDS
			.iter()
			.filter(|field| field.groups || !groups)
			.map(|field| field.id.to_owned())
			.collect()
	}

	/// What to call a field in the window.
	#[qslot]
	fn field_label(&self, name: String) -> String {
		FIELDS
			.iter()
			.find(|field| field.id == name)
			.map_or_else(String::new, |field| field.label.to_owned())
	}

	// Files on disk

	#[qslot]
	fn selected_paths(&mut self) -> Vec<String> {
		self.library.visible_list().selected_paths()
	}

	/// Reads the titles and lengths of the selected files again.
	#[qslot]
	fn refresh_selected(&mut self) {
		self.library.visible_list().refresh_selected();
		self.show();
	}

	/// These files were moved to the trash.
	#[qslot]
	fn forget_files(&mut self, paths: Vec<String>) {
		for list in &mut self.library.lists {
			list.forget(&paths);
		}
		self.show();
		self.edited();
	}

	#[qslot]
	fn file_renamed(&mut self, old: String, new: String) {
		for list in &mut self.library.lists {
			list.rename_file(&old, &new);
		}
		self.library.sort();
		self.show();
		self.edited();
	}

	// Tabs

	#[qslot]
	fn show_tab(&mut self, tab: i32) {
		if index(tab) < self.library.lists.len() {
			self.library.visible = index(tab);
			self.show();
			self.edited();
		}
	}

	#[qslot]
	fn is_free_name(&self, name: String) -> bool {
		self.library.is_free(&name)
	}

	#[qslot]
	fn suggest_name(&self) -> String {
		self.library.free_name("New Playlist")
	}

	#[qslot]
	fn create_tab(&mut self, name: String) {
		self.library.create(&name);
		self.show();
		self.edited();
	}

	#[qslot]
	fn copy_tab(&mut self, tab: i32) {
		self.library.copy(index(tab));
		self.show();
		self.edited();
	}

	#[qslot]
	fn rename_tab(&mut self, tab: i32, name: String) {
		self.library.rename(index(tab), &name);
		self.show();
		self.edited();
	}

	/// Returns whether the removed playlist was the one that plays.
	#[qslot]
	fn remove_tab(&mut self, tab: i32) -> bool {
		let was_active = self.library.remove(index(tab));
		self.show();
		self.edited();
		was_active
	}

	#[qslot]
	fn move_tab(&mut self, from: i32, to: i32) {
		self.library.move_list(index(from), index(to));
		self.show();
		self.edited();
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn rows_show_a_title_and_length() {
		let mut list = Playlist::default();
		let known = Entry {
			path: "/films/a.mkv".to_owned(),
			title: "A Film".to_owned(),
			duration: 61.0,
			info: None,
		};
		list.insert(0, vec![Entry::new("/films/b.c.mkv".to_owned()), known]);
		let rows = rows(&list);
		assert_eq!(
			(rows[0].title.as_str(), rows[0].length.as_str()),
			("b.c", "")
		);
		assert_eq!(
			(rows[1].title.as_str(), rows[1].length.as_str()),
			("A Film", "1:01")
		);
		assert_eq!(summary(&list), "2 files · 1:01");
		list.set_search("b.c".to_owned());
		assert_eq!(summary(&list), "1 of 2 files");
		assert_eq!(summary(&Playlist::default()), "");
	}

	#[test]
	fn dropped_files_become_paths() {
		let dropped = ["file:///a%20b.mkv", "/c.mkv", "https://example.com/d.mkv"];
		assert_eq!(
			plain_paths(dropped.map(str::to_owned).into()),
			["/a b.mkv", "/c.mkv"]
		);
	}
}
