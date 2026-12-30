// SPDX-License-Identifier: GPL-3.0-or-later

//! The rows of the library panel: the user's video folders, and what is inside the ones that
//! are open. (The playlists are in `library.rs`.)
//!
//! A folder is only read from the disk when it is opened, so a library can be as large as it
//! likes. This part never reads anything itself: it says what to read, and `library_panel.rs`
//! does that in the background and hands over the result.

use std::collections::{HashMap, HashSet};

use crate::media::Folder;
use crate::playlists::file_name;

/// A place in the tree. One library may lie inside another, so the path alone isn't enough.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Spot {
	pub library: String,
	pub path: String,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
	Library,
	Folder,
	File,
}

pub struct Row {
	pub spot: Spot,
	pub kind: Kind,
	/// How many folders it is inside of, counted from the library.
	pub depth: usize,
	pub name: String,
	pub open: bool,
	/// Why nothing is listed below an open folder.
	pub note: &'static str,
}

#[derive(Default)]
pub struct Tree {
	libraries: Vec<String>,
	open: HashSet<Spot>,
	/// What was read so far. `None` is a folder that can't be read.
	contents: HashMap<String, Option<Folder>>,
	rows: Vec<Row>,
	/// The row that the keyboard is on.
	cursor: Option<Spot>,
}

impl Tree {
	pub fn rows(&self) -> &[Row] {
		&self.rows
	}

	pub fn libraries(&self) -> &[String] {
		&self.libraries
	}

	/// Shows these libraries. A single one is opened, because there is nothing to choose.
	pub fn set_libraries(&mut self, libraries: &[String]) {
		self.libraries = libraries.to_vec();
		self.open.retain(|spot| libraries.contains(&spot.library));
		if let [only] = libraries {
			self.open.insert(Spot {
				library: only.clone(),
				path: only.clone(),
			});
		}
		self.rebuild();
	}

	/// The open folders on screen, each once.
	pub fn open_folders(&self) -> Vec<String> {
		let mut open: Vec<String> = self
			.rows
			.iter()
			.filter(|row| row.open)
			.map(|row| row.spot.path.clone())
			.collect();
		open.sort_unstable();
		open.dedup();
		open
	}

	/// Takes what was read from a folder.
	pub fn fill(&mut self, path: String, contents: Option<Folder>) {
		self.contents.insert(path, contents);
		self.rebuild();
	}

	pub fn open(&mut self, row: usize) {
		if let Some(row) = self.rows.get(row)
			&& row.kind != Kind::File
		{
			self.open.insert(row.spot.clone());
			self.rebuild();
		}
	}

	pub fn close(&mut self, row: usize) {
		if let Some(row) = self.rows.get(row) {
			self.open.remove(&row.spot);
			self.rebuild();
		}
	}

	/// Takes what was read from folders of a library, and opens them all.
	pub fn fill_open(&mut self, library: &str, found: Vec<(String, Option<Folder>)>) {
		for (path, contents) in found {
			self.open.insert(Spot {
				library: library.to_owned(),
				path: path.clone(),
			});
			self.contents.insert(path, contents);
		}
		self.rebuild();
	}

	pub fn close_all(&mut self) {
		self.open.clear();
		self.rebuild();
	}

	// The keyboard's row

	pub fn cursor_row(&self) -> Option<usize> {
		let cursor = self.cursor.as_ref()?;
		self.rows.iter().position(|row| row.spot == *cursor)
	}

	pub fn select(&mut self, row: usize) {
		if let Some(row) = self.rows.get(row) {
			self.cursor = Some(row.spot.clone());
		}
	}

	pub fn move_cursor(&mut self, distance: isize) {
		let row = match self.cursor_row() {
			Some(row) => row.saturating_add_signed(distance),
			None => 0,
		};
		self.select(row.min(self.rows.len().saturating_sub(1)));
	}

	/// The row of the folder that a row is in.
	pub fn parent(&self, row: usize) -> Option<usize> {
		let depth = self.rows.get(row)?.depth;
		self.rows[..row].iter().rposition(|row| row.depth < depth)
	}

	// The rows

	fn rebuild(&mut self) {
		let mut rows = Vec::new();
		for library in &self.libraries {
			let name = file_name(library);
			let is_unclear = |other: &String| other != library && file_name(other) == name;
			let name = if name.is_empty() || self.libraries.iter().any(is_unclear) {
				library
			} else {
				name
			};
			let spot = Spot {
				library: library.clone(),
				path: library.clone(),
			};
			self.add(&mut rows, spot, Kind::Library, 0, name.to_owned());
		}
		self.rows = rows;
		self.find_cursor();
	}

	/// Adds a folder, and what is inside it if it is open.
	fn add(&self, rows: &mut Vec<Row>, spot: Spot, kind: Kind, depth: usize, name: String) {
		let open = self.open.contains(&spot);
		let contents = self.contents.get(&spot.path).filter(|_| open);
		let note = match contents {
			Some(None) => "can't be read",
			Some(Some(folder)) if folder.folders.is_empty() && folder.files.is_empty() => "empty",
			_ => "",
		};
		let library = spot.library.clone();
		rows.push(Row {
			spot,
			kind,
			depth,
			name,
			open,
			note,
		});
		let Some(Some(folder)) = contents else {
			return;
		};
		let inside = |path: &String| Spot {
			library: library.clone(),
			path: path.clone(),
		};
		for path in &folder.folders {
			let name = file_name(path).to_owned();
			self.add(rows, inside(path), Kind::Folder, depth + 1, name);
		}
		rows.extend(folder.files.iter().map(|path| Row {
			spot: inside(path),
			kind: Kind::File,
			depth: depth + 1,
			name: file_name(path).to_owned(),
			open: false,
			note: "",
		}));
	}

	/// If the keyboard's row is gone, the closest folder around it takes its place.
	fn find_cursor(&mut self) {
		while self.cursor_row().is_none() {
			let Some(cursor) = &mut self.cursor else {
				return;
			};
			match cursor.path.rfind('/') {
				Some(end) if cursor.path.len() > cursor.library.len() => {
					// The slash belongs to the name of the topmost folder, "/".
					cursor.path.truncate(end.max(cursor.library.len()));
				}
				_ => self.cursor = None,
			}
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn folder(folders: &[&str], files: &[&str]) -> Option<Folder> {
		let texts = |paths: &[&str]| paths.iter().map(|path| (*path).to_owned()).collect();
		Some(Folder {
			folders: texts(folders),
			files: texts(files),
		})
	}

	fn shown(tree: &Tree) -> Vec<String> {
		tree.rows()
			.iter()
			.map(|row| format!("{}{}", " ".repeat(row.depth), row.name))
			.collect()
	}

	fn libraries(paths: &[&str]) -> Vec<String> {
		paths.iter().map(|path| (*path).to_owned()).collect()
	}

	/// `/films` with a folder and a file, and the keyboard on a file in that folder.
	fn tree() -> Tree {
		let mut tree = Tree::default();
		tree.set_libraries(&libraries(&["/films"]));
		assert_eq!(tree.open_folders(), ["/films"]);
		tree.fill(
			"/films".to_owned(),
			folder(&["/films/a"], &["/films/x.mkv"]),
		);
		tree.open(1);
		tree.fill("/films/a".to_owned(), folder(&[], &["/films/a/1.mkv"]));
		tree.select(2);
		tree
	}

	#[test]
	fn folders_open_and_close() {
		let mut tree = tree();
		assert_eq!(shown(&tree), ["films", " a", "  1.mkv", " x.mkv"]);
		tree.open(3);
		assert!(!tree.rows()[3].open, "it is a file");
		assert_eq!((tree.parent(2), tree.parent(3)), (Some(1), Some(0)));
		assert_eq!(tree.parent(0), None);
		tree.close(1);
		assert_eq!(shown(&tree), ["films", " a", " x.mkv"]);
		assert_eq!(tree.cursor_row(), Some(1), "it moved to the closed folder");
		tree.close_all();
		assert_eq!(shown(&tree), ["films"]);
		assert_eq!(tree.cursor_row(), Some(0));
	}

	#[test]
	fn all_folders_can_open_at_once() {
		let mut tree = Tree::default();
		tree.set_libraries(&libraries(&["/films", "/shows"]));
		let found = vec![
			("/films".to_owned(), folder(&["/films/a"], &[])),
			("/films/a".to_owned(), folder(&[], &["/films/a/1.mkv"])),
		];
		tree.fill_open("/films", found);
		assert_eq!(shown(&tree), ["films", " a", "  1.mkv", "shows"]);
		assert_eq!(tree.open_folders(), ["/films", "/films/a"]);
	}

	#[test]
	fn the_cursor_stops_at_the_ends() {
		let mut tree = tree();
		tree.move_cursor(-9);
		assert_eq!(tree.cursor_row(), Some(0));
		tree.move_cursor(9);
		assert_eq!(tree.cursor_row(), Some(3));
		tree.set_libraries(&[]);
		tree.move_cursor(1);
		assert_eq!(tree.cursor_row(), None);
	}

	#[test]
	fn changes_on_the_disk_show() {
		let mut tree = tree();
		assert_eq!(tree.open_folders(), ["/films", "/films/a"]);
		tree.fill("/films".to_owned(), folder(&[], &["/films/x.mkv"]));
		assert_eq!(shown(&tree), ["films", " x.mkv"], "a is gone");
		assert_eq!(tree.cursor_row(), Some(0));
		assert_eq!(tree.open_folders(), ["/films"]);
		tree.fill("/films".to_owned(), folder(&["/films/a"], &[]));
		assert_eq!(shown(&tree), ["films", " a", "  1.mkv"], "it is still open");
	}

	#[test]
	fn a_library_inside_another_opens_by_itself() {
		let mut tree = Tree::default();
		let both = libraries(&["/films", "/films/a"]);
		tree.set_libraries(&both);
		assert!(tree.open_folders().is_empty(), "both are closed");
		tree.open(0);
		tree.fill("/films".to_owned(), folder(&["/films/a"], &[]));
		tree.open(2);
		tree.fill("/films/a".to_owned(), folder(&[], &["/films/a/1.mkv"]));
		assert_eq!(shown(&tree), ["films", " a", "a", " 1.mkv"]);
	}

	#[test]
	fn libraries_can_be_told_apart() {
		let mut tree = Tree::default();
		tree.set_libraries(&libraries(&["/a/films", "/b/films", "/c/shows", "/"]));
		assert_eq!(shown(&tree), ["/a/films", "/b/films", "shows", "/"]);
	}

	#[test]
	fn the_topmost_folder_can_be_a_library() {
		let mut tree = Tree::default();
		tree.set_libraries(&libraries(&["/"]));
		tree.fill("/".to_owned(), folder(&["/films"], &[]));
		tree.select(1);
		tree.close(0);
		assert_eq!(tree.cursor_row(), Some(0));
	}

	#[test]
	fn says_why_a_folder_shows_nothing() {
		let mut tree = Tree::default();
		tree.set_libraries(&libraries(&["/films"]));
		assert_eq!(tree.rows()[0].note, "", "it isn't read yet");
		tree.fill("/films".to_owned(), folder(&[], &[]));
		assert_eq!(tree.rows()[0].note, "empty");
		tree.fill("/films".to_owned(), None);
		assert_eq!(tree.rows()[0].note, "can't be read");
	}
}
