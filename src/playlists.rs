// SPDX-License-Identifier: GPL-3.0-or-later

//! What the window does with the playlists: adding, playing and removing files, and finding out
//! how long they are. The playlists themselves are in `library.rs`.

use std::ffi::CString;
use std::fs::File;
use std::io;
use std::path::Path;

use gpui::{AppContext, Context};

use crate::library::{read_rules, write_rules};
use crate::media::{self, Entry};
use crate::playlist::Playlist;
use crate::state::AppState;
use crate::{format, m3u, store};

/// How many files are looked at by `ffprobe` at the same time.
const MAX_CHECKS: usize = 3;

/// The checks for the lengths of files.
#[derive(Default)]
pub struct Checks {
	/// How many `ffprobe` programs are running.
	running: usize,
	/// `ffprobe` can't be started, so we don't keep trying.
	impossible: bool,
}

/// `3 files · 1:02:03`, or `2 of 3 files · 0:51:02` while searching.
pub fn summary(list: &Playlist) -> String {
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

/// `film.mkv` for `/films/film.mkv`.
pub fn file_name(path: &str) -> &str {
	path.rsplit('/').next().unwrap_or(path)
}

/// Gives a file another name. Unlike `std::fs::rename`, it never replaces a file that is there
/// already.
fn rename_on_disk(old: &str, new: &str) -> io::Result<()> {
	let (from, to) = (CString::new(old)?, CString::new(new)?);
	// SAFETY: both are texts that end with a zero, and live until the call is over.
	let result = unsafe {
		libc::renameat2(
			libc::AT_FDCWD,
			from.as_ptr(),
			libc::AT_FDCWD,
			to.as_ptr(),
			libc::RENAME_NOREPLACE,
		)
	};
	if result == 0 {
		return Ok(());
	}
	let error = io::Error::last_os_error();
	// Some disks, such as network ones, can't promise it, so look first.
	if !matches!(error.raw_os_error(), Some(libc::EINVAL | libc::ENOSYS)) {
		return Err(error);
	}
	if Path::new(new).symlink_metadata().is_ok() {
		return Err(io::ErrorKind::AlreadyExists.into());
	}
	std::fs::rename(old, new)
}

/// Asks the desktop to move a file to the trash.
async fn move_to_trash(path: &str) -> Result<(), String> {
	// The desktop wants proof that we may change the file.
	let file = File::options()
		.read(true)
		.write(true)
		.open(path)
		.map_err(|error| error.to_string())?;
	ashpd::desktop::trash::trash_file(&file)
		.await
		.map_err(|error| error.to_string())
}

impl AppState {
	/// The playlist on screen.
	pub fn playlist(&self) -> &Playlist {
		&self.library.lists[self.library.visible]
	}

	/// Has the playlists saved and drawn, and looks at new files.
	pub fn playlists_changed(&mut self, cx: &mut Context<Self>) {
		self.library_changed = true;
		self.start_checks(cx);
		cx.notify();
	}

	/// Changes the playlist on screen.
	pub fn edit_playlist(&mut self, change: impl FnOnce(&mut Playlist), cx: &mut Context<Self>) {
		change(self.library.visible_list());
		self.playlists_changed(cx);
	}

	/// Selects or searches in the playlist on screen, which needs no saving.
	pub fn browse_playlist(&mut self, change: impl FnOnce(&mut Playlist), cx: &mut Context<Self>) {
		change(self.library.visible_list());
		cx.notify();
	}

	/// Plays a row of the playlist on screen.
	pub fn play_row(&mut self, row: usize, cx: &mut Context<Self>) {
		let list = self.library.visible_list();
		if let Some(item) = list.index_at(row) {
			list.set_playing(Some(item));
			self.library.active = self.library.visible;
			self.play_marked(cx);
		}
	}

	/// Adds files and folders to the playlist on screen, before `row`.
	pub fn add(&mut self, paths: Vec<String>, row: usize, cx: &mut Context<Self>) {
		let name = self.playlist().name.clone();
		// Searching folders can take a while, so the window doesn't wait for it.
		let search = cx.background_spawn(async move { media::collect(&paths) });
		cx.spawn(async move |this, cx| {
			let entries = search.await;
			let _ = this.update(cx, |state, cx| state.insert(entries, &name, row, cx));
		})
		.detach();
	}

	/// Makes a playlist of everything in a folder and shows it, without playing it.
	pub fn add_folder(&mut self, folder: String, cx: &mut Context<Self>) {
		let paths = [folder.clone()];
		let search = cx.background_spawn(async move { media::collect(&paths) });
		cx.spawn(async move |this, cx| {
			let entries = search.await;
			let _ = this.update(cx, |state, cx| {
				if entries.is_empty() {
					state.say("There are no videos or music in there", cx);
					return;
				}
				state.library.add_folder(&folder, entries);
				state.playlists_changed(cx);
			});
		})
		.detach();
	}

	fn insert(&mut self, entries: Vec<Entry>, name: &str, row: usize, cx: &mut Context<Self>) {
		if entries.is_empty() {
			self.say("There are no videos or music in there", cx);
			return;
		}
		// The user may have changed tabs in the meantime.
		if let Some(list) = self.library.lists.iter_mut().find(|list| list.name == name) {
			list.insert(row, entries);
			self.playlists_changed(cx);
		}
	}

	/// Writes the playlist on screen to a file of the user's choice.
	pub fn save_copy(&mut self, path: &Path, cx: &mut Context<Self>) {
		let entries = self.playlist().items.iter().map(|item| &item.entry);
		let text = match store::write(path, &m3u::write(entries)) {
			Ok(()) => format!("Saved {}", path.display()),
			Err(error) => format!("The playlist could not be saved: {error}"),
		};
		self.say(text, cx);
	}

	/// Sorts and groups the playlist on screen. The rules are names from `sorting.rs`, with a
	/// `-` in front for descending. The first counts most.
	pub fn set_order(&mut self, sort: &[String], groups: &[String], cx: &mut Context<Self>) {
		self.edit_playlist(
			|list| list.set_order(read_rules(sort), read_rules(groups)),
			cx,
		);
	}

	/// The rules that sort and group the playlist on screen.
	pub fn order(&self) -> (Vec<String>, Vec<String>) {
		let list = self.playlist();
		(write_rules(list.rules()), write_rules(list.groups()))
	}

	// Tabs

	pub fn show_tab(&mut self, tab: usize, cx: &mut Context<Self>) {
		if tab < self.library.lists.len() {
			self.library.visible = tab;
			self.playlists_changed(cx);
		}
	}

	/// Shows the next or previous playlist. It goes round at the ends.
	pub fn change_tab(&mut self, forward: bool, cx: &mut Context<Self>) {
		let count = self.library.lists.len();
		let step = if forward { 1 } else { count - 1 };
		self.show_tab((self.library.visible + step) % count, cx);
	}

	pub fn remove_tab(&mut self, tab: usize, cx: &mut Context<Self>) {
		if self.library.remove(tab) {
			self.run("stop", cx);
		}
		self.playlists_changed(cx);
	}

	// Files on disk

	/// Gives a file another name in its folder.
	pub fn rename_file(&mut self, path: &str, name: &str, cx: &mut Context<Self>) {
		let folder = &path[..path.len() - file_name(path).len()];
		let new = format!("{folder}{name}");
		if let Err(error) = rename_on_disk(path, &new) {
			let text = if error.kind() == io::ErrorKind::AlreadyExists {
				"There is already a file with this name".to_owned()
			} else {
				format!("The file could not be renamed: {error}")
			};
			self.say(text, cx);
			return;
		}
		if self.player.path == path {
			self.player.path.clone_from(&new);
		}
		self.history.file_renamed(path, &new);
		for list in &mut self.library.lists {
			list.rename_file(path, &new);
		}
		self.library.sort();
		self.playlists_changed(cx);
	}

	pub fn trash_files(&mut self, paths: Vec<String>, cx: &mut Context<Self>) {
		if self.player.has_file() && paths.contains(&self.player.path) {
			self.run("stop", cx);
		}
		let count = paths.len();
		let work = cx.background_spawn(async move {
			let mut moved = Vec::new();
			for path in paths {
				match move_to_trash(&path).await {
					Ok(()) => moved.push(path),
					Err(problem) => log::warn!("cannot move {path} to the trash: {problem}"),
				}
			}
			moved
		});
		cx.spawn(async move |this, cx| {
			let moved = work.await;
			let _ = this.update(cx, |state, cx| {
				for list in &mut state.library.lists {
					list.forget(&moved);
				}
				let left = count - moved.len();
				if left > 0 {
					let text = format!("{left} of {count} could not be moved to the trash");
					state.say(text, cx);
				}
				state.playlists_changed(cx);
			});
		})
		.detach();
	}

	// Titles and lengths

	/// Asks `ffprobe` about files whose length isn't known yet, a few at a time.
	pub fn start_checks(&mut self, cx: &mut Context<Self>) {
		while self.checks.running < MAX_CHECKS && !self.checks.impossible {
			let Some(path) = self.library.next_unchecked() else {
				return;
			};
			self.checks.running += 1;
			let check = cx.background_spawn(async move { media::probe(path) });
			cx.spawn(async move |this, cx| {
				let result = check.await;
				let _ = this.update(cx, |state, cx| state.finish_check(result, cx));
			})
			.detach();
		}
	}

	fn finish_check(&mut self, result: io::Result<Entry>, cx: &mut Context<Self>) {
		self.checks.running -= 1;
		match result {
			Ok(details) => self.library.set_details(&details),
			Err(error) => {
				self.checks.impossible = true;
				log::error!("cannot start ffprobe, so lengths stay unknown: {error}");
			}
		}
		self.playlists_changed(cx);
		if self.checks.running == 0 {
			// Only sorted once all is known, so rows don't jump around all the time.
			self.library.sort();
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::store::TestFolder;

	#[test]
	fn the_summary_counts_files_and_time() {
		let mut list = Playlist::default();
		let known = Entry {
			path: "/films/a.mkv".to_owned(),
			title: "A Film".to_owned(),
			duration: 61.0,
			info: None,
		};
		list.insert(0, vec![Entry::new("/films/b.c.mkv".to_owned()), known]);
		assert_eq!(summary(&list), "2 files · 1:01");
		list.set_search("b.c".to_owned());
		assert_eq!(summary(&list), "1 of 2 files");
		assert_eq!(summary(&Playlist::default()), "");
	}

	#[test]
	fn renaming_never_replaces_a_file() {
		let folder = TestFolder::new("rename");
		std::fs::create_dir_all(&folder.0).expect("the test folder is writable");
		let path = |name: &str| format!("{}/{name}", folder.0.display());
		let write = |name| std::fs::write(path(name), name).expect("the test folder is writable");
		write("a");
		write("b");
		let error = rename_on_disk(&path("a"), &path("b")).expect_err("b is there");
		assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
		let text = std::fs::read_to_string(path("b")).expect("b is still there");
		assert_eq!(text, "b");
		rename_on_disk(&path("a"), &path("c")).expect("c is free");
		assert!(Path::new(&path("c")).exists() && !Path::new(&path("a")).exists());
	}
}
