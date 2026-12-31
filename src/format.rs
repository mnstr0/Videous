// SPDX-License-Identifier: GPL-3.0-or-later

//! Turns numbers and codec names into the text shown in the window.

/// `0:20`, `12:05` or `1:02:03`. Unknown times show as `0:00`.
pub fn time(seconds: f64) -> String {
	// `as` turns NaN and negative numbers into 0 here, so odd values are safe.
	let total = seconds as u64;
	let (hours, minutes, seconds) = (total / 3600, total / 60 % 60, total % 60);
	if hours > 0 {
		format!("{hours}:{minutes:02}:{seconds:02}")
	} else {
		format!("{minutes}:{seconds:02}")
	}
}

/// `1.4 GB`, where 1 GB is a thousand million bytes.
pub fn size(bytes: u64) -> String {
	let mut size = bytes as f64;
	let mut unit = "B";
	for bigger in ["kB", "MB", "GB", "TB"] {
		// Not 1000, because 999.95 would be shown as 1000.0.
		if size < 999.95 {
			break;
		}
		size /= 1000.0;
		unit = bigger;
	}
	if unit == "B" {
		format!("{size} B")
	} else {
		format!("{size:.1} {unit}")
	}
}

/// The status bar's file details, such as `H.264 · 1920×1080 · 24 fps · AAC`.
/// Parts that mpv doesn't know are left out.
pub fn details(video: &str, width: i32, height: i32, fps: f64, audio: &str) -> String {
	let mut parts = Vec::new();
	if !video.is_empty() {
		parts.push(codec(video));
	}
	if width > 0 && height > 0 {
		parts.push(format!("{width}×{height}"));
	}
	if fps > 0.0 {
		parts.push(format!("{} fps", frame_rate(fps)));
	}
	if !audio.is_empty() {
		parts.push(codec(audio));
	}
	parts.join(" · ")
}

/// `stereo · 44.1 kHz`, or nothing while there is no sound.
pub fn sound(channels: &str, sample_rate: i32) -> String {
	if sample_rate <= 0 {
		return String::new();
	}
	let rate = format!("{} kHz", f64::from(sample_rate) / 1000.0);
	if channels.is_empty() {
		rate
	} else {
		format!("{channels} · {rate}")
	}
}

/// Up to two decimals, without zeros at the end: `23.98`, `29.97`, `30`.
fn frame_rate(fps: f64) -> String {
	let text = format!("{fps:.2}");
	text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// The usual way to write a codec that mpv calls, for example, `h264`.
fn codec(name: &str) -> String {
	match name {
		"h264" => "H.264".to_owned(),
		"hevc" => "HEVC".to_owned(),
		"mpeg2video" => "MPEG-2".to_owned(),
		"opus" => "Opus".to_owned(),
		"vorbis" => "Vorbis".to_owned(),
		"eac3" => "E-AC-3".to_owned(),
		"ac3" => "AC-3".to_owned(),
		_ if name.starts_with("pcm_") => "PCM".to_owned(),
		_ => name.to_uppercase(),
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn times() {
		assert_eq!(time(20.9), "0:20");
		assert_eq!(time(725.0), "12:05");
		assert_eq!(time(3723.0), "1:02:03");
		assert_eq!(time(-1.0), "0:00");
		assert_eq!(time(f64::NAN), "0:00");
	}

	#[test]
	fn sizes() {
		assert_eq!(size(0), "0 B");
		assert_eq!(size(999), "999 B");
		assert_eq!(size(999_999), "1.0 MB");
		assert_eq!(size(1_440_000_000), "1.4 GB");
	}

	#[test]
	fn full_details() {
		assert_eq!(
			details("h264", 1920, 1080, 23.976, "aac"),
			"H.264 · 1920×1080 · 23.98 fps · AAC"
		);
		assert_eq!(details("av1", 640, 360, 30.0, ""), "AV1 · 640×360 · 30 fps");
	}

	#[test]
	fn unknown_details_are_left_out() {
		assert_eq!(details("", 0, 0, 0.0, ""), "");
		assert_eq!(details("", 0, 0, 0.0, "pcm_s16le"), "PCM");
	}
}
