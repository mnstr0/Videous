// SPDX-License-Identifier: GPL-3.0-or-later
// Adapted from Audious (crates/audious-library/src/paths.rs and settings.rs),
// Copyright (c) 2026 mnstr0, Apache-2.0.

//! Keeps the app's own files in `~/.config/videous`, most as readable JSON.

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

/// Like `load`, for a file that isn't JSON.
pub fn load_text(name: &str) -> Option<String> {
	read(&path_of(name)?)
}

/// Writes one of our files.
pub fn save<T: Serialize>(name: &str, value: &T) -> Result<(), String> {
	let mut json = serde_json::to_string_pretty(value).map_err(|error| error.to_string())?;
	json.push('\n');
	save_text(name, &json)
}

/// Like `save`, for a file that isn't JSON.
pub fn save_text(name: &str, text: &str) -> Result<(), String> {
	let path = path_of(name).ok_or("the home folder is unknown")?;
	write(&path, text).map_err(|error| format!("{}: {error}", path.display()))
}

/// Deletes one of our files. It is fine if it doesn't exist.
pub fn remove(name: &str) -> Result<(), String> {
	let path = path_of(name).ok_or("the home folder is unknown")?;
	match std::fs::remove_file(&path) {
		Err(error) if error.kind() != ErrorKind::NotFound => {
			Err(format!("{}: {error}", path.display()))
		}
		_ => Ok(()),
	}
}

/// The names of the files in one of our folders.
pub fn list(folder: &str) -> Vec<String> {
	path_of(folder)
		.and_then(|path| std::fs::read_dir(path).ok())
		.into_iter()
		.flatten()
		.flatten()
		.filter_map(|entry| entry.file_name().into_string().ok())
		.collect()
}

/// A missing file gives `None`. So does a damaged one, which is set aside.
fn load_from<T: DeserializeOwned>(path: &Path) -> Option<T> {
	match serde_json::from_str(&read(path)?) {
		Ok(value) => Some(value),
		Err(error) => {
			set_aside(path, &error.to_string());
			None
		}
	}
}

/// A missing file gives `None`. So does an unreadable one, which is set aside.
fn read(path: &Path) -> Option<String> {
	match std::fs::read_to_string(path) {
		Ok(text) => Some(text),
		Err(error) => {
			if error.kind() != ErrorKind::NotFound {
				set_aside(path, &error.to_string());
			}
			None
		}
	}
}

/// Renames a file to end in `.bad`, so the next save doesn't wipe out what was
/// in it.
fn set_aside(path: &Path, problem: &str) {
	let backup = with_ending(path, ".bad");
	eprintln!("Cannot use {}: {problem}", path.display());
	match std::fs::rename(path, &backup) {
		Ok(()) => eprintln!("It was kept as {}", backup.display()),
		Err(error) => eprintln!("It could not be renamed: {error}"),
	}
}

fn with_ending(path: &Path, ending: &str) -> PathBuf {
	let mut longer = path.as_os_str().to_owned();
	longer.push(ending);
	longer.into()
}

/// Writes to a temporary file first and then swaps it in, so a crash or a full
/// disk can't leave a half-written file behind.
pub fn write(path: &Path, text: &str) -> std::io::Result<()> {
	// If the file is a link (as in a "dotfiles" folder), replace what it points to.
	let path = path.canonicalize().unwrap_or_else(|_| path.to_owned());
	if let Some(folder) = path.parent() {
		std::fs::create_dir_all(folder)?;
	}
	// The process number keeps two running players from sharing this file.
	let temporary = with_ending(&path, &format!(".{}.tmp", std::process::id()));
	let result = std::fs::write(&temporary, text).and_then(|()| std::fs::rename(&temporary, &path));
	if result.is_err() {
		// It may not exist, so it doesn't matter if this fails.
		let _ = std::fs::remove_file(&temporary);
	}
	result
}

/// An empty folder for one test, removed when the test ends.
#[cfg(test)]
pub struct TestFolder(pub PathBuf);

#[cfg(test)]
impl TestFolder {
	pub fn new(name: &str) -> Self {
		let folder = std::env::temp_dir().join(format!("videous-{name}-{}", std::process::id()));
		std::fs::create_dir_all(&folder).expect("the temporary folder is writable");
		Self(folder)
	}
}

#[cfg(test)]
impl Drop for TestFolder {
	fn drop(&mut self) {
		let _ = std::fs::remove_dir_all(&self.0);
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn saves_and_loads() {
		let folder = TestFolder::new("saves");
		let path = folder.0.join("new/folder/numbers.json");
		write(&path, "[1, 2]").expect("saving works");
		write(&path, "[3]").expect("replacing works");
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
		write(&real, "[1]").expect("saving works");
		std::os::unix::fs::symlink(&real, &link).expect("links work");
		write(&link, "[2]").expect("saving works");
		assert!(link.is_symlink());
		assert_eq!(load_from::<Vec<i32>>(&real), Some(vec![2]));
	}
}
