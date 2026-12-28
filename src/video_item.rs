// SPDX-License-Identifier: GPL-3.0-or-later

//! The only place where Rust talks to the C++ code in `cpp/`.

use std::ffi::CStr;

unsafe extern "C" {
    fn videous_register_video_item();
}

/// Makes the `MpvVideo` item available to QML and selects OpenGL drawing.
/// Call this after `QApp::new()`, because KDE can change the graphics system
/// while Qt starts, and before the QML creates the first window.
pub fn register() {
    // SAFETY: the function takes no arguments and only changes Qt's own
    // global settings. `main` calls it once, on the main thread.
    unsafe { videous_register_video_item() }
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
