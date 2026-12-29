// SPDX-License-Identifier: GPL-3.0-or-later
// Adapted from Audious (crates/audious-core/src/exclusive.rs),
// Copyright (c) 2026 mnstr0, Apache-2.0.

//! Sound cards for exclusive output, where mpv plays straight to the card
//! through ALSA. No sound server mixes or resamples anything on the way then,
//! and the card runs at each file's own sample rate.
//!
//! `src/qml/ExclusiveSound.qml` decides when to use a card, and
//! `cpp/cardreservation.cpp` asks PipeWire to let go of it.

use std::fs::read_to_string;
use std::time::{Duration, Instant};

use qtbridge::qobject;

use crate::card_volume::{self, CardVolume};

/// How long another program gets to close a card after handing it over, and mpv
/// after being told to stop.
const CLOSE_TIME: Duration = Duration::from_secs(1);

/// These hand a card over when asked, so it is fine if they have it open.
const SOUND_SERVERS: [&str; 2] = ["pipewire", "pulseaudio"];

/// One output of a sound card. Most cards have one. A graphics card has one for
/// each screen connector.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Card {
	index: u32,
	/// ALSA's short name for the card, such as `USB`.
	id: String,
	/// Such as `Schiit Bifrost 2 Unison USB`. Outputs other than the card's
	/// first have their own name added: `HDA NVidia: HDMI 1`.
	name: String,
	/// The output's number on its card.
	device: u32,
	usb: bool,
}

impl Card {
	/// What the settings remember: `USB`, or `NVidia,3` for an output other than
	/// the first. The index is no use for that, as it can change on every start.
	fn selector(&self) -> String {
		if self.device == 0 {
			self.id.clone()
		} else {
			format!("{},{}", self.id, self.device)
		}
	}

	/// The `audio-device` for mpv. `hw` is the card itself. ALSA's other names
	/// for it, such as `plughw` and `front`, may convert the sound.
	fn mpv_device(&self) -> String {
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

	/// Waits until nobody has this output open. Returns who still does.
	fn wait_until_closed(&self) -> Option<Holder> {
		let deadline = Instant::now() + CLOSE_TIME;
		loop {
			let holder = self.holder();
			if holder.is_none() || Instant::now() >= deadline {
				return holder;
			}
			std::thread::sleep(Duration::from_millis(10));
		}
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
struct Source<'a> {
	codec: &'a str,
	/// mpv's name for the kind of samples, such as `s32` or `floatp`.
	format: &'a str,
	channels: u32,
	rate: u32,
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
fn cards() -> Vec<Card> {
	let read = |path| read_to_string(path).unwrap_or_default();
	parse_cards(&read("/proc/asound/cards"), &read("/proc/asound/pcm"))
}

fn find(selector: &str) -> Option<Card> {
	cards().into_iter().find(|card| card.selector() == selector)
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

/// A word for how the sound reaches the card, and a text about it.
///
/// - `perfect`: the card gets exactly the samples in the file.
/// - `direct`: nothing is changed, but the file's codec already lost something,
///   so there are no original samples to compare with.
/// - `changed`: the text says what is changed.
fn quality(source: &Source, card: &Running, volume: f64, speed: f64) -> [String; 2] {
	let changes = changes(source, card, volume, speed);
	let (word, text) = if !changes.is_empty() {
		("changed", changes.join(", "))
	} else if source.bits().is_some() {
		("perfect", format!("bit-perfect {}", kilohertz(card.rate)))
	} else {
		("direct", format!("direct {}", kilohertz(card.rate)))
	};
	[word.to_owned(), text]
}

/// The sound cards, for QML. An output is named by its `selector`.
#[derive(Default)]
pub struct SoundCards {
	/// The volume control of the card in use, if it has one.
	volume: Option<CardVolume>,
}

#[qobject(Singleton)]
impl SoundCards {
	#[qslot]
	fn selectors(&self) -> Vec<String> {
		cards().iter().map(Card::selector).collect()
	}

	/// The card to start with: a USB one, which is most likely a DAC.
	#[qslot]
	fn suggested(&self) -> String {
		let cards = cards();
		let card = cards.iter().find(|card| card.usb).or(cards.first());
		card.map_or_else(String::new, Card::selector)
	}

	#[qslot]
	fn name(&self, selector: String) -> String {
		find(&selector).map_or(selector, |card| card.name)
	}

	/// The card's number, or -1 if it isn't connected.
	#[qslot]
	fn index(&self, selector: String) -> i32 {
		find(&selector).map_or(-1, |card| card.index.cast_signed())
	}

	#[qslot(qml_name = "mpvDevice")]
	fn mpv_device(&self, selector: String) -> String {
		find(&selector).map_or_else(String::new, |card| card.mpv_device())
	}

	/// Why the card can't be used now, or nothing.
	#[qslot]
	fn problem(&self, selector: String) -> String {
		let Some(card) = find(&selector) else {
			return format!("The sound card {selector} is not connected");
		};
		card.holder()
			.filter(|holder| !holder.ours && !SOUND_SERVERS.contains(&holder.name.as_str()))
			.map_or_else(String::new, |holder| card.in_use_by(&holder))
	}

	/// Waits a moment for the card to be closed. Returns what is wrong if it
	/// isn't.
	#[qslot(qml_name = "waitUntilClosed")]
	fn wait_until_closed(&self, selector: String) -> String {
		find(&selector)
			.and_then(|card| card.wait_until_closed().map(|h| card.in_use_by(&h)))
			.unwrap_or_default()
	}

	/// The name of the card's own volume control, or nothing if it has none.
	#[qslot(qml_name = "volumeControl")]
	fn volume_control(&self, selector: String) -> String {
		find(&selector)
			.and_then(|card| card_volume::control_name(card.index, card.device, card.usb))
			.unwrap_or_default()
	}

	/// Starts using the card's own volume control. Returns whether it has one.
	#[qslot(qml_name = "openVolume")]
	fn open_volume(&mut self, selector: String) -> bool {
		self.volume =
			find(&selector).and_then(|card| CardVolume::open(card.index, card.device, card.usb));
		self.volume.is_some()
	}

	/// The card's volume in percent.
	#[qslot]
	fn volume(&self) -> f64 {
		self.volume.as_ref().map_or(100.0, CardVolume::percent)
	}

	/// Returns the volume that mpv has to add, which is 100 as long as the card
	/// can do it all.
	#[qslot(qml_name = "setVolume")]
	fn set_volume(&self, percent: f64) -> f64 {
		self.volume
			.as_ref()
			.map_or(percent, |volume| volume.set(percent))
	}

	/// Puts the card's volume back to where it was.
	#[qslot(qml_name = "closeVolume")]
	fn close_volume(&mut self) {
		self.volume = None;
	}

	/// See `quality` above. Empty while the card is closed.
	#[qslot]
	#[allow(clippy::too_many_arguments)]
	fn quality(
		&self,
		selector: String,
		codec: String,
		format: String,
		channels: i32,
		rate: i32,
		volume: f64,
		speed: f64,
	) -> Vec<String> {
		let source = Source {
			codec: &codec,
			format: &format,
			channels: channels.cast_unsigned(),
			rate: rate.cast_unsigned(),
		};
		find(&selector)
			.and_then(|card| card.running())
			.map_or_else(Vec::new, |card| {
				quality(&source, &card, volume, speed).to_vec()
			})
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
			let [word, text] = quality(&cd, &running(bits, 2, 44_100), 100.0, 1.0);
			assert_eq!(
				(word.as_str(), text.as_str()),
				("perfect", "bit-perfect 44.1 kHz")
			);
		}
		let studio = source("truehd", "s32p", 6, 96_000);
		let [word, _] = quality(&studio, &running(24, 6, 96_000), 100.0, 1.0);
		assert_eq!(word, "perfect");
	}

	#[test]
	fn lossy_sound_is_never_called_bit_perfect() {
		let film = source("aac", "floatp", 2, 48_000);
		let expected = ["direct".to_owned(), "direct 48 kHz".to_owned()];
		assert_eq!(
			quality(&film, &running(32, 2, 48_000), 100.0, 1.0),
			expected
		);
	}

	#[test]
	fn every_change_is_named() {
		let studio = source("pcm_s32le", "s32", 6, 192_000);
		let [word, text] = quality(&studio, &running(16, 2, 48_000), 99.0, 1.5);
		assert_eq!(word, "changed");
		assert_eq!(
			text,
			"192 → 48 kHz, 6 → 2 channels, 32 → 16 bit, software volume, speed"
		);
	}
}
