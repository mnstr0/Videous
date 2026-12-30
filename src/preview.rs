// SPDX-License-Identifier: GPL-3.0-or-later

//! The pictures above the seek bar: when to ask for them, and the latest one.

use std::sync::Arc;
use std::time::Duration;

use gpui::{Context, RenderImage, Task};
use image::{Frame, RgbaImage};

use crate::settings;
use crate::state::AppState;
use crate::video::preview::{Event, Picture};

/// While the mouse moves there is a quick picture this often.
const MOVE_TIME: Duration = Duration::from_millis(50);
/// Once it has rested this long, there is an exact one.
const REST_TIME: Duration = Duration::from_millis(200);

#[derive(Default)]
pub struct Previews {
	pub picture: Option<Arc<RenderImage>>,
	/// The second player was started, and can open files.
	started: bool,
	ready: bool,
	failed: bool,
	/// The file it has open, or empty.
	path: String,
	/// The time to show, in seconds.
	time: f64,
	moving: Option<Task<()>>,
	resting: Option<Task<()>>,
}

/// The width and height of a picture for a video that is `aspect` times as wide as it is high.
/// Tall videos get a narrower picture instead of a huge one.
fn size(width: f32, aspect: f32) -> (f32, f32) {
	let height = (width / aspect).min(width);
	((height * aspect).round().max(1.0), height.round().max(1.0))
}

impl AppState {
	/// How large the picture above the seek bar is, or `None` if there is none.
	pub fn preview_size(&self) -> Option<(f32, f32)> {
		let shown = self.settings.show_preview
			&& !self.previews.failed
			&& self.player.has_moving_picture()
			&& self.player.aspect > 0.0;
		shown.then(|| {
			size(
				self.settings.preview_width as f32,
				self.player.aspect as f32,
			)
		})
	}

	/// The seek bar shows this time, on a screen with `scale` pixels per unit. Nothing is loaded
	/// before the first call.
	pub fn preview_at(&mut self, time: f64, scale: f32, cx: &mut Context<Self>) {
		let Some((width, height)) = self.preview_size() else {
			return;
		};
		let previews = &mut self.previews;
		if !previews.started {
			previews.started = true;
			let reports = self.preview_reports();
			let result = self.video_mut().map(|video| video.start_preview(reports));
			if let Some(Err(problem)) = result {
				self.follow_preview(Event::Failed(problem), cx);
			}
		}
		let new_time = self.previews.time != time;
		self.previews.time = time;
		if !self.previews.ready {
			return;
		}
		let Some(player) = self.video.as_ref().and_then(|video| video.preview()) else {
			return;
		};
		// `as` is safe for sizes: it stops at the largest number.
		player.set_size(
			(width * scale).round() as u32,
			(height * scale).round() as u32,
		);
		if self.previews.path != self.player.path {
			let decoding = settings::hwdec(&self.settings.hardware_decoding);
			player.open(&self.player.path, time, decoding);
			self.previews.path.clone_from(&self.player.path);
			self.show_picture(None, cx);
		} else if new_time {
			if self.previews.moving.is_none() {
				self.previews.moving = Some(cx.spawn(async move |this, cx| {
					cx.background_executor().timer(MOVE_TIME).await;
					let _ = this.update(cx, |state, _| {
						state.previews.moving = None;
						state.seek_preview(false);
					});
				}));
			}
			self.rest_preview(cx);
		}
	}

	/// Asks for an exact picture soon. Starts to count again on every call.
	fn rest_preview(&mut self, cx: &mut Context<Self>) {
		self.previews.resting = Some(cx.spawn(async move |this, cx| {
			cx.background_executor().timer(REST_TIME).await;
			let _ = this.update(cx, |state, _| {
				state.previews.moving = None;
				state.seek_preview(true);
			});
		}));
	}

	fn seek_preview(&self, exact: bool) {
		if let Some(player) = self.video.as_ref().and_then(|video| video.preview())
			&& !self.previews.path.is_empty()
		{
			player.seek(self.previews.time, exact);
		}
	}

	/// Handles what the second player reports.
	pub fn follow_preview(&mut self, event: Event, cx: &mut Context<Self>) {
		match event {
			Event::Ready => self.previews.ready = true,
			// The mouse may have moved on in the meantime.
			Event::Opened => return self.rest_preview(cx),
			Event::Picture(picture) => {
				// One may still be on its way after the file was closed.
				if self.previews.path == self.player.path {
					self.show_picture(image(picture), cx);
				}
			}
			Event::Failed(problem) => {
				log::warn!("no preview pictures: {problem}");
				self.previews.failed = true;
			}
		}
		cx.notify();
	}

	fn show_picture(&mut self, picture: Option<Arc<RenderImage>>, cx: &mut Context<Self>) {
		if let Some(old) = std::mem::replace(&mut self.previews.picture, picture) {
			// GPUI keeps every picture on the graphics card until it is told not to.
			cx.drop_image(old, None);
		}
	}

	/// Closes the file in the second player if nothing plays any more, or if there are no
	/// pictures to show.
	pub fn close_unused_preview(&mut self, cx: &mut Context<Self>) {
		let used = self.player.has_file() && self.settings.show_preview;
		if used || self.previews.path.is_empty() {
			return;
		}
		self.previews.path.clear();
		self.previews.moving = None;
		self.previews.resting = None;
		if let Some(player) = self.video.as_ref().and_then(|video| video.preview()) {
			player.close_file();
		}
		self.show_picture(None, cx);
	}
}

fn image(picture: Picture) -> Option<Arc<RenderImage>> {
	// GPUI wants blue first, whatever the name of the type says.
	let pixels = RgbaImage::from_raw(picture.width, picture.height, picture.pixels)?;
	Some(Arc::new(RenderImage::new(vec![Frame::new(pixels)])))
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn pictures_have_the_shape_of_the_video() {
		assert_eq!(size(240.0, 16.0 / 9.0), (240.0, 135.0));
		assert_eq!(size(240.0, 1.0), (240.0, 240.0));
		// A phone held upright.
		assert_eq!(size(240.0, 9.0 / 16.0), (135.0, 240.0));
	}
}
