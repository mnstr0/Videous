// SPDX-FileCopyrightText: 2020 George Florea Bănuș <georgefb899@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later
// Follows Haruna's rules for loading folders (src/Playlist/playlistmodel.cpp).

//! Finds video and audio files on disk and reads their titles and lengths.

use std::cmp::Ordering;
use std::collections::HashMap;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::UNIX_EPOCH;

use serde::Deserialize;

use crate::{format, m3u};

const VIDEO: &[&str] = &[
	"mkv", "mp4", "m4v", "webm", "avi", "mov", "wmv", "flv", "ts", "m2ts", "mts", "mpg", "mpeg",
	"ogv", "ogm", "3gp", "vob", "divx", "asf", "rmvb",
];
const AUDIO: &[&str] = &[
	"mp3", "flac", "ogg", "oga", "opus", "m4a", "m4b", "aac", "wav", "wma", "mka", "ape", "wv",
	"aiff", "aif", "ac3", "dts",
];
const PLAYLIST: &[&str] = &["m3u", "m3u8"];
const SUBTITLE: &[&str] = &[
	"srt", "ass", "ssa", "vtt", "sub", "idx", "sup", "smi", "ttml", "lrc",
];

/// A file in a playlist, and what is known about it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Entry {
	pub path: String,
	/// The title stored inside the file. Often empty.
	pub title: String,
	/// In seconds, or 0 when unknown.
	pub duration: f64,
	/// Only there once the file has been read. Used for sorting.
	pub info: Option<Box<Info>>,
}

/// More facts about a file. Unknown ones are 0 or empty.
#[derive(Debug, Clone, PartialEq)]
pub struct Info {
	/// In bytes.
	pub size: f64,
	/// When the file was last changed, in seconds since 1970.
	pub modified: f64,
	/// Bits per second.
	pub bitrate: f64,
	pub track: f64,
	pub disc: f64,
	pub year: f64,
	pub genre: String,
	pub album: String,
	pub artist: String,
	pub album_artist: String,
	pub composer: String,
	pub lyricist: String,
	pub audio_codec: String,
	pub sample_rate: f64,
	pub video_codec: String,
	pub frame_rate: f64,
	pub width: i32,
	pub height: i32,
}

impl Info {
	pub const EMPTY: Self = Self {
		size: 0.0,
		modified: 0.0,
		bitrate: 0.0,
		track: 0.0,
		disc: 0.0,
		year: 0.0,
		genre: String::new(),
		album: String::new(),
		artist: String::new(),
		album_artist: String::new(),
		composer: String::new(),
		lyricist: String::new(),
		audio_codec: String::new(),
		sample_rate: 0.0,
		video_codec: String::new(),
		frame_rate: 0.0,
		width: 0,
		height: 0,
	};
}

impl Entry {
	pub fn new(path: String) -> Self {
		Self {
			path,
			..Self::default()
		}
	}
}

fn ends_with(path: &Path, endings: &[&str]) -> bool {
	path.extension()
		.and_then(|ending| ending.to_str())
		.is_some_and(|ending| endings.contains(&ending.to_ascii_lowercase().as_str()))
}

fn is_media(path: &Path) -> bool {
	ends_with(path, VIDEO) || ends_with(path, AUDIO)
}

pub fn is_subtitle(path: &str) -> bool {
	ends_with(Path::new(path), SUBTITLE)
}

pub fn is_audio(path: &str) -> bool {
	ends_with(Path::new(path), AUDIO)
}

/// The title inside the file, or else the file's name without its ending.
pub fn shown_title(entry: &Entry) -> String {
	if !entry.title.is_empty() {
		return entry.title.clone();
	}
	Path::new(&entry.path)
		.file_stem()
		.map_or_else(String::new, |name| name.to_string_lossy().into_owned())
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

/// What is directly inside a folder: the paths of its folders and media files.
#[derive(Debug, Default, PartialEq)]
pub struct Folder {
	pub folders: Vec<String>,
	pub files: Vec<String>,
}

/// Changes when something is added to a folder, removed from it or renamed in it, and when
/// another disk is mounted there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stamp {
	disk: u64,
	number: u64,
	modified: (i64, i64),
	changed: (i64, i64),
}

/// `None` means that the folder isn't there.
pub fn stamp(folder: &str) -> Option<Stamp> {
	let facts = std::fs::metadata(folder).ok()?;
	Some(Stamp {
		disk: facts.dev(),
		number: facts.ino(),
		modified: (facts.mtime(), facts.mtime_nsec()),
		changed: (facts.ctime(), facts.ctime_nsec()),
	})
}

/// Looks into a folder, for the library. Both lists are in natural order.
pub fn list(folder: &str) -> std::io::Result<Folder> {
	let mut found = Folder::default();
	for entry in std::fs::read_dir(folder)?.flatten() {
		if entry.file_name().as_encoded_bytes().starts_with(b".") {
			continue;
		}
		let path = entry.path();
		let Some(text) = as_entry(&path).map(|entry| entry.path) else {
			continue;
		};
		if path.is_dir() {
			found.folders.push(text);
		} else if is_media(&path) && path.is_file() {
			found.files.push(text);
		}
	}
	found.folders.sort_by(|a, b| natural_order(a, b));
	found.files.sort_by(|a, b| natural_order(a, b));
	Ok(found)
}

/// A folder with its stamp, which was taken before it was read.
pub type Read = (String, Option<Stamp>, std::io::Result<Folder>);

/// Looks into a folder and all folders inside it.
pub fn list_all(folder: &str) -> Vec<Read> {
	let mut found = Vec::new();
	let mut folders = vec![folder.to_owned()];
	while let Some(folder) = folders.pop() {
		let stamp = stamp(&folder);
		let contents = list(&folder);
		if let Ok(contents) = &contents {
			// Links to folders are skipped, because they can lead in circles.
			let inside = contents.folders.iter();
			folders.extend(inside.filter(|path| !Path::new(path).is_symlink()).cloned());
		}
		found.push((folder, stamp, contents));
	}
	found
}

/// Whether a file is `place` itself, or somewhere inside it if that is a folder.
pub fn is_inside(file: &str, place: &str, place_is_file: bool) -> bool {
	if place_is_file {
		return file == place;
	}
	file.strip_prefix(place.trim_end_matches('/'))
		.is_some_and(|rest| rest.starts_with('/'))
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

/// The part of `ffprobe`'s answer that we use. It writes most numbers as text.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Probe {
	format: ProbeFormat,
	streams: Vec<ProbeStream>,
}
#[derive(Default, Deserialize)]
#[serde(default)]
struct ProbeFormat {
	duration: String,
	bit_rate: String,
	tags: HashMap<String, String>,
}
/// The video, or one of the sound or subtitle tracks.
#[derive(Default, Deserialize)]
#[serde(default)]
struct ProbeStream {
	codec_type: String,
	codec_name: String,
	width: i32,
	height: i32,
	sample_rate: String,
	/// Such as `30000/1001`.
	avg_frame_rate: String,
	tags: HashMap<String, String>,
	disposition: Disposition,
	side_data_list: Vec<SideData>,
}
#[derive(Default, Deserialize)]
#[serde(default)]
struct Disposition {
	/// 1 for a cover picture, which isn't a video.
	attached_pic: i32,
}
#[derive(Default, Deserialize)]
#[serde(default)]
struct SideData {
	/// In degrees. Phones store upright videos as turned ones.
	rotation: f64,
}

const PROBE_ENTRIES: &str = "format=duration,bit_rate:format_tags:stream=codec_type,codec_name,\
	width,height,sample_rate,avg_frame_rate:stream_tags:stream_disposition=attached_pic:\
	stream_side_data=rotation";

/// Reads the facts about a file with `ffprobe`, a part of FFmpeg. A file it
/// can't read gives an entry without them. The error means that `ffprobe`
/// itself can't be started.
pub fn probe(path: String) -> std::io::Result<Entry> {
	let output = Command::new("ffprobe")
		// Only look at the file itself, never at a web address named in it.
		.args(["-v", "error", "-protocol_whitelist", "file"])
		.args(["-show_entries", PROBE_ENTRIES, "-of", "json", "-i"])
		.arg(&path)
		.stdin(Stdio::null())
		.output()?;
	let probe = if output.status.success() {
		serde_json::from_slice(&output.stdout).unwrap_or_default()
	} else {
		Probe::default()
	};
	let mut entry = read_probe(path, &probe);
	if let (Some(info), Ok(file)) = (&mut entry.info, std::fs::metadata(&entry.path)) {
		info.size = file.len() as f64;
		info.modified = file
			.modified()
			.ok()
			.and_then(|time| time.duration_since(UNIX_EPOCH).ok())
			.map_or(0.0, |time| time.as_secs_f64());
	}
	Ok(entry)
}

fn read_probe(path: String, probe: &Probe) -> Entry {
	// Some kinds of files keep their tags in the sound track.
	let all_tags =
		|| std::iter::once(&probe.format.tags).chain(probe.streams.iter().map(|s| &s.tags));
	let tag = |name: &str| {
		all_tags()
			.flatten()
			.find(|(key, _)| key.eq_ignore_ascii_case(name))
			.map_or_else(String::new, |(_, value)| value.trim().to_owned())
	};
	// Tracks have titles of their own, such as "Commentary", so for a video only
	// the title of the whole file counts.
	let has_title =
		|tags: &HashMap<String, String>| tags.keys().any(|key| key.eq_ignore_ascii_case("title"));
	let title = if has_title(&probe.format.tags) || is_audio(&path) {
		tag("title")
	} else {
		String::new()
	};
	let stream = |kind: &str| {
		let mut streams = probe.streams.iter();
		streams.find(|s| s.codec_type == kind && s.disposition.attached_pic == 0)
	};
	let mut info = Info {
		bitrate: leading_number(&probe.format.bit_rate),
		track: leading_number(&tag("track")),
		disc: leading_number(&tag("disc")),
		year: leading_number(&tag("date")),
		genre: tag("genre"),
		album: tag("album"),
		artist: tag("artist"),
		album_artist: tag("album_artist"),
		composer: tag("composer"),
		lyricist: tag("lyricist"),
		..Info::EMPTY
	};
	if let Some(audio) = stream("audio") {
		info.audio_codec = format::details("", 0, 0, 0.0, &audio.codec_name);
		info.sample_rate = leading_number(&audio.sample_rate);
	}
	if let Some(video) = stream("video") {
		info.video_codec = format::details(&video.codec_name, 0, 0, 0.0, "");
		info.frame_rate = fraction(&video.avg_frame_rate);
		(info.width, info.height) = (video.width, video.height);
		if video
			.side_data_list
			.iter()
			.any(|data| data.rotation % 180.0 != 0.0)
		{
			std::mem::swap(&mut info.width, &mut info.height);
		}
	}
	Entry {
		path,
		title,
		duration: probe.format.duration.parse().unwrap_or(0.0),
		info: Some(Box::new(info)),
	}
}

/// The number that a text starts with: 3 for `3/12`, 2001 for `2001-05-02`.
fn leading_number(text: &str) -> f64 {
	let end = text
		.find(|c: char| !c.is_ascii_digit())
		.unwrap_or(text.len());
	text[..end].parse().unwrap_or(0.0)
}

/// `30000/1001` is 29.97. `0/0` means unknown.
fn fraction(text: &str) -> f64 {
	let (top, bottom) = text.split_once('/').unwrap_or((text, "1"));
	let bottom = leading_number(bottom);
	if bottom > 0.0 {
		leading_number(top) / bottom
	} else {
		0.0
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
	fn a_folder_lists_what_is_directly_inside() {
		let files = ["s 10/x.mkv", "s 2/y.mkv", "b.mkv", "a.txt", ".git/z.mkv"];
		let folder = folder_with("list", &files);
		let found = list(&text(&folder.0)).expect("the folder is readable");
		let path = |name: &str| text(&folder.0.join(name));
		assert_eq!(found.folders, [path("s 2"), path("s 10")]);
		assert_eq!(found.files, [path("b.mkv")]);
		assert!(list(&path("missing")).is_err());
	}

	#[test]
	fn lists_every_folder_but_no_circles() {
		let folder = folder_with("list-all", &["a/b/x.mkv", "c/y.mkv"]);
		std::os::unix::fs::symlink(&folder.0, folder.0.join("a/circle")).expect("links work");
		let mut found: Vec<_> = list_all(&text(&folder.0))
			.into_iter()
			.map(|(path, _, contents)| (path, contents.expect("it is readable").folders.len()))
			.collect();
		found.sort();
		let path = |name: &str| text(&folder.0.join(name));
		let expected = [
			(text(&folder.0), 2),
			(path("a"), 2),
			(path("a/b"), 0),
			(path("c"), 0),
		];
		assert_eq!(found, expected);
	}

	#[test]
	fn a_stamp_changes_with_the_folder() {
		let folder = folder_with("stamp", &["a/x.mkv", "b/x.mkv"]);
		let path = text(&folder.0.join("a"));
		let mut seen = vec![stamp(&path)];
		let mut look = |what: &str| {
			let now = stamp(&path);
			assert!(!seen.contains(&now), "{what} was not noticed");
			assert_eq!(stamp(&path), now, "nothing else happened");
			seen.push(now);
			// The clock of a disk moves in steps of a few milliseconds.
			std::thread::sleep(std::time::Duration::from_millis(20));
		};
		std::thread::sleep(std::time::Duration::from_millis(20));
		std::fs::write(folder.0.join("a/y.mkv"), "").expect("the folder is writable");
		look("a new file");
		std::fs::rename(folder.0.join("a/y.mkv"), folder.0.join("a/z.mkv")).expect("it is there");
		look("a new name");
		std::fs::remove_file(folder.0.join("a/z.mkv")).expect("it is there");
		look("a removed file");
		std::fs::remove_dir_all(folder.0.join("a")).expect("it is there");
		look("the missing folder");
		std::fs::rename(folder.0.join("b"), folder.0.join("a")).expect("it is there");
		look("another folder in its place");
	}

	#[test]
	fn knows_which_files_are_inside() {
		assert!(is_inside("/films/a/x.mkv", "/films", false));
		assert!(is_inside("/x.mkv", "/", false));
		assert!(!is_inside("/films 2/x.mkv", "/films", false));
		assert!(is_inside("/x.mkv", "/x.mkv", true));
		assert!(!is_inside("/x.mkv/y", "/x.mkv", true));
	}

	fn read(path: &str, json: &str) -> Entry {
		let probe = serde_json::from_str(json).expect("the test JSON is valid");
		read_probe(path.to_owned(), &probe)
	}

	#[test]
	fn reads_what_ffprobe_says_about_a_video() {
		let json = r#"{
			"streams": [
				{"codec_type": "video", "codec_name": "mjpeg", "disposition": {"attached_pic": 1}},
				{"codec_type": "video", "codec_name": "h264", "width": 1920, "height": 1080,
					"avg_frame_rate": "30000/1001", "side_data_list": [{"rotation": -90}]},
				{"codec_type": "audio", "codec_name": "aac", "sample_rate": "48000",
					"tags": {"title": "Commentary"}}
			],
			"format": {"duration": "12.500000", "bit_rate": "9000"}
		}"#;
		let entry = read("a.mkv", json);
		assert_eq!((entry.title.as_str(), entry.duration), ("", 12.5));
		let info = entry.info.expect("the file was read");
		assert_eq!((info.width, info.height), (1080, 1920), "it is turned");
		assert_eq!(info.video_codec, "H.264");
		assert_eq!((info.frame_rate * 100.0).round(), 2997.0);
		assert_eq!((info.sample_rate, info.bitrate), (48000.0, 9000.0));
	}

	#[test]
	fn reads_what_ffprobe_says_about_music() {
		let json = r#"{"streams": [{"codec_type": "audio", "tags": {"TITLE": "Song",
			"track": "3/12", "DATE": "2001-05-02", "ALBUM_ARTIST": "Band"}}]}"#;
		let entry = read("a.opus", json);
		assert_eq!(entry.title, "Song");
		let info = entry.info.expect("the file was read");
		assert_eq!((info.track, info.year), (3.0, 2001.0));
		assert_eq!(info.album_artist, "Band");
		assert_eq!(read("a.mkv", "{}").duration, 0.0);
	}

	#[test]
	fn fractions() {
		assert_eq!(fraction("25/1"), 25.0);
		assert_eq!(fraction("0/0"), 0.0);
		assert_eq!(fraction(""), 0.0);
	}
}
