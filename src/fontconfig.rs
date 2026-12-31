// SPDX-License-Identifier: GPL-3.0-or-later

//! Asks fontconfig, the library that knows the system's fonts, for the usual ones.

use std::ffi::{CStr, c_char};
use std::ptr::null_mut;

use fontconfig_sys as ffi;
use fontconfig_sys::constants::FC_FAMILY;

/// A description of a font, freed when dropped.
struct Pattern(*mut ffi::FcPattern);

impl Pattern {
	fn new(pattern: *mut ffi::FcPattern) -> Option<Self> {
		(!pattern.is_null()).then_some(Self(pattern))
	}
}

impl Drop for Pattern {
	fn drop(&mut self) {
		// SAFETY: it isn't null, and nothing else has it.
		unsafe { ffi::FcPatternDestroy(self.0) };
	}
}

/// The name of the font that the system uses for a kind such as `sans-serif` or `monospace`. The
/// same as `fc-match` prints.
pub fn usual_font(kind: &CStr) -> Option<String> {
	// SAFETY: the usual calls for a search, in the order that fontconfig asks for. A null
	// configuration stands for the system's. The name belongs to `found`, and is copied before
	// that is freed.
	unsafe {
		let wanted = Pattern::new(ffi::FcNameParse(kind.as_ptr().cast()))?;
		if ffi::FcConfigSubstitute(null_mut(), wanted.0, ffi::FcMatchPattern) == 0 {
			return None;
		}
		ffi::FcDefaultSubstitute(wanted.0);
		let mut result = ffi::FcResultNoMatch;
		let found = Pattern::new(ffi::FcFontMatch(null_mut(), wanted.0, &raw mut result))?;
		let mut name = null_mut();
		let result = ffi::FcPatternGetString(found.0, FC_FAMILY.as_ptr(), 0, &raw mut name);
		if result != ffi::FcResultMatch || name.is_null() {
			return None;
		}
		let name = CStr::from_ptr(name.cast::<c_char>()).to_str().ok()?;
		(!name.is_empty()).then(|| name.to_owned())
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	/// A system without any fonts has no answer, but then it has none for either.
	#[test]
	fn finds_the_real_names_of_the_usual_fonts() {
		let fonts = [c"sans-serif", c"monospace"].map(usual_font);
		assert_eq!(fonts[0].is_some(), fonts[1].is_some());
		for name in fonts.into_iter().flatten() {
			assert!(!["", "sans-serif", "monospace"].contains(&name.as_str()));
		}
	}
}
