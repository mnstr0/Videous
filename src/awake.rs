// SPDX-License-Identifier: GPL-3.0-or-later

//! Keeps the computer awake while a file plays, and the screen on while there is something to
//! watch.
//!
//! GPUI can do half of this: it asks the desktop not to sleep, but lets the screen turn off. So
//! this asks the desktop's portal for both itself. The desktop takes everything back when the
//! program ends, also after a crash.

use ashpd::desktop::Request;
use ashpd::desktop::inhibit::{InhibitFlags, InhibitOptions, InhibitProxy};
use futures::StreamExt;
use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use gpui::BackgroundExecutor;

use crate::player::Player;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Need {
	#[default]
	Nothing,
	/// For music: the screen may turn off.
	Computer,
	ComputerAndScreen,
}

impl Need {
	fn new(playing: bool, moving_picture: bool, sound: bool) -> Self {
		match (playing, moving_picture, sound) {
			(true, true, _) => Self::ComputerAndScreen,
			(true, false, true) => Self::Computer,
			_ => Self::Nothing,
		}
	}
}

pub struct Awake {
	asked: Need,
	needs: UnboundedSender<Need>,
}

impl Awake {
	pub fn new(executor: &BackgroundExecutor) -> Self {
		let (needs, incoming) = unbounded();
		// The desktop may take a moment to answer, so the window doesn't wait for it.
		executor.spawn(follow(incoming)).detach();
		Self {
			asked: Need::Nothing,
			needs,
		}
	}

	/// Call this every second. That is often enough, and skips the short pauses between two
	/// files and while the position is dragged.
	pub fn follow(&mut self, player: &Player) {
		let need = Need::new(
			player.playing(),
			player.has_moving_picture(),
			player.has_sound(),
		);
		if need != self.asked {
			self.asked = need;
			let _ = self.needs.unbounded_send(need);
		}
	}
}

/// Asks the desktop for one need after the other, and takes back the one before.
async fn follow(mut needs: UnboundedReceiver<Need>) {
	let mut held: Option<Request<()>> = None;
	while let Some(mut need) = needs.next().await {
		// Only the latest matters.
		while let Ok(newer) = needs.try_recv() {
			need = newer;
		}
		// The new one comes first, so there is no gap between two files.
		let new = match ask(need).await {
			Ok(request) => request,
			Err(error) => {
				log::warn!("cannot keep the computer awake: {error}");
				None
			}
		};
		if let Some(old) = std::mem::replace(&mut held, new)
			&& let Err(error) = old.close().await
		{
			log::warn!("cannot let the computer sleep again: {error}");
		}
	}
}

async fn ask(need: Need) -> ashpd::Result<Option<Request<()>>> {
	let (flags, reason) = match need {
		Need::Nothing => return Ok(None),
		Need::Computer => (InhibitFlags::Suspend.into(), "Playing music"),
		Need::ComputerAndScreen => (
			InhibitFlags::Suspend | InhibitFlags::Idle,
			"Playing a video",
		),
	};
	let options = InhibitOptions::default().set_reason(reason);
	let request = InhibitProxy::new()
		.await?
		.inhibit(None, flags, options)
		.await?;
	request.response()?;
	Ok(Some(request))
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn only_a_playing_video_keeps_the_screen_on() {
		assert_eq!(Need::new(true, true, true), Need::ComputerAndScreen);
		assert_eq!(Need::new(true, true, false), Need::ComputerAndScreen);
		assert_eq!(Need::new(true, false, true), Need::Computer);
		// A photo.
		assert_eq!(Need::new(true, false, false), Need::Nothing);
		assert_eq!(Need::new(false, true, true), Need::Nothing);
	}
}
