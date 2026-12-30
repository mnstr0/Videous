// SPDX-License-Identifier: GPL-3.0-or-later

//! Tools for working on Videous: `cargo xtask licenses`.

mod licenses;

use std::process::ExitCode;

fn main() -> ExitCode {
	let arguments = std::env::args().skip(1).collect::<Vec<_>>();
	if arguments != ["licenses"] {
		eprintln!(
			"Usage: cargo xtask licenses\n\n\
			 Writes assets/licenses/LICENSE-rust-crates. Run it after changing Cargo.lock."
		);
		return ExitCode::from(2);
	}
	match licenses::update() {
		Ok(()) => ExitCode::SUCCESS,
		Err(error) => {
			eprintln!("{error}");
			ExitCode::FAILURE
		}
	}
}
