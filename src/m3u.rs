// SPDX-FileCopyrightText: 2026 George Florea Bănuș <georgefb899@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later
// Adapted from Haruna (src/Playlist/m3uparser.cpp).

//! Reads and writes M3U playlist files: plain text with one path per line.
//! A line `#EXTINF:length,title` may stand before each path.

use std::path::Path;

use crate::media::Entry;

/// Reads a playlist that lies in `folder`. Web addresses are left out.
pub fn parse(text: &str, folder: &Path) -> Vec<Entry> {
	let mut entries = Vec::new();
	let mut info = Entry::default();
	for line in text.trim_start_matches('\u{feff}').lines() {
		if let Some(details) = line.strip_prefix("#EXTINF:") {
			info = read_info(details);
		} else if !line.starts_with('#') && !line.trim().is_empty() {
			let info = std::mem::take(&mut info);
			entries.extend(full_path(line, folder).map(|path| Entry { path, ..info }));
		}
	}
	entries
}

/// Reads `123,A Title`. Some programs put more words after the length.
fn read_info(details: &str) -> Entry {
	let (length, title) = details.split_once(',').unwrap_or((details, ""));
	let seconds = length.split_whitespace().next();
	let duration: f64 = seconds.and_then(|text| text.parse().ok()).unwrap_or(0.0);
	Entry {
		path: String::new(),
		title: title.trim().to_owned(),
		// Unknown lengths are usually written as -1.
		duration: if duration.is_finite() {
			duration.max(0.0)
		} else {
			0.0
		},
		info: None,
	}
}

fn full_path(line: &str, folder: &Path) -> Option<String> {
	if line.starts_with("file://") {
		return path_from_url(line);
	}
	if line.contains("://") {
		return None;
	}
	// Joining a path that is already full gives that path.
	folder.join(line).into_os_string().into_string().ok()
}

/// Turns `file:///a%20film.mkv` into `/a film.mkv`.
pub fn path_from_url(url: &str) -> Option<String> {
	let path = url.strip_prefix("file://")?;
	// Skip the computer's name, which is nearly always empty.
	let mut rest = &path.as_bytes()[path.find('/')?..];
	let mut bytes = Vec::with_capacity(rest.len());
	while let Some((&first, after)) = rest.split_first() {
		let code = (first == b'%')
			.then(|| after.get(..2))
			.flatten()
			.and_then(|digits| std::str::from_utf8(digits).ok())
			.and_then(|digits| u8::from_str_radix(digits, 16).ok());
		bytes.push(code.unwrap_or(first));
		rest = if code.is_some() { &after[2..] } else { after };
	}
	String::from_utf8(bytes).ok()
}

/// Dropped files arrive as `file://` addresses, others as plain paths.
pub fn plain_paths(paths: Vec<String>) -> Vec<String> {
	paths
		.into_iter()
		.filter_map(|path| {
			if path.starts_with('/') {
				Some(path)
			} else {
				path_from_url(&path)
			}
		})
		.collect()
}

/// The text of a playlist file.
pub fn write<'a>(entries: impl Iterator<Item = &'a Entry>) -> String {
	let mut text = "#EXTM3U\n".to_owned();
	for entry in entries {
		if entry.duration > 0.0 || !entry.title.is_empty() {
			let length = if entry.duration > 0.0 {
				entry.duration.round()
			} else {
				-1.0
			};
			let title = entry.title.replace(['\n', '\r'], " ");
			text += &format!("#EXTINF:{length},{title}\n");
		}
		text += &entry.path;
		text.push('\n');
	}
	text
}

#[cfg(test)]
mod tests {
	use super::*;

	fn entry(path: &str, title: &str, duration: f64) -> Entry {
		Entry {
			path: path.to_owned(),
			title: title.to_owned(),
			duration,
			info: None,
		}
	}

	#[test]
	fn reads_what_it_writes() {
		let entries = [
			entry("/films/a b.mkv", "One, Two", 61.0),
			entry("/films/#1.mkv", "", 0.0),
			entry("/films/c.mkv", "Only a title", 0.0),
		];
		let text = write(entries.iter());
		assert_eq!(parse(&text, Path::new("/")), entries);
	}

	#[test]
	fn reads_files_from_other_programs() {
		let text = "\u{feff}#EXTM3U\r\n#EXTINF:-1 id=\"x\",Title\r\nb.mkv\r\n\r\n\
			#EXTVLCOPT:x\nfile:///c%20d%.mkv\nhttps://example.com/e.mkv\n";
		assert_eq!(
			parse(text, Path::new("/films")),
			[
				entry("/films/b.mkv", "Title", 0.0),
				entry("/c d%.mkv", "", 0.0)
			]
		);
	}

	#[test]
	fn details_belong_to_one_file_only() {
		let text = "#EXTINF:5,Web\nhttp://example.com/a\nb.mkv\n";
		assert_eq!(parse(text, Path::new("/")), [entry("/b.mkv", "", 0.0)]);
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
