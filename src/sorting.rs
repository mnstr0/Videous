// SPDX-FileCopyrightText: 2025 George Florea Bănuș <georgefb899@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later
// Follows Haruna's choices (src/Playlist/playlistsortproxymodel.cpp).

//! The facts about a file that a playlist can be sorted and grouped by.

use std::cmp::Ordering;
use std::path::Path;

use crate::format;
use crate::media::{self, Entry, Info, natural_order};

/// One fact, such as the size.
pub struct Field {
	/// The name used in `playlists.json` and by QML.
	pub id: &'static str,
	pub label: &'static str,
	/// Whether many files share the same value, so that grouping makes sense.
	pub groups: bool,
	value: fn(&Entry) -> Value,
	/// The heading of a group, if it isn't just the value.
	heading: Option<fn(&Entry) -> String>,
}

/// What a file has in one field.
#[derive(Debug, PartialEq)]
enum Value {
	Text(String),
	Number(f64),
	Unknown,
}

impl Value {
	fn text(text: &str) -> Self {
		if text.is_empty() {
			Self::Unknown
		} else {
			Self::Text(text.to_owned())
		}
	}

	/// 0 means that the number isn't known.
	fn number(number: f64) -> Self {
		if number > 0.0 {
			Self::Number(number)
		} else {
			Self::Unknown
		}
	}

	/// Files without a value come last, whatever the direction.
	fn compare(&self, other: &Self, descending: bool) -> Ordering {
		let order = match (self, other) {
			(Self::Unknown, Self::Unknown) => return Ordering::Equal,
			(Self::Unknown, _) => return Ordering::Greater,
			(_, Self::Unknown) => return Ordering::Less,
			(Self::Number(a), Self::Number(b)) => a.total_cmp(b),
			(Self::Text(a), Self::Text(b)) => natural_order(a, b),
			// One field gives only one kind of value, so this can't happen.
			_ => Ordering::Equal,
		};
		if descending { order.reverse() } else { order }
	}
}

const fn field(id: &'static str, label: &'static str, value: fn(&Entry) -> Value) -> Field {
	Field {
		id,
		label,
		groups: false,
		value,
		heading: None,
	}
}

const fn group(id: &'static str, label: &'static str, value: fn(&Entry) -> Value) -> Field {
	Field {
		groups: true,
		..field(id, label, value)
	}
}

/// Like `group`, for values that need more than themselves to make sense.
const fn group_as(
	id: &'static str,
	label: &'static str,
	value: fn(&Entry) -> Value,
	heading: fn(&Entry) -> String,
) -> Field {
	Field {
		heading: Some(heading),
		..group(id, label, value)
	}
}

pub const FIELDS: &[Field] = &[
	field("name", "File Name", |e| Value::text(file_name(&e.path))),
	field("title", "Title", |e| Value::text(&media::shown_title(e))),
	field("duration", "Length", |e| Value::number(e.duration)),
	field("date", "Date", |e| Value::number(info(e).modified)),
	field("size", "Size", |e| Value::number(info(e).size)),
	field("track", "Track Number", |e| Value::number(info(e).track)),
	field("sampleRate", "Sample Rate", |e| {
		Value::number(info(e).sample_rate)
	}),
	field("bitrate", "Bitrate", |e| Value::number(info(e).bitrate)),
	group("folder", "Folder", |e| Value::text(folder(&e.path))),
	group("type", "Type", |e| {
		Value::text(if media::is_audio(&e.path) {
			"Audio"
		} else {
			"Video"
		})
	}),
	group("extension", "File Ending", |e| {
		Value::text(&extension(&e.path))
	}),
	group_as(
		"disc",
		"Disc Number",
		|e| Value::number(info(e).disc),
		|e| format!("Disc {}", info(e).disc),
	),
	group_as(
		"year",
		"Year",
		|e| Value::number(info(e).year),
		|e| info(e).year.to_string(),
	),
	group("genre", "Genre", |e| Value::text(&info(e).genre)),
	group("album", "Album", |e| Value::text(&info(e).album)),
	group("artist", "Artist", |e| Value::text(&info(e).artist)),
	group("albumArtist", "Album Artist", |e| {
		Value::text(&info(e).album_artist)
	}),
	group("composer", "Composer", |e| Value::text(&info(e).composer)),
	group("lyricist", "Lyricist", |e| Value::text(&info(e).lyricist)),
	group("audioCodec", "Audio Codec", |e| {
		Value::text(&info(e).audio_codec)
	}),
	group("videoCodec", "Video Codec", |e| {
		Value::text(&info(e).video_codec)
	}),
	group_as(
		"frameRate",
		"Frame Rate",
		|e| Value::number(info(e).frame_rate),
		|e| format::details("", 0, 0, info(e).frame_rate, ""),
	),
	group("orientation", "Orientation", |e| {
		let Info { width, height, .. } = *info(e);
		Value::text(match width.cmp(&height) {
			_ if width == 0 => "",
			Ordering::Greater => "Landscape",
			Ordering::Less => "Portrait",
			Ordering::Equal => "Square",
		})
	}),
	group_as(
		"resolution",
		"Resolution",
		// By height first, then by width.
		|e| Value::number(f64::from(info(e).height) * 1e6 + f64::from(info(e).width)),
		|e| format::details("", info(e).width, info(e).height, 0.0, ""),
	),
];

/// The facts read from inside the file, or empty ones if it wasn't read yet.
fn info(entry: &Entry) -> &Info {
	static EMPTY: Info = Info::EMPTY;
	entry.info.as_deref().unwrap_or(&EMPTY)
}

fn file_name(path: &str) -> &str {
	path.rsplit('/').next().unwrap_or(path)
}

fn folder(path: &str) -> &str {
	path.rsplit_once('/').map_or("", |(folder, _)| folder)
}

fn extension(path: &str) -> String {
	Path::new(path)
		.extension()
		.map_or_else(String::new, |ending| {
			ending.to_string_lossy().to_uppercase()
		})
}

/// A field and a direction, written as `size` or, for descending, `-size`.
#[derive(Clone, Copy)]
pub struct Rule {
	field: &'static Field,
	descending: bool,
}

impl Rule {
	/// Unknown names, maybe from a newer version, give `None`.
	pub fn read(text: &str) -> Option<Self> {
		let id = text.strip_prefix('-').unwrap_or(text);
		Some(Self {
			field: FIELDS.iter().find(|field| field.id == id)?,
			descending: text.starts_with('-'),
		})
	}

	pub fn write(&self) -> String {
		format!(
			"{}{}",
			if self.descending { "-" } else { "" },
			self.field.id
		)
	}

	/// Whether the file has to be read for this. The other facts are in the
	/// playlist file already, or are part of the path.
	pub fn needs_info(&self) -> bool {
		!["name", "title", "duration", "folder", "type", "extension"].contains(&self.field.id)
	}
}

/// The order that some entries would have. Entries that are equal in every
/// rule stay in the order they came in.
pub fn sorted(entries: &[&Entry], rules: &[Rule]) -> Vec<usize> {
	let values: Vec<Vec<Value>> = entries
		.iter()
		.map(|entry| rules.iter().map(|rule| (rule.field.value)(entry)).collect())
		.collect();
	let mut order: Vec<usize> = (0..entries.len()).collect();
	order.sort_by(|a, b| {
		let pairs = values[*a].iter().zip(&values[*b]);
		rules
			.iter()
			.zip(pairs)
			.map(|(rule, (a, b))| a.compare(b, rule.descending))
			.find(|order| order.is_ne())
			.unwrap_or(Ordering::Equal)
	});
	order
}

/// The heading above an entry, such as `Some Artist · Some Album`.
pub fn heading(entry: &Entry, groups: &[Rule]) -> String {
	let parts: Vec<String> = groups
		.iter()
		.map(|rule| {
			let field = rule.field;
			match ((field.value)(entry), field.heading) {
				(Value::Unknown, _) => format!("Unknown {}", field.label),
				(_, Some(heading)) => heading(entry),
				(Value::Text(text), None) => text,
				(Value::Number(number), None) => number.to_string(),
			}
		})
		.collect();
	parts.join(" · ")
}

#[cfg(test)]
mod tests {
	use super::*;
	use std::collections::HashSet;

	fn entry(path: &str, info: Info) -> Entry {
		Entry {
			info: Some(Box::new(info)),
			..Entry::new(path.to_owned())
		}
	}

	fn rules(text: &str) -> Vec<Rule> {
		text.split_whitespace().filter_map(Rule::read).collect()
	}

	fn sort(entries: &[Entry], by: &str) -> Vec<usize> {
		sorted(&entries.iter().collect::<Vec<_>>(), &rules(by))
	}

	#[test]
	fn field_names_are_used_once() {
		let ids: HashSet<&str> = FIELDS.iter().map(|field| field.id).collect();
		assert_eq!(ids.len(), FIELDS.len());
	}

	#[test]
	fn sorts_by_several_rules() {
		let song = |path, album: &str, track| {
			let info = Info {
				album: album.to_owned(),
				track,
				..Info::EMPTY
			};
			entry(path, info)
		};
		let songs = [
			song("/a", "Zoo", 2.0),
			song("/b", "", 1.0),
			song("/c", "Zoo", 10.0),
			song("/d", "art", 3.0),
		];
		assert_eq!(sort(&songs, "album track"), [3, 0, 2, 1]);
		assert_eq!(sort(&songs, "album -track"), [3, 2, 0, 1]);
		assert_eq!(
			sort(&songs, "-album track"),
			[0, 2, 3, 1],
			"unknown is last"
		);
		assert_eq!(sort(&songs, ""), [0, 1, 2, 3]);
	}

	#[test]
	fn names_sort_naturally() {
		let files = ["/x/E10.mkv", "/y/E2.mkv"].map(|path| entry(path, Info::EMPTY));
		assert_eq!(sort(&files, "name"), [1, 0]);
		assert_eq!(sort(&files, "folder"), [0, 1]);
	}

	#[test]
	fn headings() {
		let info = Info {
			width: 1920,
			height: 1080,
			year: 1999.0,
			disc: 2.0,
			..Info::EMPTY
		};
		let film = entry("/films/a.mkv", info);
		let shown = |groups| heading(&film, &rules(groups));
		assert_eq!(shown("folder"), "/films");
		assert_eq!(shown("year disc"), "1999 · Disc 2");
		assert_eq!(shown("resolution orientation"), "1920×1080 · Landscape");
		assert_eq!(shown("genre type"), "Unknown Genre · Video");
		assert_eq!(shown("extension"), "MKV");
	}

	#[test]
	fn rules_survive_as_text() {
		let written: Vec<String> = rules("-size nonsense name")
			.iter()
			.map(Rule::write)
			.collect();
		assert_eq!(written, ["-size", "name"]);
	}
}
