// SPDX-License-Identifier: GPL-3.0-or-later

//! The only place where Rust talks to the C++ code in `cpp/`.

use std::ffi::CStr;
use std::path::Path;

unsafe extern "C" {
	fn videous_register_types();
}

/// Makes our C++ types available to QML and selects OpenGL drawing.
/// Call this after `QApp::new()`, because KDE can change the graphics system
/// while Qt starts, and before the QML creates the first window.
pub fn register() {
	// SAFETY: the function takes no arguments and only changes Qt's own
	// global settings. `main` calls it once, on the main thread.
	unsafe { videous_register_types() }
}

/// Only there while NVIDIA's own driver is loaded.
const NVIDIA_DRIVER: &str = "/proc/driver/nvidia/version";

/// On X11, makes Qt set up OpenGL in the way that suits the graphics card.
/// Call this before `QApp::new()`. It changes nothing on Wayland.
///
/// Qt prefers GLX there, but AMD and Intel cards can only show a decoded
/// picture without copying it (VA-API) through EGL. NVIDIA's driver keeps GLX,
/// because its older cards need that for the same thing (VDPAU).
pub fn choose_x11_opengl() {
	const VARIABLE: &str = "QT_XCB_GL_INTEGRATION";
	if std::env::var_os(VARIABLE).is_none() && !Path::new(NVIDIA_DRIVER).exists() {
		// SAFETY: `main` calls this before Qt starts, so there are no other
		// threads that could read the environment at the same time.
		unsafe { std::env::set_var(VARIABLE, "xcb_egl") }
	}
}

/// Makes numbers use a "." as the decimal point, which mpv requires.
///
/// Qt switches to the user's regional format when the app object is created,
/// so call this after `QApp::new()` and before the QML (and mpv) is loaded.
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
