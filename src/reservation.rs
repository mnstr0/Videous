// SPDX-License-Identifier: GPL-3.0-or-later
// Adapted from Audious (crates/audious-core/src/exclusive.rs),
// Copyright (c) 2026 mnstr0, Apache-2.0.

//! Asks PipeWire to let go of a sound card, so that mpv can open it directly.
//!
//! Programs agree on who may open a card through names on the desktop's message bus (D-Bus):
//! whoever has `org.freedesktop.ReserveDevice1.Audio2` has card 2. The bus takes the name back
//! when a program ends, also after a crash.

use std::time::Duration;

use zbus::fdo::RequestNameFlags;
use zbus::{Connection, Error, Proxy};

const INTERFACE: &str = "org.freedesktop.ReserveDevice1";

/// The window waits for the answers, so don't give a stuck program too long.
const TIMEOUT: Duration = Duration::from_secs(1);

/// The program that has the card gives it to anyone with a higher number than its own.
/// PipeWire's is -20, and music players use the highest, as we do.
const PRIORITY: i32 = i32::MAX;

/// What other programs see when they ask about a card we have.
struct Owner {
	device_name: String,
}

#[zbus::interface(name = "org.freedesktop.ReserveDevice1")]
impl Owner {
	/// Another program wants the card. The answer is no: it goes back when the file is paused or
	/// closed.
	#[allow(clippy::unused_self)]
	fn request_release(&self, _priority: i32) -> bool {
		false
	}

	#[zbus(property)]
	fn priority(&self) -> i32 {
		PRIORITY
	}

	#[zbus(property)]
	fn application_name(&self) -> String {
		"Videous".to_owned()
	}

	#[zbus(property)]
	fn application_device_name(&self) -> String {
		self.device_name.clone()
	}
}

/// A card that is ours until this is dropped.
pub struct Reservation {
	/// Nothing on a system without a message bus, where nobody else can have the card either.
	bus: Option<(Connection, String)>,
}

impl Reservation {
	/// Takes card number `card`, or says what went wrong. The other program may need a moment
	/// to close the card after this. `name` is only for messages.
	pub fn take(card: u32, name: &str) -> Result<Self, String> {
		zbus::block_on(reserve(card, name))
	}
}

impl Drop for Reservation {
	fn drop(&mut self) {
		// Now, and not whenever the connection is done closing, because PipeWire opens the card
		// again as soon as the name is free.
		if let Some((connection, service)) = &self.bus
			&& let Err(error) = zbus::block_on(connection.release_name(service.as_str()))
		{
			log::warn!("cannot give back {service}: {error}");
		}
	}
}

async fn reserve(card: u32, name: &str) -> Result<Reservation, String> {
	let service = format!("{INTERFACE}.Audio{card}");
	let path = format!("/org/freedesktop/ReserveDevice1/Audio{card}");
	let owner = Owner {
		device_name: name.to_owned(),
	};
	let failed = |error: Error| {
		log::warn!("cannot reserve {service}: {error}");
		format!("{name} could not be reserved")
	};
	let connection = match zbus::connection::Builder::session()
		.map(|builder| builder.method_timeout(TIMEOUT))
		.and_then(|builder| builder.serve_at(path.as_str(), owner))
	{
		Ok(builder) => builder.build().await,
		Err(error) => Err(error),
	};
	let connection = match connection {
		Ok(connection) => connection,
		Err(error) => {
			log::warn!("no message bus: {error}");
			return Ok(Reservation { bus: None });
		}
	};
	let alone = RequestNameFlags::DoNotQueue;
	match connection
		.request_name_with_flags(service.as_str(), alone.into())
		.await
	{
		Ok(_) => {}
		Err(Error::NameTaken) => {
			if !ask_to_release(&connection, &service, &path).await {
				let owner = owner_name(&connection, &service, &path).await;
				return Err(format!("{name} is in use by {owner}"));
			}
			let flags = alone | RequestNameFlags::ReplaceExisting;
			connection
				.request_name_with_flags(service.as_str(), flags)
				.await
				.map_err(failed)?;
		}
		Err(error) => return Err(failed(error)),
	}
	Ok(Reservation {
		bus: Some((connection, service)),
	})
}

async fn ask_to_release(connection: &Connection, service: &str, path: &str) -> bool {
	let reply = connection
		.call_method(
			Some(service),
			path,
			Some(INTERFACE),
			"RequestRelease",
			&PRIORITY,
		)
		.await;
	match reply.and_then(|reply| reply.body().deserialize::<bool>()) {
		Ok(released) => released,
		Err(error) => {
			log::warn!("{service} does not answer: {error}");
			false
		}
	}
}

async fn owner_name(connection: &Connection, service: &str, path: &str) -> String {
	let name = async {
		let proxy = Proxy::new(connection, service, path, INTERFACE).await?;
		proxy.get_property::<String>("ApplicationName").await
	};
	name.await
		.ok()
		.filter(|name| !name.is_empty())
		.unwrap_or_else(|| "another program".to_owned())
}

#[cfg(test)]
mod tests {
	use super::*;

	/// No computer has this many cards, so no real one changes hands.
	const CARD: u32 = 9_999;

	/// Stands in for PipeWire, or for a player that keeps the card.
	struct Other {
		gives: bool,
	}

	#[zbus::interface(name = "org.freedesktop.ReserveDevice1")]
	impl Other {
		fn request_release(&self, priority: i32) -> bool {
			assert_eq!(priority, PRIORITY);
			self.gives
		}

		#[zbus(property)]
		fn application_name(&self) -> String {
			"Other Player".to_owned()
		}
	}

	fn other(card: u32, gives: bool) -> Connection {
		let path = format!("/org/freedesktop/ReserveDevice1/Audio{card}");
		zbus::block_on(async {
			let connection = zbus::connection::Builder::session()
				.and_then(|builder| builder.serve_at(path, Other { gives }))
				.expect("there is a message bus")
				.build()
				.await
				.expect("the message bus works");
			let flags = RequestNameFlags::AllowReplacement | RequestNameFlags::DoNotQueue;
			connection
				.request_name_with_flags(format!("{INTERFACE}.Audio{card}"), flags)
				.await
				.expect("nobody has the card");
			connection
		})
	}

	#[test]
	#[ignore = "needs a message bus: dbus-run-session cargo test reservation -- --ignored"]
	fn a_card_changes_hands() {
		// Nobody has it. Then it is ours, and nobody else's.
		let ours = Reservation::take(CARD, "Card").expect("the card is free");
		let refused = Reservation::take(CARD, "Card").err();
		assert_eq!(refused.as_deref(), Some("Card is in use by Videous"));
		drop(ours);

		let server = other(CARD, true);
		let ours = Reservation::take(CARD, "Card").expect("the other one gives it");
		drop(ours);
		drop(server);

		let _player = other(CARD + 1, false);
		let refused = Reservation::take(CARD + 1, "Card").err();
		assert_eq!(refused.as_deref(), Some("Card is in use by Other Player"));
	}
}
