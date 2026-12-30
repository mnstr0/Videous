// SPDX-License-Identifier: GPL-3.0-or-later
// Adapted from Audious (crates/audious-core/src/exclusive.rs),
// Copyright (c) 2026 mnstr0, Apache-2.0.

//! Sound cards for exclusive output, where mpv plays straight to the card
//! through ALSA. No sound server mixes or resamples anything on the way then,
//! and the card runs at each file's own sample rate.
//!
//! `exclusive.rs` decides when to use a card, and `reservation.rs` asks PipeWire
//! to let go of it.

use std::fs::read_to_string;
use std::time::{Duration, Instant};

use crate::card_volume::{self, CardVolume};

/// How long another program gets to close a card after handing it over, and mpv
/// after being told to stop.
const CLOSE_TIME: Duration = Duration::from_secs(1);

/// These hand a card over when asked, so it is fine if they have it open.
const SOUND_SERVERS: [&str; 2] = ["pipewire", "pulseaudio"];

/// One output of a sound card. Most cards have one. A graphics card has one for
/// each screen connector.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Card {
	pub index: u32,
	/// ALSA's short name for the card, such as `USB`.
	id: String,
	/// Such as `Schiit Bifrost 2 Unison USB`. Outputs other than the card's
	/// first have their own name added: `HDA NVidia: HDMI 1`.
	pub name: String,
	/// The output's number on its card.
	device: u32,
	usb: bool,
}

impl Card {
	/// What the settings remember: `USB`, or `NVidia,3` for an output other than
	/// the first. The index is no use for that, as it can change on every start.
	pub fn selector(&self) -> String {
		if self.device == 0 {
			self.id.clone()
		} else {
			format!("{},{}", self.id, self.device)
		}
	}

	/// The `audio-device` for mpv. `hw` is the card itself. ALSA's other names
	/// for it, such as `plughw` and `front`, may convert the sound.
	pub fn mpv_device(&self) -> String {
		format!("alsa/hw:CARD={},DEV={}", self.id, self.device)
	}

	/// One of the kernel's reports about this output.
	fn report(&self, file: &str) -> Option<String> {
		let (card, device) = (self.index, self.device);
		read_to_string(format!("/proc/asound/card{card}/pcm{device}p/sub0/{file}")).ok()
	}

	fn running(&self) -> Option<Running> {
		parse_running(&self.report("hw_params")?)
	}

	/// The program that has this output open.
	fn holder(&self) -> Option<Holder> {
		// ALSA names the thread, which belongs to a process.
		let thread = field(&self.report("status")?, "owner_pid")?;
		let process = read_to_string(format!("/proc/{thread}/status"))
			.ok()
			.and_then(|status| field(&status, "Tgid"))
			.unwrap_or(thread);
		let name = read_to_string(format!("/proc/{process}/comm"))
			.map_or_else(|_| "another program".to_owned(), |n| n.trim().to_owned());
		Some(Holder {
			name,
			ours: process == std::process::id().to_string(),
		})
	}

	fn in_use_by(&self, holder: &Holder) -> String {
		format!("{} is in use by {}", self.name, holder.name)
	}
}

struct Holder {
	name: String,
	ours: bool,
}

/// What an output is set to while it plays, as the kernel reports it.
#[derive(Debug, PartialEq, Eq)]
struct Running {
	bits: u32,
	channels: u32,
	rate: u32,
}

/// The sound as it comes out of the file.
pub struct Source<'a> {
	pub codec: &'a str,
	/// mpv's name for the kind of samples, such as `s32` or `floatp`.
	pub format: &'a str,
	pub channels: u32,
	pub rate: u32,
}

impl Source<'_> {
	/// Nothing for sound without a fixed number of bits. That is what AAC, AC-3,
	/// Opus and other lossy codecs decode to.
	fn bits(&self) -> Option<u32> {
		match self.format.trim_end_matches('p') {
			"u8" => Some(8),
			"s16" => Some(16),
			// 24-bit sound comes in 32 bits as well, with zeros at the end. mpv
			// doesn't say which it is, and other files with 32 bits are very rare.
			"s32" if !self.codec.starts_with("pcm_s32") => Some(24),
			"s32" => Some(32),
			_ => None,
		}
	}
}

/// Every output that can play, by card and then by number.
pub fn cards() -> Vec<Card> {
	let read = |path| read_to_string(path).unwrap_or_default();
	parse_cards(&read("/proc/asound/cards"), &read("/proc/asound/pcm"))
}

pub fn find(selector: &str) -> Option<Card> {
	cards().into_iter().find(|card| card.selector() == selector)
}

/// The card to start with: a USB one, which is most likely a DAC.
pub fn suggested(cards: &[Card]) -> Option<&Card> {
	cards.iter().find(|card| card.usb).or(cards.first())
}

/// Puts together the names of the cards, with lines such as
/// ` 1 [USB            ]: USB-Audio - Schiit Bifrost 2 Unison USB`, and their
/// outputs, such as `00-03: HDMI 0 : HDMI 0 : playback 1`.
fn parse_cards(cards: &str, outputs: &str) -> Vec<Card> {
	let mut found: Vec<Card> = outputs
		.lines()
		.filter_map(|line| {
			let (numbers, rest) = line.split_once(": ")?;
			let (index, device) = numbers.split_once('-')?;
			let mut parts = rest.split(" : ").map(str::trim);
			let output = parts.next()?;
			if !parts.any(|part| part.starts_with("playback")) {
				return None;
			}
			let (index, device) = (index.parse().ok()?, device.parse().ok()?);
			let (id, driver, name) = cards.lines().find_map(|line| parse_card(line, index))?;
			Some(Card {
				index,
				id: id.to_owned(),
				name: if device == 0 {
					name.to_owned()
				} else {
					format!("{name}: {output}")
				},
				device,
				usb: driver == "USB-Audio",
			})
		})
		.collect();
	found.sort_by_key(|card| (card.index, card.device));
	found
}

/// The id, driver and name of card `index`, if this line is about it.
fn parse_card(line: &str, index: u32) -> Option<(&str, &str, &str)> {
	let (number, rest) = line.trim_start().split_once(' ')?;
	if number.parse() != Ok(index) {
		return None;
	}
	let (id, rest) = rest.trim_start().strip_prefix('[')?.split_once("]:")?;
	let (driver, name) = rest.split_once(" - ")?;
	Some((id.trim(), driver.trim(), name.trim()))
}

/// The value in a line such as `rate: 44100 (44100/1)`, up to the first space.
fn field(text: &str, key: &str) -> Option<String> {
	text.lines().find_map(|line| {
		let (name, value) = line.split_once(':')?;
		(name.trim() == key).then(|| value.split_whitespace().next().map(str::to_owned))?
	})
}

/// Reads `hw_params`, which only says `closed` while nothing plays.
fn parse_running(text: &str) -> Option<Running> {
	// Such as S16_LE, S24_3LE (24 bits in 3 bytes) or S32_LE.
	let format = field(text, "format")?;
	let bits: String = format
		.chars()
		.skip_while(|c| !c.is_ascii_digit())
		.take_while(char::is_ascii_digit)
		.collect();
	Some(Running {
		bits: bits.parse().ok()?,
		channels: field(text, "channels")?.parse().ok()?,
		rate: field(text, "rate")?.parse().ok()?,
	})
}

fn kilohertz(rate: u32) -> String {
	format!("{} kHz", f64::from(rate) / 1000.0)
}

/// Everything that makes the card get other samples than the file has.
fn changes(source: &Source, card: &Running, volume: f64, speed: f64) -> Vec<String> {
	let mut changes = Vec::new();
	if source.rate != card.rate {
		let from = f64::from(source.rate) / 1000.0;
		changes.push(format!("{from} → {}", kilohertz(card.rate)));
	}
	if source.channels != card.channels {
		changes.push(format!("{} → {} channels", source.channels, card.channels));
	}
	if let Some(bits) = source.bits().filter(|bits| *bits > card.bits) {
		changes.push(format!("{bits} → {} bit", card.bits));
	}
	if volume < 100.0 {
		changes.push("software volume".to_owned());
	}
	if speed != 1.0 {
		changes.push("speed".to_owned());
	}
	changes
}

/// How the sound reaches the card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Quality {
	pub kind: QualityKind,
	pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QualityKind {
	/// The card gets exactly the samples in the file.
	Perfect,
	/// Nothing is changed, but the file's codec already lost something, so there
	/// are no original samples to compare with.
	Direct,
	/// The text says what is changed.
	Changed,
}

fn quality(source: &Source, card: &Running, volume: f64, speed: f64) -> Quality {
	let changes = changes(source, card, volume, speed);
	let (kind, text) = if !changes.is_empty() {
		(QualityKind::Changed, changes.join(", "))
	} else if source.bits().is_some() {
		let text = format!("bit-perfect {}", kilohertz(card.rate));
		(QualityKind::Perfect, text)
	} else {
		(
			QualityKind::Direct,
			format!("direct {}", kilohertz(card.rate)),
		)
	};
	Quality { kind, text }
}

impl Card {
	/// Why the card can't be used now.
	pub fn problem(&self) -> Option<String> {
		self.holder()
			.filter(|holder| !holder.ours && !SOUND_SERVERS.contains(&holder.name.as_str()))
			.map(|holder| self.in_use_by(&holder))
	}

	/// Waits a moment for the card to be closed. Returns what is wrong if it isn't.
	pub fn wait_until_closed(&self) -> Result<(), String> {
		let deadline = Instant::now() + CLOSE_TIME;
		while let Some(holder) = self.holder() {
			if Instant::now() >= deadline {
				return Err(self.in_use_by(&holder));
			}
			std::thread::sleep(Duration::from_millis(10));
		}
		Ok(())
	}

	pub fn has_volume_control(&self) -> bool {
		card_volume::has_control(self.index, self.device, self.usb)
	}

	pub fn open_volume(&self) -> Option<CardVolume> {
		CardVolume::open(self.index, self.device, self.usb)
	}

	/// How the sound reaches the card. Nothing while the card is closed.
	pub fn quality(&self, source: &Source, volume: f64, speed: f64) -> Option<Quality> {
		Some(quality(source, &self.running()?, volume, speed))
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	const CARDS: &str = " 0 [NVidia         ]: HDA-Intel - HDA NVidia
                      HDA NVidia at 0xfc080000 irq 70
 2 [USB            ]: USB-Audio - Schiit Bifrost 2 Unison USB
                      Schiit Audio Schiit Bifrost 2 Unison USB at usb-0000:09:00.3-2, high speed
 4 [Webcam         ]: USB-Audio - Webcam
                      Webcam at usb-0000:09:00.3-1, high speed
10 [Generic        ]: HDA-Intel - HD-Audio Generic
                      HD-Audio Generic at 0xfc400000 irq 72
";
	const OUTPUTS: &str = "00-07: HDMI 1 : HDMI 1 : playback 1
00-03: HDMI 0 : HDMI 0 : playback 1
02-00: USB Audio : USB Audio : playback 1
04-00: USB Audio : USB Audio : capture 1
10-00: ALC897 Analog : ALC897 Analog : playback 1 : capture 1
";

	#[test]
	fn finds_every_output_that_plays() {
		let cards = parse_cards(CARDS, OUTPUTS);
		let found: Vec<_> = cards
			.iter()
			.map(|card| (card.selector(), card.name.as_str(), card.usb))
			.collect();
		assert_eq!(
			found,
			[
				("NVidia,3".to_owned(), "HDA NVidia: HDMI 0", false),
				("NVidia,7".to_owned(), "HDA NVidia: HDMI 1", false),
				("USB".to_owned(), "Schiit Bifrost 2 Unison USB", true),
				("Generic".to_owned(), "HD-Audio Generic", false),
			]
		);
		assert_eq!(cards[0].mpv_device(), "alsa/hw:CARD=NVidia,DEV=3");
		assert_eq!(
			suggested(&cards).map(Card::selector),
			Some("USB".to_owned())
		);
		assert_eq!(suggested(&cards[..1]), cards.first());
	}

	#[test]
	fn reads_what_a_card_is_set_to() {
		let report = "access: RW_INTERLEAVED\nformat: S24_3LE\nsubformat: STD\nchannels: 2\n\
		              rate: 44100 (44100/1)\nperiod_size: 882\n";
		let expected = running(24, 2, 44_100);
		assert_eq!(parse_running(report), Some(expected));
		assert_eq!(parse_running("closed\n"), None);
	}

	fn running(bits: u32, channels: u32, rate: u32) -> Running {
		Running {
			bits,
			channels,
			rate,
		}
	}

	fn source<'a>(codec: &'a str, format: &'a str, channels: u32, rate: u32) -> Source<'a> {
		Source {
			codec,
			format,
			channels,
			rate,
		}
	}

	#[test]
	fn unchanged_samples_are_bit_perfect() {
		let cd = source("flac", "s16", 2, 44_100);
		for bits in [16, 24, 32] {
			let found = quality(&cd, &running(bits, 2, 44_100), 100.0, 1.0);
			assert_eq!(found.kind, QualityKind::Perfect);
			assert_eq!(found.text, "bit-perfect 44.1 kHz");
		}
		let studio = source("truehd", "s32p", 6, 96_000);
		let found = quality(&studio, &running(24, 6, 96_000), 100.0, 1.0);
		assert_eq!(found.kind, QualityKind::Perfect);
	}

	#[test]
	fn lossy_sound_is_never_called_bit_perfect() {
		let film = source("aac", "floatp", 2, 48_000);
		let found = quality(&film, &running(32, 2, 48_000), 100.0, 1.0);
		assert_eq!(found.kind, QualityKind::Direct);
		assert_eq!(found.text, "direct 48 kHz");
	}

	#[test]
	fn every_change_is_named() {
		let studio = source("pcm_s32le", "s32", 6, 192_000);
		let found = quality(&studio, &running(16, 2, 48_000), 99.0, 1.5);
		assert_eq!(found.kind, QualityKind::Changed);
		assert_eq!(
			found.text,
			"192 → 48 kHz, 6 → 2 channels, 32 → 16 bit, software volume, speed"
		);
	}
}
