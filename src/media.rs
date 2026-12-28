// SPDX-FileCopyrightText: 2020 George Florea Bănuș <georgefb899@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later
// Follows Haruna's rules for loading folders (src/Playlist/playlistmodel.cpp).

//! Finds video and audio files on disk and reads their titles and lengths.

use std::cmp::Ordering;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde::Deserialize;

use crate::m3u;

const VIDEO: &[&str] = &[
	"mkv", "mp4", "m4v", "webm", "avi", "mov", "wmv", "flv", "ts", "m2ts", "mts", "mpg", "mpeg",
	"ogv", "ogm", "3gp", "vob", "divx", "asf", "rmvb",
];
const AUDIO: &[&str] = &[
	"mp3", "flac", "ogg", "oga", "opus", "m4a", "m4b", "aac", "wav", "wma", "mka", "ape", "wv",
	"aiff", "aif", "ac3", "dts",
];
const PLAYLIST: &[&str] = &["m3u", "m3u8"];

/// A file in a playlist, and what is known about it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Entry {
	pub path: String,
	/// The title stored inside the file. Often empty.
	pub title: String,
	/// In seconds, or 0 when unknown.
	pub duration: f64,
}

impl Entry {
	pub fn new(path: String) -> Self {
		Self {
			path,
			..Self::default()
		}
	}
}

/// Patterns such as `*.mkv` for every kind of file that can be opened.
pub fn patterns() -> Vec<String> {
	[VIDEO, AUDIO, PLAYLIST]
		.concat()
		.iter()
		.map(|ending| format!("*.{ending}"))
		.collect()
}

fn ends_with(path: &Path, endings: &[&str]) -> bool {
	path.extension()
		.and_then(|ending| ending.to_str())
		.is_some_and(|ending| endings.contains(&ending.to_ascii_lowercase().as_str()))
}

fn is_media(path: &Path) -> bool {
	ends_with(path, VIDEO) || ends_with(path, AUDIO)
}

/// Whether a playlist can hold this file. A playlist file has one path per
/// line, so names that aren't plain text on one line can't be stored.
fn as_entry(path: &Path) -> Option<Entry> {
	let path = path.to_str()?;
	(!path.contains(['\n', '\r'])).then(|| Entry::new(path.to_owned()))
}

/// Everything visible in a folder. A folder that can't be read counts as empty.
fn contents(folder: &Path) -> Vec<PathBuf> {
	match std::fs::read_dir(folder) {
		Ok(entries) => entries
			.flatten()
			.filter(|entry| !entry.file_name().as_encoded_bytes().starts_with(b"."))
			.map(|entry| entry.path())
			.collect(),
		Err(error) => {
			eprintln!("Cannot read {}: {error}", folder.display());
			Vec::new()
		}
	}
}

/// The media files of a folder and the folders inside it, in natural order.
fn folder_entries(folder: &Path) -> Vec<Entry> {
	let mut found = Vec::new();
	let mut folders = vec![folder.to_owned()];
	while let Some(folder) = folders.pop() {
		for path in contents(&folder) {
			// Links to folders are skipped, because they can lead in circles.
			if path.is_dir() && !path.is_symlink() {
				folders.push(path);
			} else if is_media(&path) && path.is_file() {
				found.extend(as_entry(&path));
			}
		}
	}
	found.sort_by(|a, b| natural_order(&a.path, &b.path));
	found
}

fn playlist_entries(path: &Path) -> Vec<Entry> {
	match std::fs::read(path) {
		Ok(bytes) => m3u::parse(
			&String::from_utf8_lossy(&bytes),
			path.parent().unwrap_or(Path::new("/")),
		),
		Err(error) => {
			eprintln!("Cannot read {}: {error}", path.display());
			Vec::new()
		}
	}
}

/// The media files that files, folders and playlist files lead to.
pub fn collect(paths: &[String]) -> Vec<Entry> {
	paths
		.iter()
		.map(Path::new)
		.flat_map(|path| {
			if path.is_dir() {
				folder_entries(path)
			} else if ends_with(path, PLAYLIST) {
				playlist_entries(path)
			} else if is_media(path) {
				as_entry(path).into_iter().collect()
			} else {
				Vec::new()
			}
		})
		.collect()
}

/// What to put in the playlist when one path is opened, and which row to play.
/// With `siblings`, a file brings along the other files of its folder.
pub fn open(path: &str, siblings: bool) -> (Vec<Entry>, usize) {
	let file = Path::new(path);
	if file.is_dir() || ends_with(file, PLAYLIST) {
		return (collect(&[path.to_owned()]), 0);
	}
	// Whatever its name ends with, a file that was asked for is tried.
	let Some(opened) = as_entry(file) else {
		return (Vec::new(), 0);
	};
	let mut entries: Vec<Entry> = match file.parent() {
		Some(folder) if siblings => contents(folder)
			.iter()
			.filter(|other| *other != file && is_media(other) && other.is_file())
			.filter_map(|other| as_entry(other))
			.collect(),
		_ => Vec::new(),
	};
	entries.push(opened);
	entries.sort_by(|a, b| natural_order(&a.path, &b.path));
	let row = entries.iter().position(|entry| entry.path == path);
	(entries, row.unwrap_or(0))
}

/// The order people expect: `Episode 2` before `Episode 10`, and capital
/// letters make no difference.
pub fn natural_order(a: &str, b: &str) -> Ordering {
	let (mut left, mut right) = (a, b);
	while let (Some(x), Some(y)) = (left.chars().next(), right.chars().next()) {
		let order = if x.is_ascii_digit() && y.is_ascii_digit() {
			let (first, second) = (take_number(&mut left), take_number(&mut right));
			// Without zeros in front, the longer number is the bigger one.
			first.len().cmp(&second.len()).then(first.cmp(second))
		} else {
			left = &left[x.len_utf8()..];
			right = &right[y.len_utf8()..];
			sort_key(x).cmp(&sort_key(y))
		};
		if order.is_ne() {
			return order;
		}
	}
	left.len().cmp(&right.len()).then_with(|| a.cmp(b))
}

/// Cuts the digits off the front of `text` and returns them without leading zeros.
fn take_number<'a>(text: &mut &'a str) -> &'a str {
	let end = text
		.find(|c: char| !c.is_ascii_digit())
		.unwrap_or(text.len());
	let (number, rest) = text.split_at(end);
	*text = rest;
	number.trim_start_matches('0')
}

/// `/` sorts first, so a folder's files stay together.
fn sort_key(c: char) -> char {
	if c == '/' {
		'\0'
	} else {
		c.to_lowercase().next().unwrap_or(c)
	}
}

/// The part of `ffprobe`'s answer that we use.
#[derive(Deserialize)]
struct Probe {
	format: ProbeFormat,
}
#[derive(Deserialize)]
struct ProbeFormat {
	duration: Option<String>,
	#[serde(default)]
	tags: ProbeTags,
}
#[derive(Default, Deserialize)]
struct ProbeTags {
	title: Option<String>,
}

/// Reads a file's title and length with `ffprobe`, a part of FFmpeg. A file
/// it can't read gives an entry without them. The error means that `ffprobe`
/// itself can't be started.
pub fn probe(path: String) -> std::io::Result<Entry> {
	let output = Command::new("ffprobe")
		// Only look at the file itself, never at a web address named in it.
		.args(["-v", "error", "-protocol_whitelist", "file"])
		.args(["-show_entries", "format=duration:format_tags=title"])
		.args(["-of", "json", "-i"])
		.arg(&path)
		.stdin(Stdio::null())
		.output()?;
	Ok(if output.status.success() {
		read_probe(path, &output.stdout)
	} else {
		Entry::new(path)
	})
}

fn read_probe(path: String, json: &[u8]) -> Entry {
	let Ok(Probe { format }) = serde_json::from_slice(json) else {
		return Entry::new(path);
	};
	let duration = format.duration.and_then(|text| text.parse().ok());
	Entry {
		path,
		title: format.tags.title.unwrap_or_default().trim().to_owned(),
		duration: duration.unwrap_or(0.0),
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::store::TestFolder;

	fn names(entries: &[Entry]) -> Vec<&str> {
		entries
			.iter()
			.map(|entry| entry.path.rsplit('/').next().unwrap_or(""))
			.collect()
	}

	fn folder_with(name: &str, files: &[&str]) -> TestFolder {
		let folder = TestFolder::new(name);
		for file in files {
			let path = folder.0.join(file);
			std::fs::create_dir_all(path.parent().expect("it has a folder"))
				.expect("the test folder is writable");
			std::fs::write(path, "").expect("the test folder is writable");
		}
		folder
	}

	fn text(path: &Path) -> String {
		path.to_str().expect("test paths are UTF-8").to_owned()
	}

	#[test]
	fn numbers_sort_by_size() {
		let mut files = ["E10", "e2", "E1", "e02", "Ez", "E"];
		files.sort_by(|a, b| natural_order(a, b));
		assert_eq!(files, ["E", "E1", "e02", "e2", "E10", "Ez"]);
		assert_eq!(natural_order("Show/z", "Show 2/a"), Ordering::Less);
		assert_eq!(natural_order("é1", "é1"), Ordering::Equal);
	}

	#[test]
	fn opening_a_file_brings_its_folder() {
		let files = [
			"ep 10.mkv",
			"ep 2.MKV",
			"notes.txt",
			".hidden.mkv",
			"more/x.mkv",
		];
		let folder = folder_with("siblings", &files);
		let path = text(&folder.0.join("ep 10.mkv"));
		let (entries, row) = open(&path, true);
		assert_eq!(names(&entries), ["ep 2.MKV", "ep 10.mkv"]);
		assert_eq!(row, 1);
		let (entries, row) = open(&path, false);
		assert_eq!((names(&entries), row), (vec!["ep 10.mkv"], 0));
	}

	#[test]
	fn a_file_with_an_odd_name_can_still_be_opened() {
		let folder = folder_with("odd", &["a.mkv", "film.part"]);
		let (entries, row) = open(&text(&folder.0.join("film.part")), true);
		assert_eq!((names(&entries), row), (vec!["a.mkv", "film.part"], 1));
	}

	#[test]
	fn folders_and_playlists_are_unpacked() {
		let folder = folder_with("collect", &["b/2.mkv", "b/1.mp3", "b/c/3.webm", "a.srt"]);
		std::os::unix::fs::symlink(&folder.0, folder.0.join("b/circle")).expect("links work");
		let list = folder.0.join("list.m3u");
		std::fs::write(&list, "b/2.mkv\n").expect("the test folder is writable");
		let paths = [folder.0.join("b"), list, folder.0.join("a.srt")].map(|path| text(&path));
		assert_eq!(
			names(&collect(&paths)),
			["1.mp3", "2.mkv", "3.webm", "2.mkv"]
		);
	}

	#[test]
	fn reads_what_ffprobe_says() {
		let json = br#"{"format": {"duration": "12.500000", "tags": {"title": "A Film"}}}"#;
		let entry = read_probe("a".to_owned(), json);
		assert_eq!((entry.title.as_str(), entry.duration), ("A Film", 12.5));
		assert_eq!(
			read_probe("a".to_owned(), br#"{"format": {}}"#),
			Entry::new("a".to_owned())
		);
		assert_eq!(
			read_probe("a".to_owned(), b"oops"),
			Entry::new("a".to_owned())
		);
	}
}
