// SPDX-License-Identifier: GPL-3.0-or-later
// Adapted from Audious (crates/audious-core/src/hw_volume.rs),
// Copyright (c) 2026 mnstr0, Apache-2.0.

//! A sound card's own volume control, for exclusive output.
//!
//! Turning the volume down in mpv changes every sample. Many USB speakers and
//! some DACs have a volume control of their own, which leaves the samples alone,
//! so the volume bar moves that one if there is one.
//!
//! Cards often report odd ranges, such as 0 to +16 dB, so the top of the range
//! counts as 100%. Below the range, mpv does the rest.

use alsa::Round;
use alsa::mixer::{MilliBel, Mixer, Selem, SelemChannelId, SelemId};

/// The usual names of the main volume control, most likely first.
const NAMES: [&str; 5] = ["Master", "PCM", "Speaker", "Headphone", "Front"];

/// A control with a smaller range than this, in dB, is of no use.
const SMALLEST_RANGE: f64 = 1.0;

/// How mpv turns percent into loudness: it takes the third power, so that the
/// middle of the bar sounds about half as loud. In dB that is 60 times the
/// logarithm.
const MPV_CURVE: f64 = 60.0;

/// A volume control in use. It goes back to where it was when this is dropped.
pub struct CardVolume {
	mixer: Mixer,
	id: SelemId,
	range: Range,
	old_levels: Vec<(SelemChannelId, i64)>,
	old_switches: Vec<(SelemChannelId, i32)>,
}

#[derive(Debug, Clone, Copy)]
struct Range {
	lowest: f64,
	highest: f64,
	/// Whether the card can be muted, which is used for 0%.
	can_mute: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Level {
	Mute,
	Decibels(f64),
}

impl Range {
	/// How to get to `percent`: the card's level, and the percent left for mpv.
	fn split(self, percent: f64) -> (Level, f64) {
		if percent <= 0.0 {
			return if self.can_mute {
				(Level::Mute, 100.0)
			} else {
				(Level::Decibels(self.lowest), 0.0)
			};
		}
		let wanted = self.highest + MPV_CURVE * (percent.min(100.0) / 100.0).log10();
		if wanted >= self.lowest {
			(Level::Decibels(wanted), 100.0)
		} else {
			let rest = 100.0 * 10f64.powf((wanted - self.lowest) / MPV_CURVE);
			(Level::Decibels(self.lowest), rest)
		}
	}

	/// The opposite of `split`, for a level the card can reach.
	fn percent(self, decibels: f64) -> f64 {
		(100.0 * 10f64.powf((decibels - self.highest) / MPV_CURVE)).clamp(0.0, 100.0)
	}
}

impl CardVolume {
	/// Nothing if this output has no control that can be used.
	pub fn open(card: u32, device: u32, usb: bool) -> Option<Self> {
		let (mixer, id) = find_control(card, device, usb)?;
		let control = mixer.find_selem(&id)?;
		let (lowest, highest) = decibel_range(&control);
		let can_mute = control.has_playback_switch();
		let channels: Vec<_> = SelemChannelId::all()
			.iter()
			.copied()
			.filter(|channel| control.has_playback_channel(*channel))
			.collect();
		let old_levels = channels
			.iter()
			.filter_map(|&channel| Some((channel, control.get_playback_volume(channel).ok()?)))
			.collect();
		let old_switches = channels
			.iter()
			.filter(|_| can_mute)
			.filter_map(|&channel| Some((channel, control.get_playback_switch(channel).ok()?)))
			.collect();
		Some(Self {
			id,
			range: Range {
				lowest,
				highest,
				can_mute,
			},
			old_levels,
			old_switches,
			mixer,
		})
	}

	/// Where the control was when it was opened. Muted counts as 0.
	pub fn percent(&self) -> f64 {
		let muted =
			!self.old_switches.is_empty() && self.old_switches.iter().all(|(_, on)| *on == 0);
		if muted {
			return 0.0;
		}
		self.mixer
			.find_selem(&self.id)
			.and_then(|control| {
				let channel = self.old_levels.first()?.0;
				control.get_playback_vol_db(channel).ok()
			})
			.map_or(0.0, |level| self.range.percent(f64::from(level.to_db())))
	}

	/// Returns the percent that mpv still has to apply. If the card refuses,
	/// that is all of it.
	pub fn set(&self, percent: f64) -> f64 {
		let (level, rest) = self.range.split(percent);
		match self.apply(level) {
			Ok(()) => rest,
			Err(error) => {
				eprintln!("Cannot set the sound card's volume: {error}");
				percent
			}
		}
	}

	fn apply(&self, level: Level) -> alsa::Result<()> {
		let Some(control) = self.mixer.find_selem(&self.id) else {
			return Ok(());
		};
		match level {
			Level::Mute => control.set_playback_switch_all(0),
			Level::Decibels(decibels) => {
				#[allow(clippy::cast_possible_truncation)]
				let decibels = MilliBel::from_db(decibels as f32);
				control.set_playback_db_all(decibels, Round::Floor)?;
				if self.range.can_mute {
					control.set_playback_switch_all(1)?;
				}
				Ok(())
			}
		}
	}
}

impl Drop for CardVolume {
	fn drop(&mut self) {
		let Some(control) = self.mixer.find_selem(&self.id) else {
			return;
		};
		// If the card was unplugged there is nothing to put back.
		for &(channel, level) in &self.old_levels {
			let _ = control.set_playback_volume(channel, level);
		}
		for &(channel, on) in &self.old_switches {
			let _ = control.set_playback_switch(channel, on);
		}
	}
}

/// The name of the control that `CardVolume::open` would use.
pub fn control_name(card: u32, device: u32, usb: bool) -> Option<String> {
	let (_, id) = find_control(card, device, usb)?;
	id.get_name().ok().map(str::to_owned)
}

fn find_control(card: u32, device: u32, usb: bool) -> Option<(Mixer, SelemId)> {
	// The controls belong to the card and act on its first output. For another
	// one, such as a digital output, they may do nothing.
	if device != 0 {
		return None;
	}
	let mixer = Mixer::new(&format!("hw:{card}"), false).ok()?;
	let usable: Vec<SelemId> = mixer
		.iter()
		.filter_map(Selem::new)
		.filter(Selem::has_playback_volume)
		.filter(|control| {
			let (lowest, highest) = decibel_range(control);
			highest - lowest >= SMALLEST_RANGE
		})
		.map(|control| control.get_id())
		// On cards inside the computer, ALSA itself often adds "PCM", and it
		// does nothing for sound that goes straight to the card.
		.filter(|id| usb || id.get_name() != Ok("PCM"))
		.collect();
	let place = |name| usable.iter().position(|id| id.get_name() == Ok(name));
	let chosen = NAMES.into_iter().find_map(place).unwrap_or(0);
	let id = usable.into_iter().nth(chosen)?;
	Some((mixer, id))
}

fn decibel_range(control: &Selem) -> (f64, f64) {
	let (lowest, highest) = control.get_playback_db_range();
	(f64::from(lowest.to_db()), f64::from(highest.to_db()))
}

#[cfg(test)]
mod tests {
	use super::*;

	/// As in the Kanto ORA4 speakers.
	const SPEAKERS: Range = Range {
		lowest: 0.0,
		highest: 16.0,
		can_mute: true,
	};

	fn close(a: f64, b: f64) -> bool {
		(a - b).abs() < 0.001
	}

	#[test]
	fn full_volume_is_the_top_of_the_range() {
		assert_eq!(SPEAKERS.split(100.0), (Level::Decibels(16.0), 100.0));
	}

	#[test]
	fn the_card_does_what_it_can_and_mpv_the_rest() {
		let (level, rest) = SPEAKERS.split(80.0);
		assert!(matches!(level, Level::Decibels(db) if close(db, 16.0 - 5.8146)));
		assert!(close(rest, 100.0));

		// 10% is 60 dB down. The card does 16 of them.
		let (level, rest) = SPEAKERS.split(10.0);
		assert_eq!(level, Level::Decibels(0.0));
		assert!(close(MPV_CURVE * (rest / 100.0).log10(), -44.0), "{rest}");
	}

	#[test]
	fn zero_is_silent() {
		assert_eq!(SPEAKERS.split(0.0), (Level::Mute, 100.0));
		let range = Range {
			can_mute: false,
			..SPEAKERS
		};
		assert_eq!(range.split(0.0), (Level::Decibels(0.0), 0.0));
	}

	#[test]
	fn a_level_is_read_back_as_the_same_percent() {
		for percent in [60.0, 75.0, 100.0] {
			let (Level::Decibels(level), _) = SPEAKERS.split(percent) else {
				panic!("the card can do {percent}%");
			};
			assert!(close(SPEAKERS.percent(level), percent));
		}
	}
}
