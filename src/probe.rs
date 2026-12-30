// SPDX-License-Identifier: GPL-3.0-or-later

//! Asks FFmpeg what is in a file: its length, its tags, and its video and sound tracks.
//!
//! These are the same FFmpeg libraries that mpv plays with. This is the only place that calls
//! them directly, so the rest of the app needs no `unsafe` for it. What the answers mean for a
//! playlist is decided in `media.rs`.

use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::ptr;
use std::sync::Once;
use std::time::{Duration, Instant};

use ffmpeg_sys_next as ffi;

/// Long enough for a disk that has to start turning first. Without a limit, FFmpeg would wait
/// forever for the rest of some files, such as the list of a live stream.
const TIME_LIMIT: Duration = Duration::from_secs(30);

/// What a file says about itself. Unknown numbers are 0.
#[derive(Debug, Default)]
pub struct Probe {
	/// In seconds.
	pub duration: f64,
	/// Bits per second.
	pub bitrate: f64,
	pub tags: Tags,
	pub tracks: Vec<Track>,
}

/// Names and values, in the order of the file.
pub type Tags = Vec<(String, String)>;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
	Video,
	Audio,
	/// Also a cover picture, which FFmpeg calls a video.
	#[default]
	Other,
}

#[derive(Debug, Default)]
pub struct Track {
	pub kind: Kind,
	/// FFmpeg's name, such as `h264`.
	pub codec: String,
	pub width: i32,
	pub height: i32,
	/// In degrees. Phones store upright videos as turned ones.
	pub rotation: f64,
	/// Pictures per second.
	pub frame_rate: f64,
	pub sample_rate: f64,
	pub tags: Tags,
}

/// Looks into a file. `None` if FFmpeg can't read it.
pub fn read(path: &str) -> Option<Probe> {
	read_within(TIME_LIMIT, path)
}

fn read_within(limit: Duration, path: &str) -> Option<Probe> {
	static QUIET: Once = Once::new();
	// Otherwise FFmpeg writes about every damaged file on the terminal. mpv has its own way of
	// collecting messages, which this doesn't change.
	// SAFETY: this only sets a number inside FFmpeg.
	QUIET.call_once(|| unsafe { ffi::av_log_set_level(ffi::AV_LOG_QUIET) });

	let file = File::open(path, Instant::now() + limit)?;
	// SAFETY: FFmpeg has filled this in, and nothing changes it while we read. The pointers in
	// it are valid until `file` is dropped, and everything is copied before that.
	let (context, streams) = unsafe {
		let context = &*file.context;
		(context, list(context.streams, context.nb_streams))
	};
	Some(Probe {
		duration: if context.duration > 0 {
			context.duration as f64 / f64::from(ffi::AV_TIME_BASE)
		} else {
			0.0
		},
		bitrate: context.bit_rate.max(0) as f64,
		// SAFETY: as above.
		tags: unsafe { read_tags(context.metadata) },
		// SAFETY: as above.
		tracks: (streams.iter())
			.map(|stream| unsafe { read_track(&**stream) })
			.collect(),
	})
}

/// An open file. FFmpeg closes it when this is dropped.
struct File {
	context: *mut ffi::AVFormatContext,
	/// When to give up. FFmpeg has its address, so it is in a box, which keeps it in one place.
	deadline: Box<Instant>,
}

impl File {
	fn open(path: &str, deadline: Instant) -> Option<Self> {
		let path = CString::new(path).ok()?;
		let mut file = Self {
			// SAFETY: this only makes an empty one, or null if there is no memory.
			context: unsafe { ffi::avformat_alloc_context() },
			deadline: Box::new(deadline),
		};
		let mut options = ptr::null_mut();
		// SAFETY: all texts end with a zero, and FFmpeg copies them. `options` is ours to free.
		// If the file can't be opened, FFmpeg frees the context and makes it null. The deadline
		// lives as long as the context.
		unsafe {
			file.context.as_mut()?.interrupt_callback = ffi::AVIOInterruptCB {
				callback: Some(is_too_late),
				opaque: (&raw const *file.deadline).cast_mut().cast(),
			};
			for (name, value) in [
				// Only look at the file itself, never at a web address named in it.
				(c"protocol_whitelist", c"file"),
				// Finds all tracks of TV recordings, as `ffprobe` and mpv do.
				(c"scan_all_pmts", c"1"),
			] {
				ffi::av_dict_set(&raw mut options, name.as_ptr(), value.as_ptr(), 0);
			}
			let result = ffi::avformat_open_input(
				&raw mut file.context,
				path.as_ptr(),
				ptr::null(),
				&raw mut options,
			);
			ffi::av_dict_free(&raw mut options);
			// Many kinds of files only show their length and size after reading a little.
			let is_open = result >= 0 && !file.context.is_null();
			(is_open && ffi::avformat_find_stream_info(file.context, ptr::null_mut()) >= 0)
				.then_some(file)
		}
	}
}

impl Drop for File {
	fn drop(&mut self) {
		// SAFETY: the file is open or null, which this function allows, and nobody else has it.
		unsafe { ffi::avformat_close_input(&raw mut self.context) };
	}
}

/// FFmpeg asks this while it works, and stops if the answer isn't 0.
unsafe extern "C" fn is_too_late(deadline: *mut c_void) -> c_int {
	// SAFETY: this is the address that `File::open` gave to FFmpeg.
	let deadline = unsafe { *deadline.cast::<Instant>() };
	c_int::from(Instant::now() >= deadline)
}

/// # Safety
/// The stream has to belong to an open file.
unsafe fn read_track(stream: &ffi::AVStream) -> Track {
	// SAFETY: every stream has these, and they live as long as it does.
	unsafe {
		let codec = &*stream.codecpar;
		let is_cover = stream.disposition & ffi::AV_DISPOSITION_ATTACHED_PIC != 0;
		let descriptor = ffi::avcodec_descriptor_get(codec.codec_id);
		Track {
			kind: match codec.codec_type {
				ffi::AVMediaType::AVMEDIA_TYPE_VIDEO if !is_cover => Kind::Video,
				ffi::AVMediaType::AVMEDIA_TYPE_AUDIO => Kind::Audio,
				_ => Kind::Other,
			},
			codec: descriptor
				.as_ref()
				.map_or_else(String::new, |descriptor| text(descriptor.name)),
			width: codec.width,
			height: codec.height,
			rotation: rotation(codec),
			frame_rate: fraction(stream.avg_frame_rate),
			sample_rate: f64::from(codec.sample_rate.max(0)),
			tags: read_tags(stream.metadata),
		}
	}
}

/// # Safety
/// The codec has to belong to an open file.
unsafe fn rotation(codec: &ffi::AVCodecParameters) -> f64 {
	/// Nine numbers that say how to turn, stretch and move the picture.
	const MATRIX_SIZE: usize = 9 * size_of::<i32>();
	// SAFETY: FFmpeg gives the right count for its list, and the size is checked before the
	// numbers are read. They are copied, because they may not be aligned.
	unsafe {
		let data = ffi::av_packet_side_data_get(
			codec.coded_side_data,
			codec.nb_coded_side_data,
			ffi::AVPacketSideDataType::AV_PKT_DATA_DISPLAYMATRIX,
		);
		let Some(data) = data.as_ref().filter(|data| data.size >= MATRIX_SIZE) else {
			return 0.0;
		};
		let matrix: [i32; 9] = data.data.cast::<[i32; 9]>().read_unaligned();
		let degrees = ffi::av_display_rotation_get(matrix.as_ptr());
		// A matrix that makes no sense gives "not a number".
		if degrees.is_finite() {
			degrees.round()
		} else {
			0.0
		}
	}
}

/// # Safety
/// The dictionary has to be null, which means empty, or valid.
unsafe fn read_tags(dictionary: *const ffi::AVDictionary) -> Tags {
	let mut tags = Tags::new();
	let mut entry = ptr::null();
	// SAFETY: each entry leads to the next one, and the last one to null.
	unsafe {
		loop {
			entry = ffi::av_dict_iterate(dictionary, entry);
			let Some(tag) = entry.as_ref() else {
				return tags;
			};
			tags.push((text(tag.key), text(tag.value)));
		}
	}
}

/// 30000/1001 is 29.97. 0/0 means unknown.
fn fraction(number: ffi::AVRational) -> f64 {
	if number.num > 0 && number.den > 0 {
		f64::from(number.num) / f64::from(number.den)
	} else {
		0.0
	}
}

/// A copy of a C text. Old files often have tags that aren't UTF-8; what can't be read becomes �.
///
/// # Safety
/// The text has to be null or end with a zero.
unsafe fn text(text: *const c_char) -> String {
	if text.is_null() {
		return String::new();
	}
	// SAFETY: it is not null, and the caller promises the rest.
	unsafe { CStr::from_ptr(text) }
		.to_string_lossy()
		.into_owned()
}

/// A C list as a slice.
///
/// # Safety
/// The list has to have `count` items, and stay valid and unchanged for `'a`.
unsafe fn list<'a, T>(items: *const T, count: impl TryInto<usize>) -> &'a [T] {
	match count.try_into() {
		// SAFETY: it is not null, and the caller promises the rest.
		Ok(count) if !items.is_null() => unsafe { std::slice::from_raw_parts(items, count) },
		_ => &[],
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::store::TestFolder;

	/// One second of silence as a WAV file, with a title that isn't UTF-8.
	fn song() -> Vec<u8> {
		const RATE: u32 = 8000;
		let chunk = |name: &[u8], data: &[u8]| {
			let length = u32::try_from(data.len()).expect("it is short");
			[name, &length.to_le_bytes(), data].concat()
		};
		let format = [
			&[1, 0, 1, 0][..],
			&RATE.to_le_bytes(),
			&RATE.to_le_bytes(),
			&[1, 0, 8, 0],
		]
		.concat();
		let title = chunk(b"INAM", b"Caf\xe9\0");
		// Chunks start at even places.
		let info = [&b"INFO"[..], &title, &[0], &chunk(b"IART", b"Band\0\0")].concat();
		let body = [
			&b"WAVE"[..],
			&chunk(b"fmt ", &format),
			&chunk(b"LIST", &info),
			&chunk(b"data", &[128; RATE as usize]),
		]
		.concat();
		chunk(b"RIFF", &body)
	}

	#[test]
	fn reads_a_real_file() {
		let folder = TestFolder::new("probe");
		let path = folder.0.join("a: 100%d.wav");
		std::fs::write(&path, song()).expect("the test folder is writable");
		let probe = read(path.to_str().expect("test paths are UTF-8")).expect("it is a sound file");
		assert_eq!((probe.duration * 100.0).round(), 100.0);
		assert!(probe.bitrate > 0.0);
		let tag = |name| probe.tags.iter().find(|(key, _)| key == name);
		assert_eq!(tag("artist").map(|(_, value)| value.as_str()), Some("Band"));
		assert_eq!(tag("title").map(|(_, value)| value.as_str()), Some("Caf�"));
		assert_eq!(probe.tracks.len(), 1);
		let track = &probe.tracks[0];
		assert_eq!((track.kind, track.sample_rate), (Kind::Audio, 8000.0));
		assert_eq!(track.codec, "pcm_u8");
	}

	#[test]
	fn other_files_are_refused() {
		let folder = TestFolder::new("probe-bad");
		let path = |name: &str| {
			let path = folder.0.join(name);
			path.to_str().expect("test paths are UTF-8").to_owned()
		};
		std::fs::write(path("empty.mkv"), "").expect("the test folder is writable");
		std::fs::write(path("text.mp4"), "not a film").expect("the test folder is writable");
		for name in ["empty.mkv", "text.mp4", "missing.mkv", "zero\0.mkv"] {
			assert!(read(&path(name)).is_none(), "{name:?}");
		}
		assert!(read(&path("")).is_none(), "a folder");
	}

	#[test]
	fn a_live_stream_is_given_up_without_going_online() {
		use std::net::TcpListener;
		let server = TcpListener::bind("127.0.0.1:0").expect("a free port");
		server.set_nonblocking(true).expect("it can wait");
		let address = server.local_addr().expect("it has an address");
		let folder = TestFolder::new("probe-web");
		let path = folder.0.join("a.m3u8");
		let list = format!("#EXTM3U\n#EXT-X-TARGETDURATION:9\n#EXTINF:9,\nhttp://{address}/a.ts\n");
		std::fs::write(&path, list).expect("the test folder is writable");
		let start = Instant::now();
		let limit = Duration::from_millis(300);
		let _ = read_within(limit, path.to_str().expect("test paths are UTF-8"));
		assert!(
			start.elapsed() < Duration::from_secs(10),
			"it took too long"
		);
		assert!(server.accept().is_err(), "FFmpeg connected");
	}

	#[test]
	fn fractions() {
		let fraction = |num, den| fraction(ffi::AVRational { num, den });
		assert_eq!(fraction(25, 1), 25.0);
		assert_eq!(fraction(0, 0), 0.0);
	}
}
