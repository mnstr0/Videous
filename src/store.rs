// SPDX-License-Identifier: GPL-3.0-or-later
// Adapted from Audious (crates/audious-library/src/paths.rs and settings.rs),
// Copyright (c) 2026 mnstr0, Apache-2.0.

//! Keeps the app's own files in `~/.config/videous`, as readable JSON.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde::de::DeserializeOwned;

/// The folder where desktop programs keep their settings, usually `~/.config`.
pub fn config_dir() -> Option<PathBuf> {
	std::env::var_os("XDG_CONFIG_HOME")
		.map(PathBuf::from)
		.filter(|path| path.is_absolute())
		.or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".config")))
}

/// The full path of one of our files, such as `settings.json`.
fn path_of(name: &str) -> Option<PathBuf> {
	Some(config_dir()?.join("videous").join(name))
}

/// Reads one of our files. `None` means "use the defaults".
pub fn load<T: DeserializeOwned>(name: &str) -> Option<T> {
	load_from(&path_of(name)?)
}

/// Writes one of our files.
pub fn save<T: Serialize>(name: &str, value: &T) -> Result<(), String> {
	let path = path_of(name).ok_or("the home folder is unknown")?;
	save_to(&path, value).map_err(|error| format!("{}: {error}", path.display()))
}

/// A missing file gives `None`. So does a damaged one, which is first renamed
/// to end in `.bad`, so the next save doesn't wipe out what was in it.
fn load_from<T: DeserializeOwned>(path: &Path) -> Option<T> {
	let problem = match std::fs::read_to_string(path) {
		Ok(text) => match serde_json::from_str(&text) {
			Ok(value) => return Some(value),
			Err(error) => error.to_string(),
		},
		Err(error) if error.kind() == ErrorKind::NotFound => return None,
		Err(error) => error.to_string(),
	};
	let backup = path.with_extension("json.bad");
	eprintln!("Cannot use {}: {problem}", path.display());
	match std::fs::rename(path, &backup) {
		Ok(()) => eprintln!("It was kept as {}", backup.display()),
		Err(error) => eprintln!("It could not be renamed: {error}"),
	}
	None
}

/// Writes to a temporary file first and then swaps it in, so a crash or a full
/// disk can't leave a half-written file behind.
fn save_to<T: Serialize>(path: &Path, value: &T) -> std::io::Result<()> {
	// If the file is a link (as in a "dotfiles" folder), replace what it points to.
	let path = path.canonicalize().unwrap_or_else(|_| path.to_owned());
	if let Some(folder) = path.parent() {
		std::fs::create_dir_all(folder)?;
	}
	let mut json = serde_json::to_vec_pretty(value)?;
	json.push(b'\n');
	// The process number keeps two running players from sharing this file.
	let temporary = path.with_extension(format!("{}.tmp", std::process::id()));
	let result = std::fs::write(&temporary, json).and_then(|()| std::fs::rename(&temporary, &path));
	if result.is_err() {
		// It may not exist, so it doesn't matter if this fails.
		let _ = std::fs::remove_file(&temporary);
	}
	result
}

#[cfg(test)]
mod tests {
	use super::*;

	/// An empty folder for one test, removed when the test ends.
	struct TestFolder(PathBuf);

	impl TestFolder {
		fn new(name: &str) -> Self {
			let folder =
				std::env::temp_dir().join(format!("videous-{name}-{}", std::process::id()));
			std::fs::create_dir_all(&folder).expect("the temporary folder is writable");
			Self(folder)
		}
	}

	impl Drop for TestFolder {
		fn drop(&mut self) {
			let _ = std::fs::remove_dir_all(&self.0);
		}
	}

	#[test]
	fn saves_and_loads() {
		let folder = TestFolder::new("saves");
		let path = folder.0.join("new/folder/numbers.json");
		save_to(&path, &vec![1, 2]).expect("saving works");
		save_to(&path, &vec![3]).expect("replacing works");
		assert_eq!(load_from::<Vec<i32>>(&path), Some(vec![3]));
		let files = std::fs::read_dir(path.parent().expect("it has a folder"))
			.expect("the folder exists")
			.count();
		assert_eq!(files, 1, "no temporary file is left behind");
	}

	#[test]
	fn missing_file_is_nothing() {
		let folder = TestFolder::new("missing");
		assert_eq!(load_from::<Vec<i32>>(&folder.0.join("none.json")), None);
	}

	#[test]
	fn damaged_file_is_kept() {
		let folder = TestFolder::new("damaged");
		let path = folder.0.join("settings.json");
		std::fs::write(&path, "{ oops").expect("the file is writable");
		assert_eq!(load_from::<Vec<i32>>(&path), None);
		let kept = std::fs::read_to_string(folder.0.join("settings.json.bad"));
		assert_eq!(kept.expect("the backup exists"), "{ oops");
		assert!(!path.exists());
	}

	#[test]
	fn a_link_stays_a_link() {
		let folder = TestFolder::new("link");
		let (real, link) = (folder.0.join("real.json"), folder.0.join("link.json"));
		save_to(&real, &vec![1]).expect("saving works");
		std::os::unix::fs::symlink(&real, &link).expect("links work");
		save_to(&link, &vec![2]).expect("saving works");
		assert!(link.is_symlink());
		assert_eq!(load_from::<Vec<i32>>(&real), Some(vec![2]));
	}
}
