// SPDX-License-Identifier: GPL-3.0-or-later

//! The Now Playing panel: details of the open file, as in Audious's panel of the same name.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
	Context, Entity, FontWeight, InteractiveElement, IntoElement, ParentElement, Render,
	ScrollHandle, StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder, px,
};

use crate::player::Player;
use crate::state::AppState;
use crate::ui::{ActiveTheme, Scrollbar, h_flex, v_flex};
use crate::{format, playlists};

const HEADER_HEIGHT: f32 = 30.0;
const LABEL_WIDTH: f32 = 72.0;

pub struct NowPlaying {
	state: Entity<AppState>,
	/// The open file and its size, so that the disk is only asked once for each file.
	size: (String, String),
	scroll: ScrollHandle,
	scrollbar_dragging: Rc<Cell<bool>>,
}

impl NowPlaying {
	pub fn new(state: Entity<AppState>) -> Self {
		Self {
			state,
			size: Default::default(),
			scroll: ScrollHandle::new(),
			scrollbar_dragging: Rc::default(),
		}
	}

	/// Whether the scroll bar is being dragged.
	pub fn is_scrolling(&self) -> bool {
		self.scrollbar_dragging.get()
	}
}

/// Labels and values. What isn't known is left out.
fn details(
	player: &Player,
	size: &str,
	hdr_active: bool,
	output: String,
) -> Vec<(&'static str, String)> {
	let name = playlists::file_name(&player.path);
	let folder = player.path.strip_suffix(name).unwrap_or_default();
	let folder = match folder.trim_end_matches('/') {
		"" => folder,
		trimmed => trimmed,
	};
	let length = if player.duration > 0.0 {
		format::time(player.duration)
	} else {
		String::new()
	};
	let mut hdr = player.hdr_kind();
	if !hdr.is_empty() && !hdr_active {
		hdr.push_str(", shown in normal colors");
	}
	let decoder = match player.decoder.as_str() {
		_ if player.video_codec.is_empty() => "",
		"no" => "software",
		name => name,
	};
	let subtitles = player.subtitle_tracks();
	let subtitles = subtitles.iter().find(|track| track.selected);
	let (width, height) = (player.width, player.height);
	let mut details = vec![
		("File", name.to_owned()),
		("Folder", folder.to_owned()),
		("Size", size.to_owned()),
		("Length", length),
		("Video", format::details(&player.video_codec, 0, 0, 0.0, "")),
		(
			"Picture",
			format::details("", width, height, player.frame_rate, ""),
		),
		("HDR", hdr),
		("Decoder", decoder.to_owned()),
		("Audio", format::details("", 0, 0, 0.0, &player.audio_codec)),
		("Sound", format::sound(&player.channels, player.sample_rate)),
		("Output", output),
		(
			"Subtitles",
			subtitles.map(|track| track.label()).unwrap_or_default(),
		),
	];
	details.retain(|(_, value)| !value.is_empty());
	details
}

impl Render for NowPlaying {
	fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let theme = cx.theme().clone();
		let state = self.state.read(cx);
		let player = &state.player;
		if self.size.0 != player.path {
			let size = std::fs::metadata(&player.path).map(|file| format::size(file.len()));
			self.size = (player.path.clone(), size.unwrap_or_default());
			self.scroll.set_offset(Default::default());
		}
		let details = player.has_file().then(|| {
			let title = player.media_title.clone();
			(
				title,
				details(
					player,
					&self.size.1,
					state.hdr_active,
					state.exclusive.description(),
				),
			)
		});

		v_flex()
			.size_full()
			.bg(theme.background)
			.child(
				h_flex()
					.flex_none()
					.h(px(HEADER_HEIGHT))
					.px_3()
					.border_b_1()
					.border_color(theme.border)
					.text_xs()
					.font_weight(FontWeight::SEMIBOLD)
					.text_color(theme.muted_foreground)
					.child("NOW PLAYING"),
			)
			.map(|panel| match details {
				None => panel.child(
					h_flex()
						.flex_1()
						.justify_center()
						.text_color(theme.muted_foreground)
						.child("Nothing is playing"),
				),
				Some((title, details)) => panel.child(
					div()
						.relative()
						.flex_1()
						.min_h_0()
						.child(
							v_flex()
								.id("now-playing-details")
								.size_full()
								.overflow_y_scroll()
								.track_scroll(&self.scroll)
								.p_3()
								.gap_2()
								.child(
									div()
										.flex_none()
										.pb_1p5()
										.font_weight(FontWeight::MEDIUM)
										.text_color(theme.primary)
										.child(title),
								)
								.children(details.into_iter().map(|(label, value)| {
									div()
										.flex()
										.flex_none()
										.items_start()
										.text_xs()
										.child(
											div()
												.flex_none()
												.w(px(LABEL_WIDTH))
												.text_color(theme.muted_foreground)
												.child(label),
										)
										.child(
											div()
												.flex_1()
												.min_w_0()
												.font_family(theme.mono_font_family.clone())
												.child(value),
										)
								})),
						)
						.child(Scrollbar::for_scroll_handle(
							"now-playing-scrollbar",
							&self.scroll,
							&self.scrollbar_dragging,
						)),
				),
			})
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::settings::Settings;
	use serde_json::json;

	#[test]
	fn leaves_out_what_is_not_known() {
		let mut player = Player::new(&Settings::usual()).expect("mpv starts");
		player.path = "/films/A film.mkv".to_owned();
		player.update("current-tracks/audio/codec", &json!("flac"));
		player.update("audio-params/samplerate", &json!(44100));
		player.update("audio-params/hr-channels", &json!("stereo"));
		// mpv says "no" for music too, which has nothing to decode.
		player.update("hwdec-current", &json!("no"));
		assert_eq!(
			details(&player, "", false, String::new()),
			[
				("File", "A film.mkv".to_owned()),
				("Folder", "/films".to_owned()),
				("Audio", "FLAC".to_owned()),
				("Sound", "stereo · 44.1 kHz".to_owned()),
			]
		);
		player.path = "/film.mkv".to_owned();
		assert_eq!(
			details(&player, "", false, String::new())[1],
			("Folder", "/".to_owned())
		);
	}
}
