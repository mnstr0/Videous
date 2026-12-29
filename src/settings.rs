// SPDX-License-Identifier: GPL-3.0-or-later

//! Everything the user can change, kept in `~/.config/videous/settings.json`.
//!
//! QML reads and writes these as `Settings.smallStep` and so on. Any change
//! runs the `changed` signal, and `Main.qml` then calls `save` a moment later.

use qtbridge::qobject;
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
	retro: bool,
	/// The retro look's one color. Empty means: use the theme's colors.
	ink: String,
	theme: String,
	// General
	show_toolbar: bool,
	remember_window: bool,
	window_width: i32,
	window_height: i32,
	window_maximized: bool,
	/// Start in full screen when a file is given.
	start_fullscreen: bool,
	/// How many files the "Open Recent" menu lists.
	recent_files: i32,
	/// Short messages over the video, such as the new volume.
	show_messages: bool,
	message_size: i32,
	/// Empty means the Pictures folder.
	screenshot_folder: String,
	screenshot_format: String,
	// Playback
	/// Which part of the graphics card decodes video. See `hwdec`.
	hardware_decoding: String,
	/// Show HDR video in full brightness if the screen is in HDR mode.
	hdr: bool,
	/// Seek steps in seconds.
	small_step: i32,
	medium_step: i32,
	big_step: i32,
	resume_position: bool,
	pause_when_hidden: bool,
	/// Show a small picture of the video above the seek bar.
	show_preview: bool,
	preview_width: i32,
	// Playlist
	show_playlist: bool,
	show_now_playing: bool,
	/// `left` or `right`. The Now Playing panel is on the other side.
	playlist_side: String,
	playlist_width: i32,
	/// In full screen, show the playlist when the mouse is at its edge.
	playlist_on_hover: bool,
	/// What happens when a file ends: `off` plays on to the last file, `all`
	/// starts over after it, `one` repeats the file, `stop` stops at once.
	repeat: String,
	shuffle: bool,
	/// Opening a file also lists the other files of its folder.
	load_siblings: bool,
	// Audio
	volume: f64,
	muted: bool,
	volume_step: i32,
	/// Play straight to `sound_card` through ALSA, without PipeWire.
	exclusive: bool,
	/// Such as `USB` (see `Card::selector`). Empty means the likely one.
	sound_card: String,
	/// Preferred languages such as `en,ja`. Empty means the file decides.
	audio_language: String,
	// Subtitles
	/// Turn subtitles on when a file has them.
	show_subtitles: bool,
	subtitle_language: String,
	/// Searched besides the video's own folder.
	subtitle_folders: Vec<String>,
	subtitle_font: String,
	subtitle_size: i32,
	subtitle_color: String,
	subtitle_border_color: String,
	subtitle_border_size: f64,
}

/// QML creates its `Settings` object with this, so it reads the file.
impl Default for Settings {
	fn default() -> Self {
		store::load(FILE).unwrap_or_else(Self::usual).in_range()
	}
}

impl Settings {
	/// The values a new user starts with.
	fn usual() -> Self {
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
fn hwdec(choice: &str) -> &str {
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

#[qobject(Singleton)]
impl Settings {
	qproperty!("retro", Member = retro, Notify = changed);
	qproperty!("ink", Member = ink, Notify = changed);
	qproperty!("theme", Member = theme, Notify = changed);
	qproperty!("showToolbar", Member = show_toolbar, Notify = changed);
	qproperty!("rememberWindow", Member = remember_window, Notify = changed);
	qproperty!("windowWidth", Member = window_width, Notify = changed);
	qproperty!("windowHeight", Member = window_height, Notify = changed);
	qproperty!(
		"windowMaximized",
		Member = window_maximized,
		Notify = changed
	);
	qproperty!(
		"startFullscreen",
		Member = start_fullscreen,
		Notify = changed
	);
	qproperty!("recentFiles", Member = recent_files, Notify = changed);
	qproperty!("showMessages", Member = show_messages, Notify = changed);
	qproperty!("messageSize", Member = message_size, Notify = changed);
	qproperty!(
		"screenshotFolder",
		Member = screenshot_folder,
		Notify = changed
	);
	qproperty!(
		"screenshotFormat",
		Member = screenshot_format,
		Notify = changed
	);
	qproperty!(
		"hardwareDecoding",
		Member = hardware_decoding,
		Notify = changed
	);
	qproperty!("hdr", Member = hdr, Notify = changed);
	qproperty!("smallStep", Member = small_step, Notify = changed);
	qproperty!("mediumStep", Member = medium_step, Notify = changed);
	qproperty!("bigStep", Member = big_step, Notify = changed);
	qproperty!("resumePosition", Member = resume_position, Notify = changed);
	qproperty!(
		"pauseWhenHidden",
		Member = pause_when_hidden,
		Notify = changed
	);
	qproperty!("showPlaylist", Member = show_playlist, Notify = changed);
	qproperty!(
		"showNowPlaying",
		Member = show_now_playing,
		Notify = changed
	);
	qproperty!("playlistSide", Member = playlist_side, Notify = changed);
	qproperty!("playlistWidth", Member = playlist_width, Notify = changed);
	qproperty!(
		"playlistOnHover",
		Member = playlist_on_hover,
		Notify = changed
	);
	qproperty!("repeat", Member = repeat, Notify = changed);
	qproperty!("shuffle", Member = shuffle, Notify = changed);
	qproperty!("loadSiblings", Member = load_siblings, Notify = changed);
	qproperty!("showPreview", Member = show_preview, Notify = changed);
	qproperty!("previewWidth", Member = preview_width, Notify = changed);
	qproperty!("volume", Member = volume, Notify = changed);
	qproperty!("muted", Member = muted, Notify = changed);
	qproperty!("volumeStep", Member = volume_step, Notify = changed);
	qproperty!("exclusive", Member = exclusive, Notify = changed);
	qproperty!("soundCard", Member = sound_card, Notify = changed);
	qproperty!("audioLanguage", Member = audio_language, Notify = changed);
	qproperty!("showSubtitles", Member = show_subtitles, Notify = changed);
	qproperty!(
		"subtitleLanguage",
		Member = subtitle_language,
		Notify = changed
	);
	qproperty!(
		"subtitleFolders",
		Member = subtitle_folders,
		Notify = changed
	);
	qproperty!("subtitleFont", Member = subtitle_font, Notify = changed);
	qproperty!("subtitleSize", Member = subtitle_size, Notify = changed);
	qproperty!("subtitleColor", Member = subtitle_color, Notify = changed);
	qproperty!(
		"subtitleBorderColor",
		Member = subtitle_border_color,
		Notify = changed
	);
	qproperty!(
		"subtitleBorderSize",
		Member = subtitle_border_size,
		Notify = changed
	);

	#[qsignal]
	fn changed(&mut self);

	/// What to tell mpv for a `hardwareDecoding` choice.
	#[qslot]
	fn hwdec(&self, choice: String) -> String {
		hwdec(&choice).to_owned()
	}

	/// Writes the file. Returns what went wrong, or nothing.
	#[qslot]
	fn save(&self) -> String {
		store::save(FILE, self).err().unwrap_or_default()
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
