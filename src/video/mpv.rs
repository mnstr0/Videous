// SPDX-License-Identifier: GPL-3.0-or-later

//! The parts of libmpv that we use, wrapped so that the rest of the app needs no `unsafe`.
//!
//! mpv runs on threads of its own. We send it commands without waiting for them, and a thread
//! here passes on what it reports back.

use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;

use serde_json::{Map, Value};

/// The names and numbers of mpv's C headers (`client.h`, `render.h` and `render_gl.h`).
pub mod ffi {
	use super::{c_char, c_int, c_void};

	pub const FORMAT_STRING: c_int = 1;
	pub const FORMAT_FLAG: c_int = 3;
	pub const FORMAT_INT64: c_int = 4;
	pub const FORMAT_DOUBLE: c_int = 5;
	pub const FORMAT_NODE: c_int = 6;
	pub const FORMAT_NODE_ARRAY: c_int = 7;
	pub const FORMAT_NODE_MAP: c_int = 8;

	pub const EVENT_SHUTDOWN: c_int = 1;
	pub const EVENT_GET_PROPERTY_REPLY: c_int = 3;
	pub const EVENT_SET_PROPERTY_REPLY: c_int = 4;
	pub const EVENT_COMMAND_REPLY: c_int = 5;
	pub const EVENT_END_FILE: c_int = 7;
	pub const EVENT_PROPERTY_CHANGE: c_int = 22;

	pub const END_FILE_ERROR: c_int = 4;

	pub const RENDER_INVALID: c_int = 0;
	pub const RENDER_API_TYPE: c_int = 1;
	pub const RENDER_OPENGL_INIT: c_int = 2;
	pub const RENDER_OPENGL_FBO: c_int = 3;
	pub const RENDER_FLIP_Y: c_int = 4;
	pub const RENDER_DEPTH: c_int = 5;
	pub const RENDER_WL_DISPLAY: c_int = 9;
	pub const RENDER_BLOCK_FOR_TARGET_TIME: c_int = 12;
	pub const RENDER_SKIP_RENDERING: c_int = 13;
	pub const UPDATE_FRAME: u64 = 1;

	#[repr(C)]
	pub struct Handle {
		_private: [u8; 0],
	}

	#[repr(C)]
	pub struct RenderContext {
		_private: [u8; 0],
	}

	#[repr(C)]
	#[derive(Clone, Copy)]
	pub union NodeValue {
		pub string: *const c_char,
		pub flag: c_int,
		pub int64: i64,
		pub double: f64,
		pub list: *const NodeList,
	}

	#[repr(C)]
	#[derive(Clone, Copy)]
	pub struct Node {
		pub value: NodeValue,
		pub format: c_int,
	}

	#[repr(C)]
	pub struct NodeList {
		pub count: c_int,
		pub values: *const Node,
		pub keys: *const *const c_char,
	}

	#[repr(C)]
	pub struct Event {
		pub id: c_int,
		pub error: c_int,
		pub reply: u64,
		pub data: *const c_void,
	}

	#[repr(C)]
	pub struct EventProperty {
		pub name: *const c_char,
		pub format: c_int,
		pub data: *const c_void,
	}

	#[repr(C)]
	pub struct EventEndFile {
		pub reason: c_int,
		pub error: c_int,
	}

	#[repr(C)]
	pub struct RenderParam {
		pub kind: c_int,
		pub data: *mut c_void,
	}

	#[repr(C)]
	pub struct OpenGlInit {
		pub get_proc_address:
			unsafe extern "C" fn(context: *mut c_void, name: *const c_char) -> *mut c_void,
		pub context: *mut c_void,
	}

	#[repr(C)]
	pub struct OpenGlFbo {
		pub fbo: c_int,
		pub width: c_int,
		pub height: c_int,
		pub internal_format: c_int,
	}

	#[link(name = "mpv")]
	unsafe extern "C" {
		pub fn mpv_create() -> *mut Handle;
		pub fn mpv_initialize(mpv: *mut Handle) -> c_int;
		pub fn mpv_terminate_destroy(mpv: *mut Handle);
		pub fn mpv_error_string(error: c_int) -> *const c_char;
		pub fn mpv_set_option_string(
			mpv: *mut Handle,
			name: *const c_char,
			value: *const c_char,
		) -> c_int;
		pub fn mpv_set_property_async(
			mpv: *mut Handle,
			reply: u64,
			name: *const c_char,
			format: c_int,
			data: *mut c_void,
		) -> c_int;
		pub fn mpv_get_property_async(
			mpv: *mut Handle,
			reply: u64,
			name: *const c_char,
			format: c_int,
		) -> c_int;
		pub fn mpv_command_async(
			mpv: *mut Handle,
			reply: u64,
			arguments: *mut *const c_char,
		) -> c_int;
		pub fn mpv_observe_property(
			mpv: *mut Handle,
			reply: u64,
			name: *const c_char,
			format: c_int,
		) -> c_int;
		pub fn mpv_wait_event(mpv: *mut Handle, timeout: f64) -> *const Event;
		pub fn mpv_wakeup(mpv: *mut Handle);

		pub fn mpv_render_context_create(
			result: *mut *mut RenderContext,
			mpv: *mut Handle,
			params: *mut RenderParam,
		) -> c_int;
		pub fn mpv_render_context_set_update_callback(
			context: *mut RenderContext,
			callback: Option<unsafe extern "C" fn(data: *mut c_void)>,
			data: *mut c_void,
		);
		pub fn mpv_render_context_update(context: *mut RenderContext) -> u64;
		pub fn mpv_render_context_render(
			context: *mut RenderContext,
			params: *mut RenderParam,
		) -> c_int;
		pub fn mpv_render_context_report_swap(context: *mut RenderContext);
		pub fn mpv_render_context_free(context: *mut RenderContext);
	}
}

/// What mpv's error numbers mean.
pub fn error_text(error: c_int) -> String {
	// SAFETY: mpv returns a constant text for every number, also for unknown ones.
	unsafe { CStr::from_ptr(ffi::mpv_error_string(error)) }
		.to_string_lossy()
		.into_owned()
}

/// Something mpv reports.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
	/// An observed value changed. It is null while there is none, such as the duration while no
	/// file is open.
	Property(String, Value),
	/// The answer to a command or question that had a number.
	Reply(u64, Result<Value, String>),
	/// The open file can't be played.
	Failed,
}

/// The core, freed once nothing uses it any more.
struct Core(*mut ffi::Handle);

// SAFETY: libmpv's client functions may be called from any thread. The one exception,
// `mpv_wait_event`, is only called by the thread in `Mpv::listen`.
unsafe impl Send for Core {}
// SAFETY: as above.
unsafe impl Sync for Core {}

impl Drop for Core {
	fn drop(&mut self) {
		// SAFETY: this is the last owner, so nothing else uses the handle.
		unsafe { ffi::mpv_terminate_destroy(self.0) }
	}
}

/// A shared handle for a player. Clones control the same one.
#[derive(Clone)]
pub struct Mpv(Arc<Core>);

/// Passes on mpv's events until it is dropped.
pub struct Listener {
	mpv: Mpv,
	stopping: Arc<AtomicBool>,
	thread: Option<JoinHandle<()>>,
}

impl Drop for Listener {
	fn drop(&mut self) {
		self.stopping.store(true, Ordering::Release);
		// SAFETY: the handle is valid while `self.mpv` exists.
		unsafe { ffi::mpv_wakeup(self.mpv.0.0) }
		if let Some(thread) = self.thread.take() {
			let _ = thread.join();
		}
	}
}

fn text(value: &str) -> CString {
	// File names can't have a zero byte. Text from elsewhere is cut off there.
	let end = value.find('\0').unwrap_or(value.len());
	CString::new(&value[..end]).unwrap_or_default()
}

fn check(result: c_int, what: &str) {
	if result < 0 {
		log::warn!("mpv: {what}: {}", error_text(result));
	}
}

impl Mpv {
	/// Starts a player with these options.
	pub fn new(options: &[(&str, &str)]) -> Result<Self, String> {
		// SAFETY: plain calls in the order that mpv asks for. `Core` frees the handle, also when
		// this returns early.
		unsafe {
			let handle = ffi::mpv_create();
			if handle.is_null() {
				return Err("mpv could not be started".to_owned());
			}
			let core = Core(handle);
			for (name, value) in options {
				let (c_name, c_value) = (text(name), text(value));
				let result = ffi::mpv_set_option_string(handle, c_name.as_ptr(), c_value.as_ptr());
				check(result, name);
			}
			let result = ffi::mpv_initialize(handle);
			if result < 0 {
				return Err(format!("mpv could not be started: {}", error_text(result)));
			}
			Ok(Self(Arc::new(core)))
		}
	}

	/// For the functions that draw. Valid as long as this `Mpv` or a clone of it.
	pub fn handle(&self) -> *mut ffi::Handle {
		self.0.0
	}

	/// Reports changes of these values, and all other events, to `report`. It runs on a thread
	/// of its own. Call this only once.
	pub fn listen(&self, properties: &[&str], report: impl Fn(Event) + Send + 'static) -> Listener {
		for name in properties {
			let c_name = text(name);
			// SAFETY: the handle and the text are valid; mpv copies the text.
			let result = unsafe {
				ffi::mpv_observe_property(self.handle(), 0, c_name.as_ptr(), ffi::FORMAT_NODE)
			};
			check(result, name);
		}
		let stopping = Arc::new(AtomicBool::new(false));
		let thread = std::thread::Builder::new()
			.name("mpv events".to_owned())
			.spawn({
				let (mpv, stopping) = (self.clone(), stopping.clone());
				move || {
					while !stopping.load(Ordering::Acquire) {
						// SAFETY: only this thread waits for events. The event stays valid until
						// the next call, and is copied before that.
						let event = unsafe {
							let event = &*ffi::mpv_wait_event(mpv.handle(), -1.0);
							if event.id == ffi::EVENT_SHUTDOWN {
								break;
							}
							read_event(event)
						};
						if let Some(event) = event {
							report(event);
						}
					}
				}
			})
			.map_err(|error| log::error!("cannot listen to mpv: {error}"))
			.ok();
		Listener {
			mpv: self.clone(),
			stopping,
			thread,
		}
	}

	/// Runs a command, such as `["seek", "10", "relative"]`.
	pub fn command(&self, arguments: &[&str]) {
		self.ask(0, arguments);
	}

	/// Runs a command. Its result comes back as `Event::Reply` with this number.
	pub fn ask(&self, reply: u64, arguments: &[&str]) {
		let texts: Vec<CString> = arguments.iter().map(|argument| text(argument)).collect();
		let mut pointers: Vec<*const c_char> = texts.iter().map(|text| text.as_ptr()).collect();
		pointers.push(std::ptr::null());
		// SAFETY: a list of texts that ends with null, as mpv expects. It copies them.
		let result = unsafe { ffi::mpv_command_async(self.handle(), reply, pointers.as_mut_ptr()) };
		check(result, arguments.first().unwrap_or(&""));
	}

	/// Changes a property. Every property can be written as text: `yes`, `1.5`, `auto`.
	pub fn set(&self, name: &str, value: &str) {
		self.set_and_reply(0, name, value);
	}

	/// Changes a property. mpv answers with this number once it has.
	pub fn set_and_reply(&self, reply: u64, name: &str, value: &str) {
		let (c_name, c_value) = (text(name), text(value));
		let mut pointer = c_value.as_ptr();
		// SAFETY: for texts, mpv wants a pointer to the pointer. It copies the text.
		let result = unsafe {
			ffi::mpv_set_property_async(
				self.handle(),
				reply,
				c_name.as_ptr(),
				ffi::FORMAT_STRING,
				(&raw mut pointer).cast(),
			)
		};
		check(result, name);
	}

	/// Asks for a property. The answer has this number.
	pub fn get(&self, reply: u64, name: &str) {
		let c_name = text(name);
		// SAFETY: the handle and the text are valid; mpv copies the text.
		let result = unsafe {
			ffi::mpv_get_property_async(self.handle(), reply, c_name.as_ptr(), ffi::FORMAT_NODE)
		};
		check(result, name);
	}
}

/// Copies an event. Those we have no use for give `None`.
///
/// # Safety
/// `event` must come from `mpv_wait_event` and still be valid.
unsafe fn read_event(event: &ffi::Event) -> Option<Event> {
	// SAFETY: mpv says which kind of data belongs to each event.
	unsafe {
		match event.id {
			ffi::EVENT_PROPERTY_CHANGE => {
				let property = &*event.data.cast::<ffi::EventProperty>();
				let value = read_value(property.format, property.data);
				Some(Event::Property(read_text(property.name), value))
			}
			ffi::EVENT_END_FILE => {
				let end = &*event.data.cast::<ffi::EventEndFile>();
				(end.reason == ffi::END_FILE_ERROR).then_some(Event::Failed)
			}
			ffi::EVENT_GET_PROPERTY_REPLY
			| ffi::EVENT_SET_PROPERTY_REPLY
			| ffi::EVENT_COMMAND_REPLY => {
				if event.error < 0 {
					let error = error_text(event.error);
					if event.reply == 0 {
						log::debug!("mpv refused a command: {error}");
						return None;
					}
					return Some(Event::Reply(event.reply, Err(error)));
				}
				if event.reply == 0 {
					return None;
				}
				let value = match event.id {
					ffi::EVENT_GET_PROPERTY_REPLY => {
						let property = &*event.data.cast::<ffi::EventProperty>();
						read_value(property.format, property.data)
					}
					// `mpv_event_command` only holds a node.
					ffi::EVENT_COMMAND_REPLY if !event.data.is_null() => {
						read_node(&*event.data.cast::<ffi::Node>())
					}
					_ => Value::Null,
				};
				Some(Event::Reply(event.reply, Ok(value)))
			}
			_ => None,
		}
	}
}

/// # Safety
/// `format` must describe `data`.
unsafe fn read_value(format: c_int, data: *const c_void) -> Value {
	if format == ffi::FORMAT_NODE && !data.is_null() {
		// SAFETY: promised by the caller.
		unsafe { read_node(&*data.cast::<ffi::Node>()) }
	} else {
		Value::Null
	}
}

/// # Safety
/// The node must come from mpv and still be valid.
unsafe fn read_node(node: &ffi::Node) -> Value {
	// SAFETY: `format` says which part of the union is in use.
	unsafe {
		match node.format {
			ffi::FORMAT_STRING => read_text(node.value.string).into(),
			ffi::FORMAT_FLAG => (node.value.flag != 0).into(),
			ffi::FORMAT_INT64 => node.value.int64.into(),
			ffi::FORMAT_DOUBLE => node.value.double.into(),
			ffi::FORMAT_NODE_ARRAY | ffi::FORMAT_NODE_MAP => {
				let Some(list) = node.value.list.as_ref() else {
					return Value::Null;
				};
				let count = usize::try_from(list.count).unwrap_or(0);
				let values = (0..count).map(|index| read_node(&*list.values.add(index)));
				if node.format == ffi::FORMAT_NODE_ARRAY {
					return values.collect();
				}
				let keys = (0..count).map(|index| read_text(*list.keys.add(index)));
				Value::Object(keys.zip(values).collect::<Map<_, _>>())
			}
			_ => Value::Null,
		}
	}
}

/// # Safety
/// `text` must be null or a valid C string.
unsafe fn read_text(text: *const c_char) -> String {
	if text.is_null() {
		return String::new();
	}
	// SAFETY: promised by the caller.
	unsafe { CStr::from_ptr(text) }
		.to_string_lossy()
		.into_owned()
}

#[cfg(test)]
mod tests {
	use super::*;
	use std::sync::mpsc;
	use std::time::Duration;

	#[test]
	fn answers_and_reports_changes() {
		let mpv = Mpv::new(&[("vo", "null"), ("ao", "null"), ("idle", "yes")]).expect("mpv starts");
		let (sender, events) = mpsc::channel();
		let listener = mpv.listen(&["volume", "track-list"], move |event| {
			let _ = sender.send(event);
		});
		let wait = |wanted: Event| {
			while let Ok(event) = events.recv_timeout(Duration::from_secs(5)) {
				if event == wanted {
					return;
				}
			}
			panic!("mpv never reported {wanted:?}");
		};
		wait(Event::Property(
			"track-list".to_owned(),
			Value::Array(vec![]),
		));
		mpv.set_and_reply(7, "volume", "42");
		wait(Event::Property("volume".to_owned(), 42.0.into()));
		mpv.get(8, "volume");
		wait(Event::Reply(8, Ok(42.0.into())));
		mpv.ask(9, &["expand-text", "a ${volume}"]);
		wait(Event::Reply(9, Ok("a 42".into())));
		drop(listener);
	}

	#[test]
	fn text_with_a_zero_byte_is_cut_off() {
		assert_eq!(text("a\0b").as_c_str(), c"a");
	}
}
