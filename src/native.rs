// SPDX-License-Identifier: GPL-3.0-or-later

//! Settings of the whole process that mpv depends on.

use std::ffi::CStr;

/// Makes numbers use a "." as the decimal point, which mpv requires.
///
/// Call this before mpv starts.
pub fn use_c_number_format() -> Result<(), String> {
	// SAFETY: the text is a valid C string, and this runs on the main thread
	// during startup, before mpv's threads exist.
	let result = unsafe { libc::setlocale(libc::LC_NUMERIC, c"C".as_ptr()) };
	if result.is_null() {
		return Err("could not set LC_NUMERIC to \"C\"".to_owned());
	}
	// SAFETY: setlocale returned a non-null pointer to a C string.
	let active = unsafe { CStr::from_ptr(result) };
	if active == c"C" {
		Ok(())
	} else {
		Err(format!("LC_NUMERIC is {active:?}, but mpv needs \"C\""))
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn number_format_becomes_c() {
		assert_eq!(use_c_number_format(), Ok(()));
	}
}
