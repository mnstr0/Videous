// SPDX-License-Identifier: GPL-3.0-or-later

//! Exclusive output: mpv plays straight to a sound card while a file plays. PipeWire gets the
//! card back when the file is closed, or paused while the window is inactive, so that other apps
//! can use it.
//!
//! A card can only be open once. So before it changes hands, mpv has to be off the old output,
//! and `current-ao` says when it is. In between, mpv plays to its `null` output, which is silent,
//! so that nothing comes out of other speakers.

use std::collections::HashMap;
use std::time::Duration;

use gpui::{Context, Task};

use crate::card_volume::CardVolume;
use crate::reservation::Reservation;
use crate::sound_card::{self, Card, Quality, Source};
use crate::state::AppState;

/// mpv's name for whatever the desktop uses.
const DESKTOP: &str = "auto";
/// mpv's silent output.
const SILENT: &str = "null";

/// PipeWire needs a moment to find the card again. Without waiting for it, the sound would come
/// out of other speakers first.
const RETURN_TIME: Duration = Duration::from_millis(500);
/// How long the card gets to start. It may refuse the sound, or be unplugged, and mpv is silent
/// then.
const START_TIME: Duration = Duration::from_millis(1500);
/// How long a pause has to last before others get the card. It keeps the card from changing hands
/// between two files, where mpv pauses for a moment.
const PAUSE_TIME: Duration = Duration::from_millis(500);

/// A card that is ours. The fields are dropped from the top: the volume goes back to where it
/// was before others can use the card.
struct Held {
	volume: Option<CardVolume>,
	_reservation: Reservation,
	card: Card,
}

#[derive(Default)]
pub struct Exclusive {
	held: Option<Held>,
	/// The card in the settings, or empty for normal output.
	choice: String,
	/// A file is about to be opened.
	pub opening: bool,
	/// The card didn't work, so this file plays through the desktop.
	refused: bool,
	/// The file is paused, so others can use the card. mpv stays silent until it is ours again.
	resting: bool,
	/// The user is in this window. The card stays ours during a pause then.
	window_active: bool,
	/// The device that mpv was last told to use. Empty until the first time.
	device: String,
	/// Where the volume bar is while it moves the card's own volume.
	level: Option<f64>,
	/// The last level of each card, until the app is closed.
	levels: HashMap<String, f64>,
	/// How the sound reaches the card. Nothing while it isn't in use.
	pub quality: Option<Quality>,
	returning: Option<Task<()>>,
	starting: Option<Task<()>>,
	pausing: Option<Task<()>>,
}

impl Exclusive {
	fn holds(&self, selector: &str) -> bool {
		match &self.held {
			Some(held) => held.card.selector() == selector,
			None => selector.is_empty(),
		}
	}

	/// The card in use and how the sound reaches it: `USB DAC · bit-perfect 44.1 kHz`.
	pub fn description(&self) -> String {
		match (&self.held, &self.quality) {
			(Some(held), Some(quality)) => format!("{} · {}", held.card.name, quality.text),
			_ => String::new(),
		}
	}
}

impl AppState {
	/// Where the volume bar is. It stands for the card's own volume if that is in use.
	pub fn volume(&self) -> f64 {
		self.exclusive.level.unwrap_or(self.settings.volume)
	}

	/// Moves the volume bar.
	pub fn change_volume(&mut self, percent: f64) {
		if self.exclusive.level.is_some() {
			self.set_card_level(percent);
			self.look_at_card();
		} else {
			self.settings.volume = percent;
		}
		self.player.follow_settings(&self.settings);
	}

	fn set_card_level(&mut self, percent: f64) {
		let exclusive = &mut self.exclusive;
		let Some(held) = &exclusive.held else {
			if exclusive.resting {
				// The card gets this level when it is ours again.
				exclusive.level = Some(percent);
				exclusive.levels.insert(exclusive.choice.clone(), percent);
			}
			return;
		};
		let Some(volume) = &held.volume else {
			return;
		};
		exclusive.level = Some(percent);
		exclusive.levels.insert(held.card.selector(), percent);
		// What the card can't do is left to mpv.
		self.player.rest_of_volume = Some(volume.set(percent));
	}

	/// Call this right before mpv gets a new file, so that it starts on the card.
	pub fn prepare_card(&mut self, cx: &mut Context<Self>) {
		self.exclusive.refused = false;
		self.exclusive.opening = !self.player.has_file();
		self.wake_card(cx);
	}

	/// Call this right before mpv carries on after a pause, so that no sound is lost.
	pub fn wake_card(&mut self, cx: &mut Context<Self>) {
		self.exclusive.resting = false;
		self.exclusive.pausing = None;
		self.follow_card(cx);
	}

	/// The user came to the window or left it.
	pub fn set_window_active(&mut self, active: bool, cx: &mut Context<Self>) {
		if self.exclusive.window_active != active {
			self.exclusive.window_active = active;
			self.follow_card(cx);
			cx.notify();
		}
	}

	/// Does what is next on the way to the wanted card. Call this after every change that
	/// matters: the settings, the open file, mpv's output, and whether the window is active.
	///
	/// The window waits while a card changes hands. That takes a few milliseconds, or up to two
	/// seconds if another program doesn't answer.
	pub fn follow_card(&mut self, cx: &mut Context<Self>) {
		if self.player.has_file() {
			self.exclusive.opening = false;
		}
		if !self.on_pause() {
			self.exclusive.resting = false;
		}
		self.choose_card();
		// Another round if the card is refused, because the desktop is wanted then.
		for _ in 0..2 {
			match self.next_step(cx) {
				Ok(()) => break,
				Err(problem) => self.refuse_card(&problem, cx),
			}
		}
		self.look_at_card();
		self.watch_start(cx);
		self.watch_pause(cx);
	}

	/// Not true while the seek bar is dragged, although mpv is paused then.
	fn on_pause(&self) -> bool {
		self.player.has_file() && self.player.paused && !self.is_seeking()
	}

	fn choose_card(&mut self) {
		if self.settings.exclusive && self.settings.sound_card.is_empty() {
			// Remember the choice. Otherwise the sound could move to other speakers when this
			// card is unplugged.
			let cards = sound_card::cards();
			if let Some(card) = sound_card::suggested(&cards) {
				self.settings.sound_card = card.selector();
			}
		}
		let choice = if self.settings.exclusive {
			self.settings.sound_card.as_str()
		} else {
			""
		};
		if self.exclusive.choice != choice {
			choice.clone_into(&mut self.exclusive.choice);
			self.exclusive.refused = false;
			self.exclusive.level = None;
			// Nobody has to give up the card before there is something to play.
			self.exclusive.resting = !self.exclusive.choice.is_empty() && self.on_pause();
		}
	}

	/// The card that should be ours now, or empty.
	fn wanted_card(&self) -> &str {
		let exclusive = &self.exclusive;
		let unwanted = exclusive.refused || exclusive.resting;
		if !unwanted && (self.player.has_file() || exclusive.opening) {
			&exclusive.choice
		} else {
			""
		}
	}

	fn next_step(&mut self, cx: &mut Context<Self>) -> Result<(), String> {
		let wanted = self.wanted_card().to_owned();
		if self.exclusive.holds(&wanted) {
			if let Some(held) = &self.exclusive.held {
				let device = held.card.mpv_device();
				self.set_device(&device);
			} else {
				self.do_without_card(cx);
			}
			return Ok(());
		}
		let card = if wanted.is_empty() {
			None
		} else {
			let card = sound_card::find(&wanted)
				.ok_or_else(|| format!("The sound card {wanted} is not connected"))?;
			if let Some(problem) = card.problem() {
				return Err(problem);
			}
			Some(card)
		};
		if !["", SILENT].contains(&self.player.output.as_str()) {
			// Goes on once mpv says that it has left its output.
			self.set_device(SILENT);
			return Ok(());
		}
		self.let_go();
		match card {
			Some(card) => self.take_card(card),
			None => {
				self.do_without_card(cx);
				Ok(())
			}
		}
	}

	fn set_device(&mut self, device: &str) {
		if self.exclusive.device != device {
			device.clone_into(&mut self.exclusive.device);
			self.player.set_device(device);
			let player = &self.player;
			let music = player.has_sound() && !player.has_moving_picture();
			if music && self.on_pause() && !player.at_end {
				// Without a video to follow, mpv would skip what the old output still had to play.
				player.seek_exactly(player.position);
			}
		}
	}

	fn do_without_card(&mut self, cx: &mut Context<Self>) {
		if self.exclusive.resting {
			// From here the card can be taken at once.
			self.exclusive.returning = None;
			self.set_device(SILENT);
		} else {
			self.exclusive.level = None;
			self.return_to_desktop(cx);
		}
	}

	fn return_to_desktop(&mut self, cx: &mut Context<Self>) {
		let exclusive = &mut self.exclusive;
		if ["", DESKTOP].contains(&exclusive.device.as_str()) || exclusive.returning.is_some() {
			return;
		}
		exclusive.returning = Some(cx.spawn(async move |this, cx| {
			cx.background_executor().timer(RETURN_TIME).await;
			let _ = this.update(cx, |state, _| {
				state.exclusive.returning = None;
				state.set_device(DESKTOP);
			});
		}));
	}

	fn take_card(&mut self, card: Card) -> Result<(), String> {
		let reservation = Reservation::take(card.index, &card.name)?;
		card.wait_until_closed()?;
		self.exclusive.returning = None;
		self.exclusive.level = None;
		let device = card.mpv_device();
		let selector = card.selector();
		let volume = card.open_volume();
		// Start as loud as it was, because a card's full volume can be very loud.
		let level = volume.as_ref().map(|volume| {
			let same = (volume.percent() * self.settings.volume / 100.0).floor();
			self.exclusive
				.levels
				.get(&selector)
				.copied()
				.unwrap_or(same)
		});
		log::debug!("exclusive output to {device}, own volume at {level:?}");
		self.exclusive.held = Some(Held {
			volume,
			_reservation: reservation,
			card,
		});
		if let Some(level) = level {
			self.set_card_level(level);
			self.player.follow_settings(&self.settings);
		}
		self.set_device(&device);
		Ok(())
	}

	/// Gives the card back. mpv has to be off it, because its old volume may be louder.
	fn let_go(&mut self) {
		if self.exclusive.held.take().is_some() {
			log::debug!("the sound card goes back to the desktop");
			if !self.exclusive.resting {
				self.exclusive.level = None;
			}
			self.player.rest_of_volume = None;
			self.player.follow_settings(&self.settings);
		}
	}

	/// Plays this file through the desktop instead.
	fn refuse_card(&mut self, problem: &str, cx: &mut Context<Self>) {
		log::warn!("no exclusive output: {problem}");
		self.exclusive.refused = true;
		self.say(format!("{problem}. Playing without exclusive output."), cx);
	}

	fn on_card(&self) -> bool {
		self.exclusive.held.is_some() && self.player.output == "alsa"
	}

	fn look_at_card(&mut self) {
		let player = &self.player;
		let held = self.exclusive.held.as_ref().filter(|_| self.on_card());
		self.exclusive.quality = held.and_then(|held| {
			let source = Source {
				codec: &player.audio_codec,
				format: &player.sample_format,
				channels: player.channel_count.unsigned_abs(),
				rate: player.sample_rate.unsigned_abs(),
			};
			let volume = player.rest_of_volume.unwrap_or(self.settings.volume);
			held.card.quality(&source, volume, player.speed)
		});
	}

	/// Goes back to the desktop if the card stays silent.
	fn watch_start(&mut self, cx: &mut Context<Self>) {
		let player = &self.player;
		let silent = self.exclusive.held.is_some()
			&& self.exclusive.holds(self.wanted_card())
			&& !self.on_card()
			&& player.has_file()
			&& player.has_sound()
			&& !player.at_end;
		if !silent {
			self.exclusive.starting = None;
		} else if self.exclusive.starting.is_none() {
			self.exclusive.starting = Some(cx.spawn(async move |this, cx| {
				cx.background_executor().timer(START_TIME).await;
				let _ = this.update(cx, |state, cx| {
					let name = state.exclusive.held.as_ref().map(|held| &held.card.name);
					if let Some(problem) = name.map(|name| format!("{name} could not be used")) {
						state.refuse_card(&problem, cx);
						state.follow_card(cx);
						cx.notify();
					}
				});
			}));
		}
	}

	/// Lets others use the card once a pause has lasted a moment in an inactive window.
	fn watch_pause(&mut self, cx: &mut Context<Self>) {
		let exclusive = &self.exclusive;
		let needed = exclusive.window_active || !self.on_pause();
		if exclusive.held.is_none() || exclusive.resting || needed {
			self.exclusive.pausing = None;
		} else if self.exclusive.pausing.is_none() {
			self.exclusive.pausing = Some(cx.spawn(async move |this, cx| {
				cx.background_executor().timer(PAUSE_TIME).await;
				let _ = this.update(cx, |state, cx| {
					state.exclusive.resting = true;
					state.follow_card(cx);
					cx.notify();
				});
			}));
		}
	}

	/// Stops the sound and gives the card back, before the app closes.
	pub fn close_card(&mut self) {
		if let Some(held) = &self.exclusive.held {
			self.player.stop();
			if let Err(problem) = held.card.wait_until_closed() {
				log::warn!("{problem}");
			}
			self.let_go();
		}
	}

	/// Turns exclusive output on or off. Returns what to say about it.
	pub fn toggle_exclusive(&mut self, cx: &mut Context<Self>) -> Option<String> {
		self.settings.exclusive = !self.settings.exclusive;
		self.follow_card(cx);
		if !self.settings.exclusive {
			return Some("Exclusive output off".to_owned());
		}
		if self.exclusive.choice.is_empty() {
			return Some("No sound card was found".to_owned());
		}
		// If the card was refused, that was said already.
		(!self.exclusive.refused).then(|| {
			let choice = &self.exclusive.choice;
			let name = sound_card::find(choice).map_or_else(|| choice.clone(), |card| card.name);
			format!("Exclusive output on: {name}")
		})
	}
}
