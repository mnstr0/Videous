// SPDX-FileCopyrightText: 2023 George Florea Bănuș <georgefb899@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later
// `Renderer` follows MpvQt (src/mpvrenderer.cpp, LGPL-2.1-only OR LGPL-3.0-only).

//! Shows mpv's picture below the window.
//!
//! GPUI can't draw video, so the picture gets a Wayland surface of its own, right below the
//! window, which is see-through there. A thread draws on it whenever mpv has a new picture. So
//! the video never waits for the window, and the window isn't drawn again for every picture.
//!
//! That thread may not call mpv's other functions, because mpv sometimes waits for it. Where it
//! needs one, it sends an [`Event`], and the owner of the [`Video`] makes the call.

mod desktop;
mod egl;
pub mod mpv;
pub mod preview;

use std::ffi::c_void;
use std::os::fd::OwnedFd;
use std::ptr::null_mut;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use desktop::{HdrFormat, Layer, Place, Screen};
use egl::{Depth, EglSurface, Graphics, Offscreen};
use mpv::{Mpv, ffi};
use preview::Preview;
use rustix::event::{EventfdFlags, PollFd, PollFlags, Timespec, eventfd, poll};

/// The longest that mpv waits for a picture to reach the screen. A desktop may say nothing at all
/// about a window that is covered.
const LONGEST_WAY: Duration = Duration::from_millis(50);

/// How long mpv may wait for a picture to reach the screen, when a new one comes every `pace`. mpv
/// does nothing else meanwhile, so with a longer wait it would be late for the next picture, and
/// leave some out.
fn longest_way(pace: Duration) -> Duration {
	(pace / 2).min(LONGEST_WAY)
}

/// What the video thread reports.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
	/// mpv can show video now.
	Ready,
	/// mpv should draw for an HDR screen this bright, or normally (`None`). Tell the thread with
	/// [`Message::TargetSet`] once mpv has done so.
	SetTarget(Option<u32>),
	/// The video is shown in HDR now, or no longer.
	Hdr(bool),
	/// Video can't be shown.
	Failed(String),
}

/// What the video thread has to know.
#[derive(Debug, Clone, PartialEq)]
pub enum Message {
	Place {
		size: (i32, i32),
		pixels: (i32, i32),
	},
	/// Draw again, even though mpv has nothing new.
	Redraw,
	/// Whether nobody can see the window, as when it is minimized.
	Hidden(bool),
	/// Whether the user wants HDR.
	HdrWanted(bool),
	/// The brightest light in the open video, or 0 if it isn't HDR.
	VideoPeak(u32),
	/// mpv has carried out an [`Event::SetTarget`].
	TargetSet,
	Stop,
}

/// Wakes the video thread, which can only wait for files.
#[derive(Clone)]
struct Waker(Arc<OwnedFd>);

impl Waker {
	fn new() -> Result<Self, String> {
		eventfd(0, EventfdFlags::CLOEXEC | EventfdFlags::NONBLOCK)
			.map(|file| Self(Arc::new(file)))
			.map_err(|error| error.to_string())
	}

	fn wake(&self) {
		// It can only fail when the thread is due to wake up anyway.
		let _ = rustix::io::write(&self.0, &1_u64.to_ne_bytes());
	}

	/// Sleeps until somebody calls `wake`.
	fn wait(&self) {
		let _ = poll(&mut [PollFd::new(&self.0, PollFlags::IN)], None);
	}

	fn clear(&self) {
		// Doesn't wait. It fails if nobody has called `wake`, which is fine.
		let _ = rustix::io::read(&self.0, &mut [0_u8; 8]);
	}
}

/// Sends messages to the video thread. Clones reach the same one.
#[derive(Clone)]
pub struct Remote {
	sender: Sender<Message>,
	waker: Waker,
}

impl Remote {
	pub fn send(&self, message: Message) {
		if self.sender.send(message).is_ok() {
			self.waker.wake();
		}
	}
}

/// A mailbox for a video thread that starts later.
pub struct Mailbox {
	receiver: Receiver<Message>,
	waker: Waker,
}

pub fn mailbox() -> Result<(Remote, Mailbox), String> {
	let (sender, receiver) = channel();
	let waker = Waker::new()?;
	let remote = Remote {
		sender,
		waker: waker.clone(),
	};
	Ok((remote, Mailbox { receiver, waker }))
}

/// The video below a window. It ends when this is dropped.
pub struct Video {
	/// Uses the display too, so it goes before this does.
	preview: Option<Preview>,
	display: Display,
	layer: Layer,
	remote: Remote,
	pixels: (i32, i32),
	thread: Option<JoinHandle<()>>,
}

/// The memory address of the desktop's display, for the threads that draw.
#[derive(Clone, Copy)]
struct Display(*mut c_void);
// SAFETY: libwayland's displays may be used from any thread.
unsafe impl Send for Display {}

impl Video {
	/// Shows mpv's picture below a window. Nothing appears before `set_place`.
	///
	/// # Safety
	/// Both must be valid Wayland pointers (a `wl_display` and a `wl_surface`), and the display
	/// must stay open until this is dropped.
	pub unsafe fn new(
		display: *mut c_void,
		window: *mut c_void,
		mpv: Mpv,
		remote: Remote,
		mailbox: Mailbox,
		report: impl Fn(Event) + Send + 'static,
	) -> Result<Self, String> {
		// SAFETY: promised by the caller.
		let (layer, screen) = unsafe { desktop::attach(display, window) }?;
		let display = Display(display);
		let thread = std::thread::Builder::new()
			.name("video".to_owned())
			.spawn(move || {
				// The whole value, not only the pointer in it, moves to this thread.
				let display = display;
				let result = Worker::start(&display, &mpv, screen, mailbox, &report)
					.and_then(|worker| worker.map_or(Ok(()), Worker::run));
				if let Err(problem) = result {
					report(Event::Failed(problem));
				}
			})
			.map_err(|error| error.to_string())?;
		Ok(Self {
			preview: None,
			display,
			layer,
			remote,
			pixels: (0, 0),
			thread: Some(thread),
		})
	}

	/// Moves the video to where the window left room for it, in the desktop's units, on a screen
	/// with `scale` pixels per unit. Call this while drawing the window.
	pub fn set_place(&mut self, left: f32, top: f32, right: f32, bottom: f32, scale: f32) {
		let (place, pixels) = place(left, top, right, bottom, scale);
		let moved = self.layer.set_place(place);
		if (moved || pixels != self.pixels) && pixels.0 > 0 && pixels.1 > 0 {
			self.pixels = pixels;
			self.remote.send(Message::Place {
				size: (place.width, place.height),
				pixels,
			});
		}
	}
}

impl Video {
	/// Starts the second player, for the pictures above the seek bar.
	pub fn start_preview(
		&mut self,
		report: impl Fn(preview::Event) + Clone + Send + 'static,
	) -> Result<(), String> {
		self.preview = Some(Preview::new(self.display, report)?);
		Ok(())
	}

	pub fn preview(&self) -> Option<&Preview> {
		self.preview.as_ref()
	}
}

impl Drop for Video {
	fn drop(&mut self) {
		self.preview = None;
		self.remote.send(Message::Stop);
		if let Some(thread) = self.thread.take() {
			let _ = thread.join();
		}
	}
}

/// The area for the video, and its size in pixels. Surfaces can only be placed in whole units, so
/// the video may reach a little under the bars around it, rather than leave a gap.
fn place(left: f32, top: f32, right: f32, bottom: f32, scale: f32) -> (Place, (i32, i32)) {
	// `as` is safe here: windows are far smaller than the largest number.
	let (x, y) = (left.floor() as i32, top.floor() as i32);
	let place = Place {
		x,
		y,
		width: right.ceil() as i32 - x,
		height: bottom.ceil() as i32 - y,
	};
	// The desktop rounds the edges to whole pixels, not the size. With the same rounding here,
	// each of our pixels becomes one of the screen's.
	let pixel = |position: i32| (f64::from(position) * f64::from(scale)).round() as i32;
	let pixels = (
		pixel(place.x + place.width) - pixel(place.x),
		pixel(place.y + place.height) - pixel(place.y),
	);
	(place, pixels)
}

/// What to do about HDR. mpv and the desktop both have to change over, and both take a moment to
/// answer.
#[derive(Default)]
struct Hdr {
	wanted: bool,
	/// Something about it failed, so it isn't tried again.
	broken: bool,
	video_peak: u32,
	/// Waits for the desktop to accept it.
	next: Option<Arc<HdrFormat>>,
	/// What mpv was told to draw for.
	target: Option<Arc<HdrFormat>>,
	/// What mpv draws for now.
	format: Option<Arc<HdrFormat>>,
	/// How many times mpv still has to answer.
	awaited: u32,
}

/// How bright the picture may get, or `None` for normal colors.
///
/// mpv darkens what is too bright for the screen. The desktop could do that as well, but mpv
/// looks at the actual picture and does it better.
fn hdr_peak(wanted: bool, video_peak: u32, screen_peak: u32) -> Option<u32> {
	(wanted && video_peak > 0 && screen_peak > 0).then(|| video_peak.min(screen_peak))
}

/// The video thread's own things. They are dropped from top to bottom.
struct Worker<'a, R: Fn(Event)> {
	renderer: Renderer,
	surface: Option<EglSurface>,
	graphics: Graphics,
	screen: Screen,
	mailbox: Mailbox,
	size: (i32, i32),
	pixels: (i32, i32),
	hdr: Hdr,
	hidden: bool,
	/// The picture on its way to the screen, and when to stop waiting for it.
	underway: Option<(u64, Instant)>,
	/// When mpv's last new picture was drawn, and the time between it and the one before.
	last_new: Instant,
	pace: Duration,
	report: &'a R,
}

enum Next {
	Continue { redraw: bool },
	Stop,
}

impl<'a, R: Fn(Event)> Worker<'a, R> {
	/// Gets everything ready to draw. Gives `None` if the window closed before that.
	fn start(
		display: &Display,
		mpv: &Mpv,
		mut screen: Screen,
		mailbox: Mailbox,
		report: &'a R,
	) -> Result<Option<Self>, String> {
		screen.ask_about_colors()?;
		// OpenGL needs a surface, and the surface a size.
		let mut hdr = Hdr::default();
		let mut hidden = false;
		let (size, pixels) = loop {
			match mailbox.receiver.recv() {
				Ok(Message::Place { size, pixels }) => break (size, pixels),
				Ok(Message::HdrWanted(wanted)) => hdr.wanted = wanted,
				Ok(Message::Hidden(now)) => hidden = now,
				Ok(Message::Stop) | Err(_) => return Ok(None),
				Ok(_) => {}
			}
		};
		// SAFETY: the display and the surface are valid until `Video` is dropped, which waits for
		// this thread. Only this thread draws on the surface.
		let (graphics, surface) = unsafe {
			let graphics = Graphics::new(display.0)?;
			let pointer = screen.surface_pointer();
			let surface = graphics.surface(pointer, pixels, Depth::Normal)?;
			(graphics, surface)
		};
		let renderer = Renderer::new(mpv, display, mailbox.waker.clone())?;
		let mut worker = Self {
			renderer,
			surface: Some(surface),
			graphics,
			screen,
			mailbox,
			size,
			pixels,
			hdr,
			hidden,
			underway: None,
			last_new: Instant::now(),
			pace: Duration::ZERO,
			report,
		};
		worker.draw(false)?;
		(worker.report)(Event::Ready);
		Ok(Some(worker))
	}

	fn run(mut self) -> Result<(), String> {
		loop {
			self.mailbox.waker.clear();
			let Next::Continue { redraw } = self.read_messages() else {
				return Ok(());
			};
			self.screen.dispatch()?;
			self.follow_picture();
			self.decide_hdr();
			if self.renderer.has_picture() {
				self.draw(true)?;
			} else if redraw {
				self.draw(false)?;
			} else {
				self.wait()?;
			}
		}
	}

	/// Sleeps until there is something to do.
	fn wait(&mut self) -> Result<(), String> {
		let _ = self.screen.connection.flush();
		// `None` means that events are waiting already.
		let Some(reading) = self.screen.connection.prepare_read() else {
			return Ok(());
		};
		let socket = self.screen.socket();
		let mut files = [
			PollFd::new(&socket, PollFlags::IN),
			PollFd::new(&self.mailbox.waker.0, PollFlags::IN),
		];
		let timeout = self.underway.and_then(|(_, limit)| {
			Timespec::try_from(limit.saturating_duration_since(Instant::now())).ok()
		});
		let _ = poll(&mut files, timeout.as_ref());
		let news = files[0].revents();
		if news.intersects(PollFlags::ERR | PollFlags::HUP) {
			return Err("The connection to the desktop was lost".to_owned());
		}
		if !news.is_empty() {
			// The window's thread may have been faster, which is fine.
			let _ = reading.read();
		}
		Ok(())
	}

	fn read_messages(&mut self) -> Next {
		let mut redraw = false;
		while let Ok(message) = self.mailbox.receiver.try_recv() {
			match message {
				Message::Place { size, pixels } => {
					(self.size, self.pixels) = (size, pixels);
					redraw = true;
				}
				Message::Redraw => redraw = true,
				Message::Hidden(hidden) => {
					// Nothing was drawn meanwhile.
					redraw |= self.hidden && !hidden;
					self.hidden = hidden;
				}
				Message::HdrWanted(wanted) => {
					self.hdr.wanted = wanted;
					self.hdr.broken = false;
				}
				Message::VideoPeak(peak) => self.hdr.video_peak = peak,
				Message::TargetSet => redraw |= self.finish_target(),
				Message::Stop => return Next::Stop,
			}
		}
		Next::Continue { redraw }
	}

	/// Tells mpv once the last picture is on the screen.
	fn follow_picture(&mut self) {
		if let Some((picture, limit)) = self.underway
			&& (self.screen.colors.seen >= picture || Instant::now() >= limit)
		{
			self.underway = None;
			self.renderer.shown();
		}
	}

	fn decide_hdr(&mut self) {
		for (id, accepted) in std::mem::take(&mut self.screen.colors.answers) {
			if self.hdr.next.as_ref().is_some_and(|next| next.id() == id) {
				let format = self.hdr.next.take();
				if accepted {
					self.set_target(format);
				} else {
					self.give_up_hdr("the desktop refused the colors");
				}
			}
		}
		let hdr = &mut self.hdr;
		let wanted = hdr.wanted && !hdr.broken;
		let Some(peak) = hdr_peak(wanted, hdr.video_peak, self.screen.colors.screen_peak) else {
			hdr.next = None;
			if hdr.target.is_some() {
				self.set_target(None);
			}
			return;
		};
		let current = hdr.next.as_ref().or(hdr.target.as_ref());
		if current.is_none_or(|format| format.peak != peak) {
			hdr.next = self.screen.new_format(peak);
		}
	}

	fn set_target(&mut self, format: Option<Arc<HdrFormat>>) {
		(self.report)(Event::SetTarget(format.as_ref().map(|format| format.peak)));
		self.hdr.target = format;
		self.hdr.awaited += 1;
	}

	/// mpv draws with the new colors from now on. Returns whether to draw again.
	fn finish_target(&mut self) -> bool {
		self.hdr.awaited = self.hdr.awaited.saturating_sub(1);
		if self.hdr.awaited > 0 {
			return false;
		}
		let was_active = self.hdr.format.is_some();
		self.hdr.format.clone_from(&self.hdr.target);
		let active = self.hdr.format.is_some();
		if active != was_active {
			(self.report)(Event::Hdr(active));
		}
		true
	}

	fn give_up_hdr(&mut self, problem: &str) {
		log::warn!("HDR does not work here, so colors stay normal: {problem}");
		self.hdr.broken = true;
	}

	/// Shows mpv's picture. A new one waits for the moment it is due.
	fn draw(&mut self, new: bool) -> Result<(), String> {
		if self.hidden || self.hdr.awaited > 0 {
			// Keep the last picture while nobody sees it, or until mpv has the right colors. mpv
			// still has to hear that its picture was taken, or it would wait.
			self.renderer.skip();
			return Ok(());
		}
		let depth = if self.hdr.format.is_some() {
			Depth::High
		} else {
			Depth::Normal
		};
		if let Err(problem) = self.prepare_surface(depth) {
			if depth == Depth::Normal {
				return Err(problem);
			}
			self.give_up_hdr(&problem);
			// `decide_hdr` goes back to normal colors, and mpv's answer to that draws again.
			return Ok(());
		}
		let Some(surface) = &self.surface else {
			return Ok(());
		};
		self.renderer.draw(surface, new);
		let now = Instant::now();
		if new {
			self.pace = now - self.last_new;
			self.last_new = now;
		}
		self.screen.describe(self.size, self.hdr.format.as_ref());
		let picture = self.screen.follow_picture();
		surface.swap()?;
		match picture {
			// An earlier picture that is still underway is replaced by this one, and mpv only waits
			// for one.
			Some(picture) => {
				let limit = now + longest_way(self.pace);
				self.underway.get_or_insert((picture, limit));
			}
			None => self.renderer.shown(),
		}
		Ok(())
	}

	/// Makes the surface fit the window and the kind of colors.
	fn prepare_surface(&mut self, depth: Depth) -> Result<(), String> {
		match &mut self.surface {
			Some(surface) if surface.depth == depth => surface.resize(self.pixels),
			_ => {
				// A Wayland surface can only be drawn on in one way at a time.
				self.surface = None;
				// SAFETY: as in `start`.
				let surface = unsafe {
					let pointer = self.screen.surface_pointer();
					self.graphics.surface(pointer, self.pixels, depth)
				}?;
				self.surface = Some(surface);
			}
		}
		Ok(())
	}
}

/// mpv's drawing half. Needs OpenGL to be ready on this thread, also when it is dropped.
struct Renderer {
	context: *mut ffi::RenderContext,
	/// mpv has the address of this.
	_waker: Box<Waker>,
	/// Keeps the player alive for as long as it is drawn.
	_mpv: Mpv,
}

unsafe extern "C" fn wake(waker: *mut c_void) {
	// SAFETY: `Renderer` keeps the waker until mpv has forgotten its address.
	unsafe { &*waker.cast::<Waker>() }.wake();
}

fn param<T>(kind: std::ffi::c_int, data: &mut T) -> ffi::RenderParam {
	ffi::RenderParam {
		kind,
		data: std::ptr::from_mut(data).cast(),
	}
}

const LAST_PARAM: ffi::RenderParam = ffi::RenderParam {
	kind: ffi::RENDER_INVALID,
	data: null_mut(),
};

impl Renderer {
	fn new(mpv: &Mpv, display: &Display, waker: Waker) -> Result<Self, String> {
		let mut opengl = ffi::OpenGlInit {
			get_proc_address: egl::proc_address,
			context: null_mut(),
		};
		let mut params = [
			ffi::RenderParam {
				kind: ffi::RENDER_API_TYPE,
				data: c"opengl".as_ptr().cast_mut().cast(),
			},
			param(ffi::RENDER_OPENGL_INIT, &mut opengl),
			// Hardware decoding needs the connection to the desktop.
			ffi::RenderParam {
				kind: ffi::RENDER_WL_DISPLAY,
				data: display.0,
			},
			LAST_PARAM,
		];
		let mut context = null_mut();
		let waker = Box::new(waker);
		// SAFETY: the list ends with an invalid entry, as mpv expects, and an OpenGL context is
		// active on this thread. mpv only reads the list during the call.
		unsafe {
			let result =
				ffi::mpv_render_context_create(&mut context, mpv.handle(), params.as_mut_ptr());
			if result < 0 {
				return Err(format!("mpv can't draw here: {}", mpv::error_text(result)));
			}
			let data = std::ptr::from_ref(&*waker).cast_mut().cast();
			ffi::mpv_render_context_set_update_callback(context, Some(wake), data);
		}
		Ok(Self {
			context,
			_waker: waker,
			_mpv: mpv.clone(),
		})
	}

	/// Whether mpv has a picture that wasn't drawn yet.
	fn has_picture(&self) -> bool {
		// SAFETY: the context is valid and belongs to this thread.
		unsafe { ffi::mpv_render_context_update(self.context) & ffi::UPDATE_FRAME != 0 }
	}

	fn draw(&self, surface: &EglSurface, wait_until_due: bool) {
		let mut target = ffi::OpenGlFbo {
			fbo: 0,
			width: surface.size.0,
			height: surface.size.1,
			internal_format: 0,
		};
		// OpenGL counts from the bottom.
		let mut flip = 1;
		// The bits per color that mpv smooths steps for.
		let mut depth = match surface.depth {
			Depth::Normal => 8,
			Depth::High => 10,
		};
		let mut wait = std::ffi::c_int::from(wait_until_due);
		self.render(&mut [
			param(ffi::RENDER_OPENGL_FBO, &mut target),
			param(ffi::RENDER_FLIP_Y, &mut flip),
			param(ffi::RENDER_DEPTH, &mut depth),
			param(ffi::RENDER_BLOCK_FOR_TARGET_TIME, &mut wait),
			LAST_PARAM,
		]);
	}

	fn draw_offscreen(&self, offscreen: &Offscreen) {
		let mut target = ffi::OpenGlFbo {
			// `as` is safe: OpenGL counts these from 1.
			fbo: offscreen.framebuffer as std::ffi::c_int,
			width: offscreen.size.0,
			height: offscreen.size.1,
			internal_format: Offscreen::FORMAT as std::ffi::c_int,
		};
		let mut wait = 0;
		self.render(&mut [
			param(ffi::RENDER_OPENGL_FBO, &mut target),
			param(ffi::RENDER_BLOCK_FOR_TARGET_TIME, &mut wait),
			LAST_PARAM,
		]);
	}

	/// Takes mpv's picture without drawing it.
	fn skip(&self) {
		let mut skip = 1;
		self.render(&mut [param(ffi::RENDER_SKIP_RENDERING, &mut skip), LAST_PARAM]);
		// Otherwise mpv waits a while for it to be shown.
		self.shown();
	}

	fn render(&self, params: &mut [ffi::RenderParam]) {
		// SAFETY: the list ends with an invalid entry, and its values live in the caller. The
		// context belongs to this thread.
		let result = unsafe { ffi::mpv_render_context_render(self.context, params.as_mut_ptr()) };
		if result < 0 {
			log::warn!("mpv could not draw: {}", mpv::error_text(result));
		}
	}

	/// The picture is on the screen, or never will be.
	fn shown(&self) {
		// SAFETY: the context is valid and belongs to this thread.
		unsafe { ffi::mpv_render_context_report_swap(self.context) }
	}
}

impl Drop for Renderer {
	fn drop(&mut self) {
		// SAFETY: mpv stops using the waker's address before it is freed.
		unsafe {
			ffi::mpv_render_context_set_update_callback(self.context, None, null_mut());
			ffi::mpv_render_context_free(self.context);
		}
	}
}

/// The brightest light of the open video, from mpv's `video-params`. Gives 0 for normal video,
/// and `None` if nothing is known, as for a moment between two files.
pub fn video_peak(params: &serde_json::Value) -> Option<u32> {
	match params["gamma"].as_str()? {
		"" => None,
		"pq" | "hlg" => {
			let peak = params["max-luma"].as_f64().unwrap_or(0.0);
			// `as` is safe: the number is limited first.
			let limit = f64::from(desktop::PQ_MAXIMUM);
			Some(if peak >= 1.0 {
				peak.ceil().min(limit)
			} else {
				limit
			} as u32)
		}
		_ => Some(0),
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use serde_json::json;

	#[test]
	fn the_video_covers_partly_used_units() {
		let (place, pixels) = place(11.2, 80.0, 1269.6, 700.4, 1.0);
		assert_eq!(
			place,
			Place {
				x: 11,
				y: 80,
				width: 1259,
				height: 621
			}
		);
		assert_eq!(pixels, (1259, 621));
	}

	#[test]
	fn pixels_are_counted_between_rounded_edges() {
		// 11 * 1.45 = 15.95 and 111 * 1.45 = 160.95, so 145 pixels.
		let (_, pixels) = place(11.0, 0.0, 111.0, 10.0, 1.45);
		assert_eq!(pixels, (145, 15));
		// 1 * 1.45 = 1.45 and 4 * 1.45 = 5.8: one more than 3 * 1.45 = 4.35.
		let (_, pixels) = place(1.0, 0.0, 4.0, 10.0, 1.45);
		assert_eq!(pixels, (5, 15));
	}

	#[test]
	fn waiting_for_the_screen_leaves_time_for_the_next_picture() {
		let ms = Duration::from_millis;
		assert_eq!(longest_way(ms(40)), ms(20));
		assert_eq!(longest_way(ms(8)), ms(4));
		// After a pause.
		assert_eq!(longest_way(ms(60_000)), LONGEST_WAY);
	}

	#[test]
	fn hdr_needs_the_video_the_screen_and_the_user() {
		assert_eq!(hdr_peak(true, 4000, 1000), Some(1000));
		assert_eq!(hdr_peak(true, 600, 1000), Some(600));
		assert_eq!(hdr_peak(false, 4000, 1000), None);
		assert_eq!(hdr_peak(true, 0, 1000), None);
		assert_eq!(hdr_peak(true, 4000, 0), None);
	}

	#[test]
	fn reads_the_brightness_of_a_video() {
		assert_eq!(video_peak(&json!(null)), None);
		assert_eq!(video_peak(&json!({"gamma": ""})), None);
		assert_eq!(video_peak(&json!({"gamma": "bt.1886"})), Some(0));
		assert_eq!(
			video_peak(&json!({"gamma": "pq", "max-luma": 999.5})),
			Some(1000)
		);
		assert_eq!(video_peak(&json!({"gamma": "hlg"})), Some(10_000));
	}
}
