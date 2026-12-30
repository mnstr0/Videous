// SPDX-FileCopyrightText: 2023 George Florea Bănuș <georgefb899@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later
// Adapted from Haruna (src/mpv/mpvpreview.cpp).

//! Small, silent pictures of the video at another time. A second player opens the same file and
//! stays paused. A thread draws what it shows into memory, and the window shows that.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, atomic::AtomicBool};
use std::thread::JoinHandle;

use super::egl::{Graphics, Offscreen};
use super::mpv::{self, Listener, Mpv};
use super::{Display, Renderer, Waker};

const OPTIONS: &[(&str, &str)] = &[
	("vo", "libmpv"),
	("idle", "yes"),
	("keep-open", "always"),
	("pause", "yes"),
	("mute", "yes"),
	("aid", "no"),
	("sid", "no"),
	("audio-file-auto", "no"),
	("sub-auto", "no"),
	("audio-display", "no"),
	("osd-level", "0"),
];

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
	/// Files can be opened now.
	Ready,
	/// A file was opened, so it can be searched now.
	Opened,
	Picture(Picture),
	/// There are no pictures.
	Failed(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
	pub width: u32,
	pub height: u32,
	/// Blue, green, red and opacity of each pixel, from the top left.
	pub pixels: Vec<u8>,
}

/// What both threads look at.
struct Shared {
	/// The width and height of the next picture, in 32 bits each.
	size: AtomicU64,
	stopping: AtomicBool,
	waker: Waker,
}

/// The second player. It ends when this is dropped.
pub struct Preview {
	mpv: Mpv,
	/// Dropped before the player. Without somebody who takes its reports, mpv would stop
	/// accepting commands at some point.
	listener: Option<Listener>,
	shared: Arc<Shared>,
	thread: Option<JoinHandle<()>>,
}

impl Preview {
	/// `display` has to stay open until this is dropped.
	pub(super) fn new(
		display: Display,
		report: impl Fn(Event) + Clone + Send + 'static,
	) -> Result<Self, String> {
		let mpv = Mpv::new(OPTIONS)?;
		let shared = Arc::new(Shared {
			size: AtomicU64::new(0),
			stopping: AtomicBool::new(false),
			waker: Waker::new()?,
		});
		let listener = mpv.listen(&["duration"], {
			let report = report.clone();
			move |event| {
				if let mpv::Event::Property(_, value) = event
					&& value.as_f64().is_some_and(|duration| duration > 0.0)
				{
					report(Event::Opened);
				}
			}
		});
		let thread = std::thread::Builder::new()
			.name("preview".to_owned())
			.spawn({
				let (mpv, shared) = (mpv.clone(), shared.clone());
				move || {
					// The whole value, not only the pointer in it, moves to this thread.
					let display = display;
					if let Err(problem) = draw(&display, &mpv, &shared, &report) {
						report(Event::Failed(problem));
					}
				}
			})
			.map_err(|error| error.to_string())?;
		Ok(Self {
			mpv,
			listener: Some(listener),
			shared,
			thread: Some(thread),
		})
	}

	/// Opens a file at this time, in seconds.
	pub fn open(&self, path: &str, time: f64, decoding: &str) {
		self.mpv.set("hwdec", decoding);
		let start = format!("start={time}");
		self.mpv
			.command(&["loadfile", path, "replace", "-1", &start]);
	}

	pub fn close_file(&self) {
		self.mpv.command(&["stop"]);
	}

	/// Goes to another time. If it isn't `exact`, that is the closest complete picture in the
	/// file, which is quick but can be a few seconds off.
	pub fn seek(&self, time: f64, exact: bool) {
		let how = if exact {
			"absolute+exact"
		} else {
			"absolute+keyframes"
		};
		self.mpv.command(&["seek", &time.to_string(), how]);
	}

	/// In pixels. Counts from the next picture on.
	pub fn set_size(&self, width: u32, height: u32) {
		let size = u64::from(width) << 32 | u64::from(height);
		self.shared.size.store(size, Ordering::Release);
	}
}

impl Drop for Preview {
	fn drop(&mut self) {
		self.shared.stopping.store(true, Ordering::Release);
		self.shared.waker.wake();
		if let Some(thread) = self.thread.take() {
			let _ = thread.join();
		}
		self.listener = None;
	}
}

/// The size in pixels, or `None` before there is one.
fn size(shared: &Shared) -> Option<(i32, i32)> {
	let size = shared.size.load(Ordering::Acquire);
	let width = i32::try_from(size >> 32).ok()?;
	let height = i32::try_from(size & 0xffff_ffff).ok()?;
	(width > 0 && height > 0).then_some((width, height))
}

/// Draws until the preview is dropped.
fn draw(
	display: &Display,
	mpv: &Mpv,
	shared: &Shared,
	report: &impl Fn(Event),
) -> Result<(), String> {
	// SAFETY: the display stays open until `Preview` is dropped, which waits for this thread.
	let graphics = unsafe { Graphics::new(display.0) }?;
	let mut offscreen = Offscreen::new(&graphics)?;
	// Declared last, so that it is gone before OpenGL is.
	let renderer = Renderer::new(mpv, display, shared.waker.clone())?;
	report(Event::Ready);
	while !shared.stopping.load(Ordering::Acquire) {
		shared.waker.clear();
		if !renderer.has_picture() {
			shared.waker.wait();
			continue;
		}
		let Some((width, height)) = size(shared) else {
			renderer.skip();
			continue;
		};
		offscreen.resize((width, height))?;
		renderer.draw_offscreen(&offscreen);
		renderer.shown();
		report(Event::Picture(Picture {
			width: width.unsigned_abs(),
			height: height.unsigned_abs(),
			pixels: offscreen.read(),
		}));
	}
	Ok(())
}
