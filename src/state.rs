// SPDX-License-Identifier: GPL-3.0-or-later

//! Everything the window shows, and what the named actions do to it. Actions that need the
//! window itself, such as full screen, are in `workspace.rs`.

use std::path::Path;
use std::time::Duration;

use futures::StreamExt;
use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use gpui::{AppContext, Context, SharedString};
use serde_json::Value;

use crate::awake::Awake;
use crate::exclusive::Exclusive;
use crate::history::History;
use crate::library::Library;
use crate::media::Entry;
use crate::player::{self, Change, OBSERVED, Player};
use crate::playlists::Checks;
use crate::preview::Previews;
use crate::settings::Settings;
use crate::shortcuts::Shortcuts;
use crate::video::mpv::{self, Listener};
use crate::video::{self, Mailbox, Message, Remote, Video};
use crate::{actions, format, keys, media, theme};

/// How long a short message stays, such as the new volume.
const MESSAGE_TIME: Duration = Duration::from_millis(1500);
/// While a file plays, its position is saved this often, in case the app is stopped by force.
const SAVE_POSITION_EVERY: u32 = 10;
/// The window is drawn again when the time has moved on by this many seconds.
const POSITION_STEP: f64 = 0.2;

/// What happens when a file ends, and what to call it.
pub const REPEAT_MODES: [(&str, &str); 4] = [
	("off", "Stop after the last file"),
	("all", "Repeat the playlist"),
	("one", "Repeat the file"),
	("stop", "Stop after each file"),
];

enum Report {
	Mpv(mpv::Event),
	Video(video::Event),
	Preview(video::preview::Event),
}

pub struct AppState {
	pub settings: Settings,
	/// What is on disk.
	saved_settings: Settings,
	pub shortcuts: Shortcuts,
	pub history: History,
	pub library: Library,
	pub library_changed: bool,
	pub checks: Checks,
	pub player: Player,
	pub exclusive: Exclusive,
	awake: Awake,
	/// Dropped before the video, so mpv is quiet by then.
	listener: Option<Listener>,
	pub(crate) video: Option<Video>,
	pub previews: Previews,
	remote: Remote,
	mailbox: Option<Mailbox>,
	reports: UnboundedSender<Report>,
	/// mpv can show video now. Files that were opened earlier wait for this.
	ready: bool,
	waiting: Option<String>,
	pub hdr_active: bool,
	/// A short message over the video.
	pub message: Option<SharedString>,
	messages: usize,
	/// Something that went wrong, shown until the next file is opened.
	pub problem: Option<SharedString>,
	/// Counts the calls to `open`, so that only the latest one plays.
	opened: usize,
	/// The position on screen, and whether the window shows it at all.
	shown_position: f64,
	pub position_visible: bool,
	/// Whether the video was playing before its position was dragged.
	seeking: Option<bool>,
	paused_by_hiding: bool,
}

/// What the app can't start without.
pub struct Parts {
	settings: Settings,
	player: Player,
	remote: Remote,
	mailbox: Mailbox,
}

impl Parts {
	pub fn new() -> Result<Self, String> {
		let settings = Settings::load();
		let player = Player::new(&settings)?;
		let (remote, mailbox) = video::mailbox()?;
		Ok(Self {
			settings,
			player,
			remote,
			mailbox,
		})
	}
}

impl AppState {
	pub fn new(parts: Parts, cx: &mut Context<Self>) -> Self {
		let Parts {
			settings,
			player,
			remote,
			mailbox,
		} = parts;
		remote.send(Message::HdrWanted(settings.hdr));
		let (reports, incoming) = unbounded();

		let listener = player.mpv().listen(OBSERVED, {
			let (reports, remote) = (reports.clone(), remote.clone());
			move |event| {
				// These go straight to the video thread, however busy the window is.
				match &event {
					mpv::Event::Property(name, params) if name == "video-params" => {
						if let Some(peak) = video::video_peak(params) {
							remote.send(Message::VideoPeak(peak));
						}
					}
					mpv::Event::Property(name, value)
						if name == "vo-configured" && value != &Value::Bool(true) =>
					{
						// No video is open any more, and without this its last picture would stay.
						// "idle-active" comes too early for it: mpv still has the picture then.
						remote.send(Message::VideoPeak(0));
						remote.send(Message::Redraw);
					}
					mpv::Event::Reply(player::TARGET, _) => remote.send(Message::TargetSet),
					_ => {}
				}
				let _ = reports.unbounded_send(Report::Mpv(event));
			}
		});
		Self::follow_reports(incoming, cx);
		Self::start_clock(cx);
		let mut state = Self {
			saved_settings: settings.clone(),
			settings,
			shortcuts: Shortcuts::load(),
			history: History::load(),
			library: Library::load(),
			library_changed: false,
			checks: Checks::default(),
			player,
			exclusive: Exclusive::default(),
			awake: Awake::new(cx.background_executor()),
			listener: Some(listener),
			video: None,
			previews: Previews::default(),
			remote,
			mailbox: Some(mailbox),
			reports,
			ready: false,
			waiting: None,
			hdr_active: false,
			message: None,
			messages: 0,
			problem: None,
			opened: 0,
			shown_position: 0.0,
			position_visible: true,
			seeking: None,
			paused_by_hiding: false,
		};
		state.start_checks(cx);
		state
	}

	/// Shows the video below this window.
	///
	/// # Safety
	/// As for `Video::new`, until `shut_down` is called.
	pub unsafe fn attach_video(
		&mut self,
		display: *mut std::ffi::c_void,
		window: *mut std::ffi::c_void,
	) {
		let Some(mailbox) = self.mailbox.take() else {
			return;
		};
		let reports = self.reports.clone();
		let report = move |event| {
			let _ = reports.unbounded_send(Report::Video(event));
		};
		// SAFETY: promised by the caller.
		let video = unsafe {
			Video::new(
				display,
				window,
				self.player.mpv().clone(),
				self.remote.clone(),
				mailbox,
				report,
			)
		};
		match video {
			Ok(video) => self.video = Some(video),
			Err(problem) => self.problem = Some(problem.into()),
		}
	}

	pub fn video_mut(&mut self) -> Option<&mut Video> {
		self.video.as_mut()
	}

	/// Passes on what the second player reports.
	pub fn preview_reports(&self) -> impl Fn(video::preview::Event) + Clone + Send + 'static {
		let reports = self.reports.clone();
		move |event| {
			let _ = reports.unbounded_send(Report::Preview(event));
		}
	}

	/// Handles what mpv and the video thread report, several at once if they come quickly.
	fn follow_reports(mut incoming: UnboundedReceiver<Report>, cx: &mut Context<Self>) {
		cx.spawn(async move |this, cx| {
			while let Some(first) = incoming.next().await {
				let mut reports = vec![first];
				while let Ok(more) = incoming.try_recv() {
					reports.push(more);
				}
				let alive = this.update(cx, |state, cx| {
					let mut redraw = false;
					for report in reports {
						redraw |= match report {
							Report::Mpv(event) => state.follow_mpv(event, cx),
							Report::Video(event) => state.follow_video(event, cx),
							Report::Preview(event) => {
								state.follow_preview(event, cx);
								false
							}
						};
					}
					if redraw {
						state.follow_card(cx);
						cx.notify();
					}
				});
				if alive.is_err() {
					break;
				}
			}
		})
		.detach();
	}

	/// Returns whether the window has to be drawn again.
	fn follow_mpv(&mut self, event: mpv::Event, cx: &mut Context<Self>) -> bool {
		match event {
			mpv::Event::Property(name, value) => match self.player.update(&name, &value) {
				Change::Position => {
					let moved = (self.player.position - self.shown_position).abs();
					if !self.position_visible || moved < POSITION_STEP {
						return false;
					}
					self.shown_position = self.player.position;
				}
				Change::Ended => self.finish(cx),
				Change::Shown => {}
			},
			mpv::Event::Failed => {
				self.player.failed = true;
				self.exclusive.opening = false;
			}
			mpv::Event::Reply(player::SCREENSHOT, result) => {
				let file = result.ok().and_then(|value| {
					let file = value["filename"].as_str()?;
					Some(format!("Saved {file}"))
				});
				let text = file.unwrap_or_else(|| "The screenshot could not be saved".to_owned());
				self.say(text, cx);
			}
			mpv::Event::Reply(player::SUBTITLE, result) => {
				let text = if result.is_ok() {
					"Subtitle file added"
				} else {
					"This subtitle file could not be read"
				};
				self.say(text, cx);
			}
			mpv::Event::Reply(player::DECODER, Ok(value)) => {
				let decoder = value.as_str().unwrap_or_default();
				if self.player.decoder == decoder {
					return false;
				}
				decoder.clone_into(&mut self.player.decoder);
			}
			mpv::Event::Reply(..) => return false,
		}
		true
	}

	fn follow_video(&mut self, event: video::Event, cx: &mut Context<Self>) -> bool {
		match event {
			video::Event::Ready => {
				self.ready = true;
				if let Some(path) = self.waiting.take() {
					self.play(&path, cx);
				}
			}
			video::Event::SetTarget(peak) => self.player.set_target(peak),
			video::Event::Hdr(active) => self.hdr_active = active,
			video::Event::Failed(problem) => {
				log::error!("{problem}");
				self.problem = Some(problem.into());
			}
		}
		true
	}

	/// Runs `tick` every second.
	fn start_clock(cx: &mut Context<Self>) {
		cx.spawn(async move |this, cx| {
			for second in 1_u32.. {
				cx.background_executor().timer(Duration::from_secs(1)).await;
				if this.update(cx, |state, cx| state.tick(second, cx)).is_err() {
					break;
				}
			}
		})
		.detach();
	}

	fn tick(&mut self, second: u32, cx: &mut Context<Self>) {
		self.player.ask_for_decoder();
		self.awake.follow(&self.player);
		self.close_unused_preview(cx);
		if self.player.playing() && second.is_multiple_of(SAVE_POSITION_EVERY) {
			self.remember_position();
		}
		if let Err(problem) = self.save() {
			self.say(problem, cx);
		}
	}

	/// Writes what changed. A setting that can't be written is tried again after its next
	/// change, not every second.
	fn save(&mut self) -> Result<(), String> {
		if self.settings != self.saved_settings {
			self.saved_settings = self.settings.clone();
			self.settings
				.save()
				.map_err(|problem| format!("The settings could not be saved: {problem}"))?;
		}
		if std::mem::take(&mut self.library_changed) {
			self.library
				.save()
				.map_err(|problem| format!("The playlists could not be saved: {problem}"))?;
		}
		Ok(())
	}

	/// Saves everything and stops the video. Call this while the window still exists.
	pub fn shut_down(&mut self) {
		if self.listener.take().is_none() {
			return;
		}
		self.remember_position();
		self.close_card();
		if let Err(problem) = self.save() {
			log::error!("{problem}");
		}
		self.video = None;
	}

	/// Shows a short message over the video.
	pub fn say(&mut self, text: impl Into<SharedString>, cx: &mut Context<Self>) {
		if !self.settings.show_messages {
			return;
		}
		self.message = Some(text.into());
		self.messages += 1;
		let shown = self.messages;
		cx.spawn(async move |this, cx| {
			cx.background_executor().timer(MESSAGE_TIME).await;
			let _ = this.update(cx, |state, cx| {
				if state.messages == shown {
					state.message = None;
					cx.notify();
				}
			});
		})
		.detach();
		cx.notify();
	}

	// Playing files

	/// Adds the folders among `paths` to the library.
	pub fn add_libraries(&mut self, paths: &[String], cx: &mut Context<Self>) {
		let folders: Vec<_> = paths.iter().filter(|p| Path::new(p).is_dir()).collect();
		if folders.is_empty() {
			self.say("Only folders can be added to the library", cx);
			return;
		}
		self.change_settings(
			|settings| {
				for folder in folders {
					settings.add_library(folder);
				}
			},
			cx,
		);
	}

	/// Puts files in the default playlist and plays the first. A single one replaces what was
	/// there, and brings along its folder if the user wants that.
	pub fn open(&mut self, paths: Vec<String>, cx: &mut Context<Self>) {
		if paths.is_empty() {
			return;
		}
		let siblings = self.settings.load_siblings;
		let replace = paths.len() == 1;
		self.play_found(
			move || match paths.as_slice() {
				[path] => media::open(path, siblings),
				_ => (media::collect(&paths), 0),
			},
			move |library, entries, row| library.open(entries, row, replace),
			cx,
		);
	}

	/// Makes a playlist of everything in a folder and plays it.
	pub fn play_folder(&mut self, folder: String, cx: &mut Context<Self>) {
		let paths = [folder.clone()];
		self.play_found(
			move || (media::collect(&paths), 0),
			move |library, entries, _| library.open_folder(&folder, entries),
			cx,
		);
	}

	/// Looks for files, puts them in a playlist and plays the one that is marked there.
	fn play_found(
		&mut self,
		find: impl FnOnce() -> (Vec<Entry>, usize) + Send + 'static,
		fill: impl FnOnce(&mut Library, Vec<Entry>, usize) + 'static,
		cx: &mut Context<Self>,
	) {
		self.problem = None;
		self.opened += 1;
		let opened = self.opened;
		// Searching folders can take a while, so the window doesn't wait for it.
		let search = cx.background_spawn(async move { find() });
		cx.spawn(async move |this, cx| {
			let (entries, row) = search.await;
			let _ = this.update(cx, |state, cx| {
				if state.opened != opened {
					return;
				}
				if entries.is_empty() {
					state.say("There is nothing to play in there", cx);
					return;
				}
				fill(&mut state.library, entries, row);
				state.play_marked(cx);
			});
		})
		.detach();
	}

	/// Files dropped on the video. Subtitles are added to the open file.
	pub fn drop_files(&mut self, paths: Vec<String>, cx: &mut Context<Self>) {
		let (subtitles, rest): (Vec<_>, Vec<_>) = paths
			.into_iter()
			.partition(|path| self.player.has_file() && media::is_subtitle(path));
		self.add_subtitles(&subtitles);
		self.open(rest, cx);
	}

	pub fn add_subtitles(&self, paths: &[String]) {
		for path in paths {
			self.player.add_subtitle(path);
		}
	}

	/// Plays the file that is marked as playing.
	pub fn play_marked(&mut self, cx: &mut Context<Self>) {
		self.playlists_changed(cx);
		let playing = self.library.active_list().playing_item();
		if let Some(path) = playing.map(|item| item.entry.path.clone()) {
			self.play(&path, cx);
		}
	}

	fn play(&mut self, path: &str, cx: &mut Context<Self>) {
		if !self.ready {
			self.waiting = Some(path.to_owned());
			return;
		}
		self.problem = None;
		self.remember_position();
		let start = if self.settings.resume_position {
			self.history.position(path)
		} else {
			0.0
		};
		self.prepare_card(cx);
		self.player.open(path, start, self.settings.show_subtitles);
		self.history.opened(path.to_owned());
		if start > 0.0 {
			self.say("Continuing where you stopped", cx);
		}
		cx.notify();
	}

	/// So the file can continue here next time.
	fn remember_position(&mut self) {
		let player = &self.player;
		if player.has_file() && !player.path.is_empty() && player.duration > 0.0 {
			self.history
				.set_position(&player.path, player.position, player.duration);
		}
	}

	/// Plays the next or previous file. Returns false when there is none.
	fn step(&mut self, forward: bool, cx: &mut Context<Self>) -> bool {
		let (shuffle, wrap) = (self.settings.shuffle, self.settings.repeat == "all");
		let found = self
			.library
			.active_list()
			.step(forward, shuffle, wrap)
			.is_some();
		if found {
			self.play_marked(cx);
		}
		found
	}

	/// A file has played to its end. mpv itself repeats a file.
	fn finish(&mut self, cx: &mut Context<Self>) {
		if ["off", "all"].contains(&self.settings.repeat.as_str()) {
			self.step(true, cx);
		}
	}

	fn play_pause(&mut self, cx: &mut Context<Self>) {
		if self.player.has_file() {
			if self.player.paused {
				self.wake_card(cx);
			}
			self.player.play_pause();
		} else if self.library.active_list().playing_item().is_some() {
			self.play_marked(cx);
		} else {
			self.step(true, cx);
		}
	}

	fn jump(&mut self, seconds: i32, cx: &mut Context<Self>) {
		if self.player.has_file() {
			let (position, duration) = (self.player.position, self.player.duration);
			let target = (position + f64::from(seconds)).clamp(0.0, duration.max(0.0));
			self.player.seek_by(f64::from(seconds));
			let text = format!("{} / {}", format::time(target), format::time(duration));
			self.say(text, cx);
		}
	}

	/// The user drags the seek bar. The video holds still until `finish_seeking`.
	pub fn seek(&mut self, fraction: f32) {
		if self.seeking.is_none() {
			self.seeking = Some(self.player.paused);
			self.player.set_paused(true);
		}
		self.jump_to(fraction);
	}

	/// The seek bar was let go, or the mouse wheel turned over it.
	pub fn finish_seeking(&mut self, fraction: f32, cx: &mut Context<Self>) {
		match self.seeking.take() {
			Some(true) => self.follow_card(cx),
			Some(false) => self.resume(cx),
			None => self.jump_to(fraction),
		}
	}

	/// Carries on after a pause.
	fn resume(&mut self, cx: &mut Context<Self>) {
		self.wake_card(cx);
		self.player.set_paused(false);
	}

	fn jump_to(&mut self, fraction: f32) {
		self.player
			.seek_to(f64::from(fraction) * self.player.duration);
	}

	pub fn is_seeking(&self) -> bool {
		self.seeking.is_some()
	}

	pub fn set_volume(&mut self, volume: f64, cx: &mut Context<Self>) {
		self.change_volume(volume.clamp(0.0, 100.0).round());
		self.say(format!("Volume {}%", self.volume()), cx);
	}

	/// Stops drawing the video while the window is hidden. Also pauses it, if the user wants that,
	/// and carries on when the window is back.
	pub fn set_hidden(&mut self, hidden: bool, cx: &mut Context<Self>) {
		self.remote.send(Message::Hidden(hidden));
		if hidden && self.player.playing() && self.settings.pause_when_hidden {
			self.paused_by_hiding = true;
			self.player.set_paused(true);
		} else if !hidden && std::mem::take(&mut self.paused_by_hiding) {
			self.resume(cx);
		}
	}

	pub fn set_audio_track(&mut self, id: i64, cx: &mut Context<Self>) {
		let text = self.player.set_audio_track(id);
		self.say(text, cx);
	}

	pub fn set_subtitle_track(&mut self, id: i64, cx: &mut Context<Self>) {
		let text = self.player.set_subtitle_track(id);
		self.say(text, cx);
	}

	// Actions

	/// The name of an action, as shown in menus.
	pub fn action_text(&self, name: &str) -> String {
		let settings = &self.settings;
		actions::find(name).map_or_else(String::new, |action| {
			action
				.text
				.replace("{small}", &settings.small_step.to_string())
				.replace("{medium}", &settings.medium_step.to_string())
				.replace("{big}", &settings.big_step.to_string())
		})
	}

	/// "Mute (V)"
	pub fn tooltip(&self, name: &str) -> String {
		self.with_shortcut(&self.action_text(name), name)
	}

	pub fn with_shortcut(&self, words: &str, name: &str) -> String {
		match self.shortcuts.keys(name).first() {
			Some(key) => format!("{words} ({})", keys::label(key)),
			None => words.to_owned(),
		}
	}

	pub fn repeat_text(&self) -> &'static str {
		REPEAT_MODES
			.iter()
			.find(|(mode, _)| *mode == self.settings.repeat)
			.map_or("", |(_, text)| text)
	}

	/// The first key of an action, to show in menus.
	pub fn first_key(&self, name: &str) -> Option<String> {
		self.shortcuts
			.keys(name)
			.first()
			.map(|key| keys::label(key))
	}

	/// Changes the settings and shows the result at once. `tick` saves them.
	pub fn change_settings(&mut self, change: impl FnOnce(&mut Settings), cx: &mut Context<Self>) {
		let before = self.settings.clone();
		change(&mut self.settings);
		let now = &self.settings;
		if now.hdr != before.hdr {
			self.remote.send(Message::HdrWanted(now.hdr));
		}
		let look = |settings: &Settings| {
			let Settings {
				retro, ink, theme, ..
			} = settings;
			(*retro, ink.clone(), theme.clone())
		};
		if look(now) != look(&before) {
			theme::apply(now.retro, &now.ink, &now.theme, cx);
		}
		self.player.follow_settings(&self.settings);
		self.follow_card(cx);
		cx.notify();
	}

	/// Changes the shortcuts, and says so if they can't be saved.
	pub fn change_shortcuts(
		&mut self,
		change: impl FnOnce(&mut Shortcuts) -> Result<(), String>,
		cx: &mut Context<Self>,
	) {
		if let Err(problem) = change(&mut self.shortcuts) {
			self.say(format!("The shortcuts could not be saved: {problem}"), cx);
		}
		cx.notify();
	}

	/// Runs an action by its name (see `actions.rs`).
	pub fn run(&mut self, name: &str, cx: &mut Context<Self>) {
		let (small, medium, big) = (
			self.settings.small_step,
			self.settings.medium_step,
			self.settings.big_step,
		);
		let has_file = self.player.has_file();
		let text = match name {
			"playPause" => {
				self.play_pause(cx);
				None
			}
			"stop" => {
				self.remember_position();
				self.player.stop();
				None
			}
			"next" => (!self.step(true, cx)).then(|| "This is the last file".to_owned()),
			"previous" => (!self.step(false, cx)).then(|| "This is the first file".to_owned()),
			"repeat" => {
				let now = REPEAT_MODES
					.iter()
					.position(|(mode, _)| *mode == self.settings.repeat);
				// The file may name a mode that doesn't exist. The first one comes after it.
				let next = now.map_or(0, |now| (now + 1) % REPEAT_MODES.len());
				self.settings.repeat = REPEAT_MODES[next].0.to_owned();
				Some(self.repeat_text().to_owned())
			}
			"shuffle" => {
				self.settings.shuffle = !self.settings.shuffle;
				for list in &mut self.library.lists {
					list.reshuffle();
				}
				let state = if self.settings.shuffle { "on" } else { "off" };
				Some(format!("Shuffle {state}"))
			}
			"seekForwardSmall" => return self.jump(small, cx),
			"seekBackwardSmall" => return self.jump(-small, cx),
			"seekForwardMedium" => return self.jump(medium, cx),
			"seekBackwardMedium" => return self.jump(-medium, cx),
			"seekForwardBig" => return self.jump(big, cx),
			"seekBackwardBig" => return self.jump(-big, cx),
			"volumeUp" | "volumeDown" => {
				let step = f64::from(self.settings.volume_step);
				let change = if name == "volumeUp" { step } else { -step };
				return self.set_volume(self.volume() + change, cx);
			}
			"mute" => {
				self.settings.muted = !self.settings.muted;
				Some(if self.settings.muted {
					"Muted".to_owned()
				} else {
					format!("Volume {}%", self.volume().round())
				})
			}
			"exclusive" => self.toggle_exclusive(cx),
			"speedUp" => Some(self.player.change_speed(self.player.speed + 0.1)),
			"speedDown" => Some(self.player.change_speed(self.player.speed - 0.1)),
			"speedReset" => Some(self.player.change_speed(1.0)),
			"subtitleToggle" => Some(self.player.toggle_subtitles(&mut self.settings)),
			// The rest only makes sense for an open file.
			_ if !has_file => None,
			"frameForward" | "frameBackward" => {
				self.player.step_frame(name == "frameForward");
				None
			}
			"screenshot" => {
				self.player.screenshot();
				None
			}
			"audioNext" | "audioPrevious" => {
				Some(self.player.change_audio_track(name == "audioNext"))
			}
			"subtitleNext" | "subtitlePrevious" => {
				Some(self.player.change_subtitle_track(name == "subtitleNext"))
			}
			"subtitleLater" => Some(self.player.change_subtitle_delay(0.1)),
			"subtitleEarlier" => Some(self.player.change_subtitle_delay(-0.1)),
			_ => None,
		};
		self.player.follow_settings(&self.settings);
		if let Some(text) = text {
			self.say(text, cx);
		}
		cx.notify();
	}

	/// The window's title.
	pub fn title(&self) -> String {
		if self.player.has_file() && !self.player.media_title.is_empty() {
			format!("{} - Videous", self.player.media_title)
		} else {
			"Videous".to_owned()
		}
	}

	/// The name of the file that plays, or played last.
	pub fn playing_title(&mut self) -> Option<String> {
		let item = self.library.active_list().playing_item()?;
		Some(media::shown_title(&item.entry))
	}

	pub fn has_files(&mut self) -> bool {
		!self.library.active_list().items.is_empty()
	}
}

/// Turns a command-line argument into the full path of a file or folder.
pub fn full_path(argument: &Path) -> Result<String, String> {
	argument
		.canonicalize()
		.map_err(|error| format!("Cannot open {}: {error}", argument.display()))?
		.into_os_string()
		.into_string()
		.map_err(|_| format!("{} is not a valid UTF-8 file name", argument.display()))
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn missing_file_is_an_error() {
		assert!(full_path(Path::new("/no/such/video.mp4")).is_err());
	}

	#[test]
	fn relative_path_becomes_full_path() {
		let path = full_path(Path::new("Cargo.toml")).expect("Cargo.toml exists");
		assert!(path.starts_with('/') && path.ends_with("/Cargo.toml"));
	}
}
