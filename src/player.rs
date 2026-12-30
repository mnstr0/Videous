// SPDX-FileCopyrightText: 2020 George Florea Bănuș <georgefb899@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later
// Adapted from Haruna (src/qml/MpvVideo.qml and src/mpv/mpvitem.cpp).

//! The open file: mpv's values by name, and the commands the rest of the app uses.

use std::collections::HashMap;
use std::path::PathBuf;

use serde_json::Value;

use crate::languages;
use crate::settings::{Settings, hwdec};
use crate::store;
use crate::video::mpv::Mpv;

/// The mpv values we are told about (see "Properties" in mpv's manual).
pub const OBSERVED: &[&str] = &[
	"idle-active",
	"media-title",
	"time-pos",
	"duration",
	"pause",
	"eof-reached",
	"hwdec-current",
	"width",
	"height",
	"container-fps",
	"current-tracks/video/codec",
	"current-tracks/audio/codec",
	"audio-params/samplerate",
	"audio-params/hr-channels",
	"audio-params/channel-count",
	"audio-params/format",
	"audio-out-params",
	"current-ao",
	"track-list",
	"sub-delay",
	"speed",
	"video-params",
	"vo-configured",
];

/// These mark mpv's answers to our commands.
pub const SCREENSHOT: u64 = 1;
pub const SUBTITLE: u64 = 2;
pub const DECODER: u64 = 3;
pub const TARGET: u64 = 4;

/// Options that never change.
const FIXED_OPTIONS: &[(&str, &str)] = &[
	// Draw inside our window instead of opening one.
	("vo", "libmpv"),
	("idle", "yes"),
	// Stay on the last frame at the end instead of closing the file.
	("keep-open", "always"),
	("audio-client-name", "videous"),
	// Without this, a file with only sound ends when its sound card is in use.
	("audio-fallback-to-null", "yes"),
	("sub-auto", "fuzzy"),
	("screenshot-template", "%F-%04n"),
];

/// The options that follow from the user's settings.
fn options(settings: &Settings) -> Vec<(&'static str, String)> {
	let repeat = if settings.repeat == "one" {
		"inf"
	} else {
		"no"
	};
	let muted = if settings.muted { "yes" } else { "no" };
	vec![
		("hwdec", hwdec(&settings.hardware_decoding).to_owned()),
		("volume", settings.volume.to_string()),
		("mute", muted.to_owned()),
		("loop-file", repeat.to_owned()),
		("alang", settings.audio_language.clone()),
		("slang", settings.subtitle_language.clone()),
		("sub-file-paths", settings.subtitle_folders.join(":")),
		("sub-font", settings.subtitle_font.clone()),
		("sub-font-size", settings.subtitle_size.to_string()),
		("sub-color", settings.subtitle_color.clone()),
		("sub-outline-color", settings.subtitle_border_color.clone()),
		(
			"sub-outline-size",
			settings.subtitle_border_size.to_string(),
		),
		("screenshot-format", settings.screenshot_format.clone()),
		("screenshot-dir", screenshot_folder(settings)),
	]
}

fn screenshot_folder(settings: &Settings) -> String {
	if !settings.screenshot_folder.is_empty() {
		return settings.screenshot_folder.clone();
	}
	let home = std::env::var_os("HOME")
		.map(PathBuf::from)
		.unwrap_or_default();
	let folders = store::config_dir()
		.and_then(|folder| std::fs::read_to_string(folder.join("user-dirs.dirs")).ok())
		.unwrap_or_default();
	pictures_in(&folders, &home.to_string_lossy())
		.unwrap_or_else(|| home.join("Pictures").to_string_lossy().into_owned())
}

/// Finds `XDG_PICTURES_DIR="$HOME/Pictures"` in the desktop's list of folders.
fn pictures_in(folders: &str, home: &str) -> Option<String> {
	let folder = folders
		.lines()
		.find_map(|line| line.trim().strip_prefix("XDG_PICTURES_DIR="))?
		.trim_matches('"')
		.replace("$HOME", home);
	folder.starts_with('/').then_some(folder)
}

/// A video, audio or subtitle track of the file.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Track {
	pub id: i64,
	kind: String,
	pub selected: bool,
	language: String,
	title: String,
	codec: String,
	dolby_vision: i64,
	/// A cover picture or a photo.
	still: bool,
}

impl Track {
	/// Reads an entry of mpv's `track-list`.
	fn read(value: &Value) -> Self {
		let text = |key: &str| value[key].as_str().unwrap_or_default().to_owned();
		Self {
			id: value["id"].as_i64().unwrap_or(0),
			kind: text("type"),
			selected: value["selected"].as_bool().unwrap_or(false),
			language: text("lang"),
			title: text("title"),
			codec: text("codec"),
			dolby_vision: value["dolby-vision-profile"].as_i64().unwrap_or(0),
			still: ["image", "albumart"]
				.iter()
				.any(|key| value[*key].as_bool() == Some(true)),
		}
	}

	/// "2. English · Commentary · AC3"
	pub fn label(&self) -> String {
		let mut parts = Vec::new();
		if !self.language.is_empty() {
			parts.push(languages::name(&self.language).to_owned());
		}
		if !self.title.is_empty() {
			parts.push(self.title.clone());
		}
		if !self.codec.is_empty() && self.kind == "audio" {
			parts.push(self.codec.to_uppercase());
		}
		if parts.is_empty() {
			parts.push("Unnamed".to_owned());
		}
		format!("{}. {}", self.id, parts.join(" · "))
	}
}

fn track_name(tracks: &[&Track], id: i64) -> String {
	tracks
		.iter()
		.find(|track| track.id == id)
		.map_or_else(|| "Off".to_owned(), |track| track.label())
}

/// The number after `id` in a list, or the one before. It goes round at the ends.
fn neighbor(ids: &[i64], id: i64, forward: bool) -> i64 {
	let place = ids.iter().position(|other| *other == id).unwrap_or(0);
	let step = if forward { 1 } else { ids.len() - 1 };
	ids[(place + step) % ids.len()]
}

/// What a new value means for the rest of the app.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
	/// Only the time moved on.
	Position,
	/// The file has played to its end.
	Ended,
	/// Something shown in the window.
	Shown,
}

pub struct Player {
	mpv: Mpv,
	/// What mpv was last told, so only changes are sent.
	sent: HashMap<&'static str, String>,
	pub idle: bool,
	pub media_title: String,
	pub position: f64,
	pub duration: f64,
	pub paused: bool,
	pub at_end: bool,
	/// The hardware decoder in use, or `no`.
	pub decoder: String,
	pub width: i32,
	pub height: i32,
	pub frame_rate: f64,
	/// The width of the picture divided by its height, as it is shown. 0 without video.
	pub aspect: f64,
	pub video_codec: String,
	pub audio_codec: String,
	pub sample_rate: i32,
	/// Such as `stereo` or `5.1`.
	pub channels: String,
	pub channel_count: i32,
	/// mpv's name for the kind of samples, such as `s32` or `floatp`.
	pub sample_format: String,
	/// Where the sound goes: `pipewire`, `alsa`, `null`, or empty for nowhere.
	pub output: String,
	/// Set while the volume bar moves the sound card's own volume: the percent that mpv has to
	/// do on top of that.
	pub rest_of_volume: Option<f64>,
	pub speed: f64,
	subtitle_delay: f64,
	/// The curve that turns the file's numbers into light, such as `pq`.
	gamma: String,
	tracks: Vec<Track>,
	/// The open file, or empty.
	pub path: String,
	pub failed: bool,
	/// Carry on once mpv has left the end of the file.
	replaying: bool,
	/// The subtitles that were on before they were turned off in this file.
	last_subtitle: i64,
}

impl Player {
	pub fn new(settings: &Settings) -> Result<Self, String> {
		let sent = options(settings);
		let mut start: Vec<(&str, &str)> = FIXED_OPTIONS.to_vec();
		start.extend(sent.iter().map(|(name, value)| (*name, value.as_str())));
		// Lets tests of the whole window look at mpv's values (see "JSON IPC" in its manual).
		let socket = std::env::var("VIDEOUS_MPV_SOCKET").unwrap_or_default();
		if cfg!(debug_assertions) && !socket.is_empty() {
			start.push(("input-ipc-server", &socket));
		}
		Ok(Self {
			mpv: Mpv::new(&start)?,
			sent: sent.into_iter().collect(),
			idle: true,
			media_title: String::new(),
			position: 0.0,
			duration: 0.0,
			paused: false,
			at_end: false,
			decoder: String::new(),
			width: 0,
			height: 0,
			frame_rate: 0.0,
			aspect: 0.0,
			video_codec: String::new(),
			audio_codec: String::new(),
			sample_rate: 0,
			channels: String::new(),
			channel_count: 0,
			sample_format: String::new(),
			output: String::new(),
			rest_of_volume: None,
			speed: 1.0,
			subtitle_delay: 0.0,
			gamma: String::new(),
			tracks: Vec::new(),
			path: String::new(),
			failed: false,
			replaying: false,
			last_subtitle: 0,
		})
	}

	pub fn mpv(&self) -> &Mpv {
		&self.mpv
	}

	/// Tells mpv about changed settings.
	pub fn follow_settings(&mut self, settings: &Settings) {
		for (name, mut value) in options(settings) {
			if name == "volume"
				&& let Some(rest) = self.rest_of_volume
			{
				value = rest.to_string();
			}
			if self.sent.get(name) != Some(&value) {
				self.mpv.set(name, &value);
				self.sent.insert(name, value);
			}
		}
	}

	/// Takes in a new value from mpv.
	pub fn update(&mut self, name: &str, value: &Value) -> Change {
		let text = || value.as_str().unwrap_or_default().to_owned();
		let number = || value.as_f64().unwrap_or(0.0);
		// `as` is safe for sizes: it stops at the largest number.
		let size = || value.as_i64().unwrap_or(0) as i32;
		let flag = |usual| value.as_bool().unwrap_or(usual);
		match name {
			"idle-active" => self.idle = flag(true),
			"media-title" => self.media_title = text(),
			"time-pos" => {
				self.position = number();
				return Change::Position;
			}
			"duration" => self.duration = number(),
			"pause" => self.paused = flag(false),
			"eof-reached" => {
				let was_at_end = std::mem::replace(&mut self.at_end, flag(false));
				if self.at_end && !was_at_end {
					return Change::Ended;
				}
				if !self.at_end && self.replaying {
					self.replaying = false;
					self.set_paused(false);
				}
			}
			"hwdec-current" => self.decoder = text(),
			"width" => self.width = size(),
			"height" => self.height = size(),
			"container-fps" => self.frame_rate = number(),
			"current-tracks/video/codec" => self.video_codec = text(),
			"current-tracks/audio/codec" => self.audio_codec = text(),
			"audio-params/samplerate" => self.sample_rate = size(),
			"audio-params/hr-channels" => self.channels = text(),
			"audio-params/channel-count" => self.channel_count = size(),
			"audio-params/format" => self.sample_format = text(),
			"current-ao" => self.output = text(),
			"track-list" => {
				let tracks = value.as_array().map(Vec::as_slice).unwrap_or_default();
				self.tracks = tracks.iter().map(Track::read).collect();
			}
			"sub-delay" => self.subtitle_delay = number(),
			"speed" => self.speed = value.as_f64().unwrap_or(1.0),
			"video-params" => {
				self.gamma = value["gamma"].as_str().unwrap_or_default().to_owned();
				let aspect = value["aspect"].as_f64().unwrap_or(0.0);
				// Phones store upright videos on their side.
				let turned = value["rotate"].as_i64().unwrap_or(0) % 180 == 90;
				self.aspect = if turned && aspect > 0.0 {
					1.0 / aspect
				} else {
					aspect
				};
			}
			_ => {}
		}
		Change::Shown
	}

	pub fn has_file(&self) -> bool {
		!self.idle
	}

	pub fn playing(&self) -> bool {
		self.has_file() && !self.paused
	}

	/// "HDR10", "HLG", "Dolby Vision 8", or empty for normal video.
	pub fn hdr_kind(&self) -> String {
		let kind = match self.gamma.as_str() {
			"pq" => "HDR10",
			"hlg" => "HLG",
			_ => return String::new(),
		};
		self.tracks
			.iter()
			.find(|track| track.kind == "video" && track.selected && track.dolby_vision > 0)
			.map_or_else(
				|| kind.to_owned(),
				|track| format!("Dolby Vision {}", track.dolby_vision),
			)
	}

	fn tracks_of(&self, kind: &str) -> Vec<&Track> {
		self.tracks.iter().filter(|t| t.kind == kind).collect()
	}

	pub fn audio_tracks(&self) -> Vec<&Track> {
		self.tracks_of("audio")
	}

	pub fn subtitle_tracks(&self) -> Vec<&Track> {
		self.tracks_of("sub")
	}

	/// Not true for music with a cover picture.
	pub fn has_moving_picture(&self) -> bool {
		self.tracks_of("video")
			.iter()
			.any(|track| track.selected && !track.still)
	}

	/// Whether a sound track of the file is on.
	pub fn has_sound(&self) -> bool {
		Self::selected(&self.audio_tracks()) > 0
	}

	/// The number of the track in use, or 0 for none.
	fn selected(tracks: &[&Track]) -> i64 {
		tracks.iter().find(|t| t.selected).map_or(0, |t| t.id)
	}

	/// Plays a file from `start`, in seconds.
	pub fn open(&mut self, path: &str, start: f64, subtitles: bool) {
		self.failed = false;
		self.replaying = false;
		path.clone_into(&mut self.path);
		// Tracks and timing chosen for the last file say nothing about this one.
		self.last_subtitle = 0;
		// "pause=no" has to be sent along with the file. Sent on its own at the end of the last
		// file, mpv may pause again before it gets to this one.
		let subtitles = if subtitles { "auto" } else { "no" };
		let options = format!("aid=auto,sub-delay=0,pause=no,start={start},sid={subtitles}");
		self.mpv
			.command(&["loadfile", path, "replace", "-1", &options]);
	}

	pub fn set_paused(&self, paused: bool) {
		self.mpv.set("pause", if paused { "yes" } else { "no" });
	}

	pub fn play_pause(&mut self) {
		if self.at_end {
			// Play again from the start. At the end mpv keeps itself paused, so carry on only
			// once it has left the end.
			self.replaying = true;
			self.seek_to(0.0);
		} else {
			self.set_paused(!self.paused);
		}
	}

	/// Sends the sound somewhere else, such as `alsa/hw:CARD=USB,DEV=0` or `auto`.
	pub fn set_device(&self, device: &str) {
		self.mpv.set("audio-device", device);
	}

	pub fn stop(&self) {
		self.mpv.command(&["stop"]);
	}

	pub fn seek_to(&self, seconds: f64) {
		self.mpv
			.command(&["seek", &seconds.to_string(), "absolute"]);
	}

	pub fn seek_exactly(&self, seconds: f64) {
		self.mpv
			.command(&["seek", &seconds.to_string(), "absolute+exact"]);
	}

	pub fn seek_by(&self, seconds: f64) {
		self.mpv
			.command(&["seek", &seconds.to_string(), "relative+exact"]);
	}

	pub fn step_frame(&self, forward: bool) {
		self.mpv.command(&[if forward {
			"frame-step"
		} else {
			"frame-back-step"
		}]);
	}

	/// mpv answers with `SCREENSHOT`.
	pub fn screenshot(&self) {
		self.mpv.ask(SCREENSHOT, &["screenshot"]);
	}

	/// Loads a subtitle file and shows it. mpv answers with `SUBTITLE`.
	pub fn add_subtitle(&self, path: &str) {
		self.mpv.ask(SUBTITLE, &["sub-add", path, "select"]);
	}

	/// When the decoder changes during a video, mpv doesn't always say so.
	pub fn ask_for_decoder(&self) {
		if self.has_file() && !self.video_codec.is_empty() {
			self.mpv.get(DECODER, "hwdec-current");
		}
	}

	/// Makes mpv draw for an HDR screen this bright, or normally. It answers with `TARGET`.
	pub fn set_target(&self, peak: Option<u32>) {
		let (curve, colors, peak) = match peak {
			Some(peak) => ("pq", "bt.2020", peak.to_string()),
			None => ("auto", "auto", "auto".to_owned()),
		};
		self.mpv.set("target-trc", curve);
		self.mpv.set("target-prim", colors);
		self.mpv.set_and_reply(TARGET, "target-peak", &peak);
	}

	// The rest gives the text to show.

	/// Changes the speed, in steps of 0.01 so that 0.1 ten times is exactly 1.
	pub fn change_speed(&self, speed: f64) -> String {
		let speed = (speed.clamp(0.1, 4.0) * 100.0).round() / 100.0;
		self.mpv.set("speed", &speed.to_string());
		format!("Speed {speed:.2}×")
	}

	pub fn change_subtitle_delay(&self, seconds: f64) -> String {
		let delay = ((self.subtitle_delay + seconds) * 10.0).round() / 10.0;
		self.mpv.set("sub-delay", &delay.to_string());
		let direction = if delay < 0.0 { "earlier" } else { "later" };
		format!("Subtitles {:.1} s {direction}", delay.abs())
	}

	pub fn set_audio_track(&self, id: i64) -> String {
		self.set_track("aid", id);
		format!("Audio: {}", track_name(&self.audio_tracks(), id))
	}

	/// 0 turns them off.
	pub fn set_subtitle_track(&mut self, id: i64) -> String {
		if id == 0 {
			self.last_subtitle = Self::selected(&self.subtitle_tracks());
		}
		self.set_track("sid", id);
		format!("Subtitles: {}", track_name(&self.subtitle_tracks(), id))
	}

	fn set_track(&self, property: &str, id: i64) {
		if id > 0 {
			self.mpv.set(property, &id.to_string());
		} else {
			self.mpv.set(property, "no");
		}
	}

	pub fn change_audio_track(&self, forward: bool) -> String {
		let tracks = self.audio_tracks();
		if tracks.is_empty() {
			return "This file has no sound".to_owned();
		}
		let ids: Vec<i64> = tracks.iter().map(|track| track.id).collect();
		self.set_audio_track(neighbor(&ids, Self::selected(&tracks), forward))
	}

	/// "Off" is one of the choices.
	pub fn change_subtitle_track(&mut self, forward: bool) -> String {
		let tracks = self.subtitle_tracks();
		if tracks.is_empty() {
			return "This file has no subtitles".to_owned();
		}
		let ids: Vec<i64> = std::iter::once(0)
			.chain(tracks.iter().map(|track| track.id))
			.collect();
		let next = neighbor(&ids, Self::selected(&tracks), forward);
		self.set_subtitle_track(next)
	}

	/// Shows or hides subtitles. Also counts for the files after this one.
	pub fn toggle_subtitles(&mut self, settings: &mut Settings) -> String {
		let tracks = self.subtitle_tracks();
		let first = tracks.first().map(|track| track.id);
		let selected = Self::selected(&tracks);
		let Some(first) = first.filter(|_| self.has_file()) else {
			settings.show_subtitles = !settings.show_subtitles;
			let state = if settings.show_subtitles { "on" } else { "off" };
			return format!("Subtitles {state}");
		};
		settings.show_subtitles = selected == 0;
		if selected != 0 {
			self.set_subtitle_track(0)
		} else if self.last_subtitle > 0 {
			self.set_subtitle_track(self.last_subtitle)
		} else {
			self.set_subtitle_track(first)
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use serde_json::json;

	#[test]
	fn tracks_have_readable_names() {
		let full = json!({"id": 2, "type": "audio", "lang": "eng", "title": "Commentary",
			"codec": "ac3", "selected": true});
		assert_eq!(Track::read(&full).label(), "2. English · Commentary · AC3");
		let bare = json!({"id": 1, "type": "sub", "codec": "subrip"});
		assert_eq!(Track::read(&bare).label(), "1. Unnamed");
	}

	#[test]
	fn track_changes_go_round() {
		assert_eq!(neighbor(&[0, 1, 2], 2, true), 0);
		assert_eq!(neighbor(&[0, 1, 2], 0, false), 2);
		assert_eq!(neighbor(&[1], 1, true), 1);
	}

	#[test]
	fn finds_the_pictures_folder() {
		let folders =
			"# comment\nXDG_MUSIC_DIR=\"$HOME/Music\"\nXDG_PICTURES_DIR=\"$HOME/Bilder\"\n";
		assert_eq!(
			pictures_in(folders, "/home/a").as_deref(),
			Some("/home/a/Bilder")
		);
		assert_eq!(pictures_in("", "/home/a"), None);
	}

	#[test]
	fn hdr_is_named_after_its_kind() {
		let mut player = Player::new(&Settings::usual()).expect("mpv starts");
		assert_eq!(player.hdr_kind(), "");
		player.update("video-params", &json!({"gamma": "hlg"}));
		assert_eq!(player.hdr_kind(), "HLG");
		player.update("video-params", &json!({"gamma": "pq"}));
		assert_eq!(player.hdr_kind(), "HDR10");
		let track =
			json!([{"id": 1, "type": "video", "selected": true, "dolby-vision-profile": 8}]);
		player.update("track-list", &track);
		assert_eq!(player.hdr_kind(), "Dolby Vision 8");
	}

	#[test]
	fn the_end_is_reported_once() {
		let mut player = Player::new(&Settings::usual()).expect("mpv starts");
		assert_eq!(player.update("eof-reached", &json!(true)), Change::Ended);
		assert_eq!(player.update("eof-reached", &json!(true)), Change::Shown);
		assert_eq!(player.update("eof-reached", &json!(null)), Change::Shown);
	}
}
