// SPDX-License-Identifier: GPL-3.0-or-later

//! OpenGL for a Wayland surface, through the system's EGL library. mpv does the actual drawing.

use std::ffi::{CStr, c_char, c_int, c_void};
use std::ptr::{null, null_mut};

type Raw = *mut c_void;

const EXTENSIONS: c_int = 0x3055;
const NONE: c_int = 0x3038;
const SURFACE_TYPE: c_int = 0x3033;
const WINDOW_BIT: c_int = 0x0004;
const RENDERABLE_TYPE: c_int = 0x3040;
const OPENGL_BIT: c_int = 0x0008;
const OPENGL_ES3_BIT: c_int = 0x0040;
const RED_SIZE: c_int = 0x3024;
const GREEN_SIZE: c_int = 0x3023;
const BLUE_SIZE: c_int = 0x3022;
const ALPHA_SIZE: c_int = 0x3021;
const COLOR_COMPONENT_TYPE: c_int = 0x3339;
const COLOR_COMPONENT_FLOAT: c_int = 0x333B;
const CONTEXT_MAJOR_VERSION: c_int = 0x3098;
const CONTEXT_MINOR_VERSION: c_int = 0x30FB;
const OPENGL_API: u32 = 0x30A2;
const OPENGL_ES_API: u32 = 0x30A0;
const PLATFORM_WAYLAND: u32 = 0x31D8;

#[link(name = "EGL")]
unsafe extern "C" {
	fn eglGetPlatformDisplay(platform: u32, native: *mut c_void, attributes: *const isize) -> Raw;
	fn eglInitialize(display: Raw, major: *mut c_int, minor: *mut c_int) -> u32;
	fn eglQueryString(display: Raw, name: c_int) -> *const c_char;
	fn eglBindAPI(api: u32) -> u32;
	fn eglChooseConfig(
		display: Raw,
		attributes: *const c_int,
		configs: *mut Raw,
		size: c_int,
		count: *mut c_int,
	) -> u32;
	fn eglGetConfigAttrib(display: Raw, config: Raw, name: c_int, value: *mut c_int) -> u32;
	fn eglCreateContext(display: Raw, config: Raw, share: Raw, attributes: *const c_int) -> Raw;
	fn eglDestroyContext(display: Raw, context: Raw) -> u32;
	fn eglCreateWindowSurface(
		display: Raw,
		config: Raw,
		window: *mut c_void,
		attributes: *const c_int,
	) -> Raw;
	fn eglDestroySurface(display: Raw, surface: Raw) -> u32;
	fn eglMakeCurrent(display: Raw, draw: Raw, read: Raw, context: Raw) -> u32;
	fn eglSwapInterval(display: Raw, interval: c_int) -> u32;
	fn eglSwapBuffers(display: Raw, surface: Raw) -> u32;
	fn eglGetProcAddress(name: *const c_char) -> Raw;
	fn eglGetError() -> c_int;
}

#[link(name = "wayland-egl")]
unsafe extern "C" {
	fn wl_egl_window_create(surface: *mut c_void, width: c_int, height: c_int) -> Raw;
	fn wl_egl_window_resize(window: Raw, width: c_int, height: c_int, x: c_int, y: c_int);
	fn wl_egl_window_destroy(window: Raw);
}

/// Finds an OpenGL function for mpv.
pub unsafe extern "C" fn proc_address(_: *mut c_void, name: *const c_char) -> *mut c_void {
	// SAFETY: mpv passes a valid name.
	unsafe { eglGetProcAddress(name) }
}

fn problem(what: &str) -> String {
	// SAFETY: always allowed.
	format!("{what} (EGL error {:#x})", unsafe { eglGetError() })
}

/// How finely a surface tells brightness steps apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Depth {
	/// 8 bits per color, for normal video.
	Normal,
	/// 10 or 16 bits per color. HDR needs them, or smooth areas would show edges.
	High,
}

/// OpenGL, ready to draw. It belongs to the thread that made it.
pub struct Graphics {
	display: Raw,
	context: Raw,
	gles: bool,
	/// The context fits surfaces of every depth.
	any_depth: bool,
}

/// What a Wayland surface shows, drawn with OpenGL.
pub struct EglSurface {
	display: Raw,
	window: Raw,
	surface: Raw,
	pub size: (i32, i32),
	pub depth: Depth,
}

impl Graphics {
	/// # Safety
	/// `display` must be a valid `wl_display` that outlives this.
	pub unsafe fn new(display: *mut c_void) -> Result<Self, String> {
		// SAFETY: plain EGL calls in the usual order, with lists that end in NONE.
		unsafe {
			let display = eglGetPlatformDisplay(PLATFORM_WAYLAND, display, null());
			if display.is_null() || eglInitialize(display, null_mut(), null_mut()) == 0 {
				return Err(problem("The graphics driver could not be started"));
			}
			let extensions = eglQueryString(display, EXTENSIONS);
			let any_depth = !extensions.is_null()
				&& CStr::from_ptr(extensions)
					.to_string_lossy()
					.split(' ')
					.any(|name| name == "EGL_KHR_no_config_context");

			// mpv works best with OpenGL 3.3. Older drivers may only have less.
			for (gles, major, minor) in [(false, 3, 3), (false, 3, 0), (true, 3, 0)] {
				if eglBindAPI(if gles { OPENGL_ES_API } else { OPENGL_API }) == 0 {
					continue;
				}
				let config = if any_depth {
					null_mut()
				} else {
					match find_config(display, gles, Depth::Normal) {
						Some(config) => config,
						None => continue,
					}
				};
				let version = [
					CONTEXT_MAJOR_VERSION,
					major,
					CONTEXT_MINOR_VERSION,
					minor,
					NONE,
				];
				let context = eglCreateContext(display, config, null_mut(), version.as_ptr());
				if !context.is_null() {
					return Ok(Self {
						display,
						context,
						gles,
						any_depth,
					});
				}
			}
			Err(problem("OpenGL is not available"))
		}
	}

	/// Starts drawing on a surface.
	///
	/// # Safety
	/// `surface` must be a valid `wl_surface` that outlives the result, and nothing else may
	/// draw on it.
	pub unsafe fn surface(
		&self,
		surface: *mut c_void,
		size: (i32, i32),
		depth: Depth,
	) -> Result<EglSurface, String> {
		if depth == Depth::High && !self.any_depth {
			return Err("The graphics driver can't mix color depths".to_owned());
		}
		// SAFETY: the caller promises that the surface is valid. `EglSurface` frees the rest,
		// also when this returns early.
		unsafe {
			let config = find_config(self.display, self.gles, depth)
				.ok_or("The graphics driver has no surface with enough colors")?;
			let window = wl_egl_window_create(surface, size.0, size.1);
			let egl = EglSurface {
				display: self.display,
				window,
				surface: eglCreateWindowSurface(self.display, config, window, null()),
				size,
				depth,
			};
			if egl.surface.is_null() {
				return Err(problem("The video area could not be created"));
			}
			self.use_surface(&egl)?;
			// Never wait for the screen. mpv knows when each picture is due, and the desktop shows
			// the newest one.
			eglSwapInterval(self.display, 0);
			Ok(egl)
		}
	}

	/// Makes OpenGL draw on this surface.
	fn use_surface(&self, surface: &EglSurface) -> Result<(), String> {
		// SAFETY: both belong to the same display and are valid.
		let worked =
			unsafe { eglMakeCurrent(self.display, surface.surface, surface.surface, self.context) };
		if worked == 0 {
			return Err(problem("The video area could not be used"));
		}
		Ok(())
	}
}

impl Drop for Graphics {
	fn drop(&mut self) {
		// The display stays open, as the window may draw through it too.
		// SAFETY: nothing uses the context any more.
		unsafe {
			eglMakeCurrent(self.display, null_mut(), null_mut(), null_mut());
			eglDestroyContext(self.display, self.context);
		}
	}
}

impl EglSurface {
	/// Has an effect from the next picture on.
	pub fn resize(&mut self, size: (i32, i32)) {
		if self.size != size {
			self.size = size;
			// SAFETY: the window is valid until this is dropped.
			unsafe { wl_egl_window_resize(self.window, size.0, size.1, 0, 0) }
		}
	}

	/// Hands the finished picture to the desktop.
	pub fn swap(&self) -> Result<(), String> {
		// SAFETY: the surface is valid until this is dropped.
		if unsafe { eglSwapBuffers(self.display, self.surface) } == 0 {
			return Err(problem("The picture could not be shown"));
		}
		Ok(())
	}
}

impl Drop for EglSurface {
	fn drop(&mut self) {
		// SAFETY: EGL keeps a surface alive while it is in use, so the context has to let go of
		// it first. Nothing uses the window afterwards.
		unsafe {
			eglMakeCurrent(self.display, null_mut(), null_mut(), null_mut());
			if !self.surface.is_null() {
				eglDestroySurface(self.display, self.surface);
			}
			if !self.window.is_null() {
				wl_egl_window_destroy(self.window);
			}
		}
	}
}

/// Finds a kind of surface with exactly the bits asked for. EGL also lists those with more.
///
/// # Safety
/// `display` must be an initialized EGL display.
unsafe fn find_config(display: Raw, gles: bool, depth: Depth) -> Option<Raw> {
	// NVIDIA's driver has no 10 bits on Wayland, but it does have 16.
	let kinds: &[(c_int, bool)] = match depth {
		Depth::Normal => &[(8, false)],
		Depth::High => &[(10, false), (16, true)],
	};
	kinds.iter().find_map(|&(bits, float)| {
		let mut wanted = vec![
			SURFACE_TYPE,
			WINDOW_BIT,
			RENDERABLE_TYPE,
			if gles { OPENGL_ES3_BIT } else { OPENGL_BIT },
			RED_SIZE,
			bits,
			GREEN_SIZE,
			bits,
			BLUE_SIZE,
			bits,
		];
		if float {
			// Older drivers don't know this word, and have no such surfaces.
			wanted.extend([COLOR_COMPONENT_TYPE, COLOR_COMPONENT_FLOAT]);
		}
		wanted.push(NONE);
		// SAFETY: the list ends in NONE, and `configs` has room for `count` entries.
		unsafe {
			let mut count = 0;
			if eglChooseConfig(display, wanted.as_ptr(), null_mut(), 0, &mut count) == 0 {
				return None;
			}
			let mut configs = vec![null_mut(); usize::try_from(count).ok()?];
			eglChooseConfig(
				display,
				wanted.as_ptr(),
				configs.as_mut_ptr(),
				count,
				&mut count,
			);
			configs.truncate(usize::try_from(count).ok()?);
			let read = |config: Raw, name| {
				let mut value = 0;
				eglGetConfigAttrib(display, config, name, &mut value);
				value
			};
			configs.retain(|config| read(*config, RED_SIZE) == bits);
			// Without opacity, if there is a choice: nothing should shine through the video.
			configs
				.iter()
				.copied()
				.find(|config| read(*config, ALPHA_SIZE) == 0)
				.or_else(|| configs.first().copied())
		}
	})
}

const FRAMEBUFFER: u32 = 0x8D40;
const RENDERBUFFER: u32 = 0x8D41;
const COLOR_ATTACHMENT0: u32 = 0x8CE0;
const FRAMEBUFFER_COMPLETE: u32 = 0x8CD5;
const RGBA8: u32 = 0x8058;
const RGBA: u32 = 0x1908;
const UNSIGNED_BYTE: u32 = 0x1401;

/// The OpenGL functions that `Offscreen` needs. mpv finds its own.
struct Functions {
	gen_framebuffers: unsafe extern "C" fn(c_int, *mut u32),
	bind_framebuffer: unsafe extern "C" fn(u32, u32),
	check_framebuffer_status: unsafe extern "C" fn(u32) -> u32,
	gen_renderbuffers: unsafe extern "C" fn(c_int, *mut u32),
	bind_renderbuffer: unsafe extern "C" fn(u32, u32),
	renderbuffer_storage: unsafe extern "C" fn(u32, u32, c_int, c_int),
	framebuffer_renderbuffer: unsafe extern "C" fn(u32, u32, u32, u32),
	read_pixels: unsafe extern "C" fn(c_int, c_int, c_int, c_int, u32, u32, *mut c_void),
}

/// # Safety
/// `F` must be the type of the OpenGL function with this name.
unsafe fn function<F: Copy>(name: &CStr) -> Result<F, String> {
	const { assert!(size_of::<F>() == size_of::<Raw>()) };
	// SAFETY: the name ends with a zero byte. A function pointer is as large as any other, and
	// the caller knows its type.
	unsafe {
		let address = eglGetProcAddress(name.as_ptr());
		if address.is_null() {
			return Err(format!("OpenGL has no {}", name.to_string_lossy()));
		}
		Ok(std::mem::transmute_copy(&address))
	}
}

/// A picture in the graphics card's memory that no window shows. It is freed together with its
/// `Graphics`.
pub struct Offscreen<'a> {
	functions: Functions,
	pub framebuffer: u32,
	renderbuffer: u32,
	pub size: (i32, i32),
	_graphics: &'a Graphics,
}

impl<'a> Offscreen<'a> {
	pub const FORMAT: u32 = RGBA8;

	/// Makes OpenGL usable on this thread without a surface.
	pub fn new(graphics: &'a Graphics) -> Result<Self, String> {
		// SAFETY: the types are those of the OpenGL standard. The context is active before the
		// functions are used, and each of the two numbers has room for one name.
		unsafe {
			let (display, context) = (graphics.display, graphics.context);
			if eglMakeCurrent(display, null_mut(), null_mut(), context) == 0 {
				return Err(problem("OpenGL can't draw without a window"));
			}
			let functions = Functions {
				gen_framebuffers: function(c"glGenFramebuffers")?,
				bind_framebuffer: function(c"glBindFramebuffer")?,
				check_framebuffer_status: function(c"glCheckFramebufferStatus")?,
				gen_renderbuffers: function(c"glGenRenderbuffers")?,
				bind_renderbuffer: function(c"glBindRenderbuffer")?,
				renderbuffer_storage: function(c"glRenderbufferStorage")?,
				framebuffer_renderbuffer: function(c"glFramebufferRenderbuffer")?,
				read_pixels: function(c"glReadPixels")?,
			};
			let (mut framebuffer, mut renderbuffer) = (0, 0);
			(functions.gen_framebuffers)(1, &mut framebuffer);
			(functions.gen_renderbuffers)(1, &mut renderbuffer);
			Ok(Self {
				functions,
				framebuffer,
				renderbuffer,
				size: (0, 0),
				_graphics: graphics,
			})
		}
	}

	pub fn resize(&mut self, size: (i32, i32)) -> Result<(), String> {
		if self.size == size {
			return Ok(());
		}
		let gl = &self.functions;
		// SAFETY: both names are valid, and the context is active on this thread, as
		// `Graphics` can't leave it.
		let status = unsafe {
			(gl.bind_renderbuffer)(RENDERBUFFER, self.renderbuffer);
			(gl.renderbuffer_storage)(RENDERBUFFER, RGBA8, size.0, size.1);
			(gl.bind_renderbuffer)(RENDERBUFFER, 0);
			(gl.bind_framebuffer)(FRAMEBUFFER, self.framebuffer);
			(gl.framebuffer_renderbuffer)(
				FRAMEBUFFER,
				COLOR_ATTACHMENT0,
				RENDERBUFFER,
				self.renderbuffer,
			);
			let status = (gl.check_framebuffer_status)(FRAMEBUFFER);
			(gl.bind_framebuffer)(FRAMEBUFFER, 0);
			status
		};
		if status != FRAMEBUFFER_COMPLETE {
			return Err(format!("OpenGL can't draw into memory ({status:#x})"));
		}
		self.size = size;
		Ok(())
	}

	/// Copies the picture: blue, green, red and opacity of each pixel, from the top left.
	pub fn read(&self) -> Vec<u8> {
		let (width, height) = self.size;
		let pixels = width.unsigned_abs() as usize * height.unsigned_abs() as usize;
		let mut bytes = vec![0_u8; pixels * 4];
		let gl = &self.functions;
		// SAFETY: the list has room for four bytes for each pixel, which leaves no gaps between
		// the rows.
		unsafe {
			(gl.bind_framebuffer)(FRAMEBUFFER, self.framebuffer);
			let to = bytes.as_mut_ptr().cast();
			(gl.read_pixels)(0, 0, width, height, RGBA, UNSIGNED_BYTE, to);
			(gl.bind_framebuffer)(FRAMEBUFFER, 0);
		}
		// OpenGL ES can only give red first.
		for pixel in bytes.as_chunks_mut::<4>().0 {
			pixel.swap(0, 2);
			pixel[3] = 255;
		}
		bytes
	}
}
