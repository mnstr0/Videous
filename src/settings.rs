// SPDX-License-Identifier: GPL-3.0-or-later

//! Everything the user can change, kept in `~/.config/videous/settings.json`.
//!
//! The app saves them a moment after a change (see `AppState::tick`).

use serde::{Deserialize, Serialize};

use crate::store;

const FILE: &str = "settings.json";

/// Settings missing from the file get their usual value, and unknown ones are
/// ignored, so files from older and newer versions both work.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default = "Settings::usual")]
pub struct Settings {
	// Appearance
	/// Square corners, pixel icons and fixed-width text.
	pub retro: bool,
	/// The retro look's one color. Empty means: use the theme's colors.
	pub ink: String,
	pub theme: String,
	// General
	pub show_toolbar: bool,
	pub remember_window: bool,
	pub window_width: i32,
	pub window_height: i32,
	pub window_maximized: bool,
	/// Start in full screen when a file is given.
	pub start_fullscreen: bool,
	/// How many files the "Open Recent" menu lists.
	pub recent_files: i32,
	/// Short messages over the video, such as the new volume.
	pub show_messages: bool,
	pub message_size: i32,
	/// Empty means the Pictures folder.
	pub screenshot_folder: String,
	pub screenshot_format: String,
	// Playback
	/// Which part of the graphics card decodes video. See `hwdec`.
	pub hardware_decoding: String,
	/// Show HDR video in full brightness if the screen is in HDR mode.
	pub hdr: bool,
	/// Seek steps in seconds.
	pub small_step: i32,
	pub medium_step: i32,
	pub big_step: i32,
	pub resume_position: bool,
	pub pause_when_hidden: bool,
	/// Show a small picture of the video above the seek bar.
	pub show_preview: bool,
	pub preview_width: i32,
	// Library
	pub show_library: bool,
	/// The folders that the library panel shows.
	pub library_folders: Vec<String>,
	/// How much of the height the library gets while the playlist is below it, in percent.
	pub library_share: i32,
	// Playlist
	pub show_playlist: bool,
	pub show_now_playing: bool,
	/// `left` or `right`. The Now Playing panel is on the other side.
	pub playlist_side: String,
	pub playlist_width: i32,
	/// In full screen, show the playlist or Now Playing when the mouse is at its edge.
	pub playlist_on_hover: bool,
	/// What happens when a file ends: `off` plays on to the last file, `all`
	/// starts over after it, `one` repeats the file, `stop` stops at once.
	pub repeat: String,
	pub shuffle: bool,
	/// Opening a file also lists the other files of its folder.
	pub load_siblings: bool,
	// Audio
	pub volume: f64,
	pub muted: bool,
	pub volume_step: i32,
	/// Play straight to `sound_card` through ALSA, without PipeWire.
	pub exclusive: bool,
	/// Such as `USB` (see `Card::selector`). Empty means the likely one.
	pub sound_card: String,
	/// Preferred languages such as `en,ja`. Empty means the file decides.
	pub audio_language: String,
	// Subtitles
	/// Turn subtitles on when a file has them.
	pub show_subtitles: bool,
	pub subtitle_language: String,
	/// Searched besides the video's own folder.
	pub subtitle_folders: Vec<String>,
	pub subtitle_font: String,
	pub subtitle_size: i32,
	pub subtitle_color: String,
	pub subtitle_border_color: String,
	pub subtitle_border_size: f64,
}

impl Settings {
	/// Reads the file.
	pub fn load() -> Self {
		store::load(FILE).unwrap_or_else(Self::usual).in_range()
	}

	/// Writes the file.
	pub fn save(&self) -> Result<(), String> {
		store::save(FILE, self)
	}

	/// The values a new user starts with.
	pub fn usual() -> Self {
		Self {
			retro: false,
			ink: "amber".to_owned(),
			theme: "One Dark".to_owned(),
			show_toolbar: true,
			remember_window: true,
			window_width: 1280,
			window_height: 800,
			window_maximized: false,
			start_fullscreen: false,
			recent_files: 10,
			show_messages: true,
			message_size: 24,
			screenshot_folder: String::new(),
			screenshot_format: "png".to_owned(),
			hardware_decoding: "auto-safe".to_owned(),
			hdr: true,
			small_step: 5,
			medium_step: 15,
			big_step: 30,
			resume_position: true,
			pause_when_hidden: false,
			show_preview: true,
			preview_width: 240,
			show_library: true,
			library_folders: Vec::new(),
			library_share: 45,
			show_playlist: true,
			show_now_playing: false,
			playlist_side: "left".to_owned(),
			playlist_width: 300,
			playlist_on_hover: true,
			repeat: "off".to_owned(),
			shuffle: false,
			load_siblings: true,
			volume: 100.0,
			muted: false,
			volume_step: 5,
			exclusive: false,
			sound_card: String::new(),
			audio_language: String::new(),
			show_subtitles: true,
			subtitle_language: String::new(),
			subtitle_folders: Vec::new(),
			subtitle_font: "sans-serif".to_owned(),
			subtitle_size: 38,
			subtitle_color: "#ffffff".to_owned(),
			subtitle_border_color: "#000000".to_owned(),
			subtitle_border_size: 1.5,
		}
	}

	/// Adds a folder to the library, unless it is there already.
	pub fn add_library(&mut self, folder: &str) {
		let folder = match folder.trim_end_matches('/') {
			"" => "/",
			trimmed => trimmed,
		};
		if self.library_folders.iter().all(|other| other != folder) {
			self.library_folders.push(folder.to_owned());
		}
	}

	/// Takes a folder out of the library. It stays on the disk.
	pub fn remove_library(&mut self, folder: &str) {
		self.library_folders.retain(|other| other != folder);
	}

	/// Brings numbers typed into the file by hand back to sensible ones.
	fn in_range(mut self) -> Self {
		self.window_width = self.window_width.clamp(480, 16_000);
		self.window_height = self.window_height.clamp(270, 16_000);
		self.recent_files = self.recent_files.clamp(0, 30);
		self.message_size = self.message_size.clamp(12, 72);
		self.small_step = self.small_step.clamp(1, 600);
		self.medium_step = self.medium_step.clamp(1, 600);
		self.big_step = self.big_step.clamp(1, 600);
		self.preview_width = self.preview_width.clamp(100, 600);
		self.library_share = self.library_share.clamp(10, 90);
		self.playlist_width = self.playlist_width.clamp(180, 1000);
		self.volume = self.volume.clamp(0.0, 100.0);
		self.volume_step = self.volume_step.clamp(1, 25);
		self.subtitle_size = self.subtitle_size.clamp(10, 150);
		self.subtitle_border_size = self.subtitle_border_size.clamp(0.0, 10.0);
		self
	}
}

/// The value of mpv's `hwdec` option for a "Hardware decoding" choice. mpv tries
/// the names in order and uses the processor if none of them works.
///
/// The plain names keep the picture on the graphics card. That depends on how
/// the window is drawn, so the slower `-copy` ones, which always fit, follow.
pub fn hwdec(choice: &str) -> &str {
	match choice {
		// "auto" alone would do, but it only knows the slower kind of VDPAU,
		// which the oldest NVIDIA cards depend on.
		"auto-safe" => "nvdec,vaapi,vdpau,auto",
		"nvdec" => "nvdec,nvdec-copy",
		"vaapi" => "vaapi,vaapi-copy",
		"vdpau" => "vdpau,vdpau-copy",
		// "auto-copy", "no", or something typed into the file by hand.
		other => other,
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn survives_saving_and_loading() {
		let settings = Settings {
			ink: "green".to_owned(),
			subtitle_folders: vec!["/films/subs".to_owned()],
			..Settings::usual()
		};
		let text = serde_json::to_string(&settings).expect("settings become text");
		let loaded: Settings = serde_json::from_str(&text).expect("the text is valid");
		assert_eq!(loaded, settings);
	}

	#[test]
	fn missing_and_unknown_settings_are_fine() {
		let text = r#"{"small_step": 7, "from_the_future": true}"#;
		let loaded: Settings = serde_json::from_str(text).expect("the text is valid");
		let expected = Settings {
			small_step: 7,
			..Settings::usual()
		};
		assert_eq!(loaded, expected);
	}

	#[test]
	fn a_library_is_added_once() {
		let mut settings = Settings::usual();
		for folder in ["/films/", "/films", "/"] {
			settings.add_library(folder);
		}
		assert_eq!(settings.library_folders, ["/films", "/"]);
		settings.remove_library("/films");
		assert_eq!(settings.library_folders, ["/"]);
	}

	#[test]
	fn new_users_start_with_one_dark() {
		let settings = Settings::usual();
		assert!(!settings.retro);
		assert_eq!(settings.theme, "One Dark");
	}

	#[test]
	fn usual_values_are_in_range() {
		assert_eq!(Settings::usual().in_range(), Settings::usual());
	}

	#[test]
	fn automatic_decoding_includes_old_nvidia_cards() {
		let settings = Settings::usual();
		assert_eq!(hwdec(&settings.hardware_decoding), "nvdec,vaapi,vdpau,auto");
	}

	#[test]
	fn other_decoders_reach_mpv_unchanged() {
		assert_eq!(hwdec("no"), "no");
		assert_eq!(hwdec("vulkan-copy"), "vulkan-copy");
	}

	#[test]
	fn odd_numbers_are_corrected() {
		let settings = Settings {
			small_step: -5,
			volume: 900.0,
			..Settings::usual()
		};
		let fixed = settings.in_range();
		assert_eq!((fixed.small_step, fixed.volume), (1, 100.0));
	}
}
