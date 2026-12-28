// SPDX-License-Identifier: GPL-3.0-or-later

mod actions;
mod format;
mod history;
mod library;
mod m3u;
mod media;
mod native;
mod playlist;
mod playlists;
mod settings;
mod sorting;
mod store;
mod theme;

use std::cell::RefCell;
use std::ffi::OsString;
use std::path::Path;
use std::process::ExitCode;
use std::rc::Rc;

use qtbridge::{QApp, qobject, qresource};

use history::History;
use playlists::Playlists;
use settings::Settings;
use theme::Theme;

/// The QML files and icons, packed by `build.rs`.
static RESOURCES: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/videous.rcc"));

/// Shown on the About page. The licenses ask for their text to go with the app.
const CREDITS: &str = concat!(
	include_str!("../THIRD_PARTY.md"),
	"\n\n## License texts\n\n### Lucide\n\n",
	include_str!("../assets/icons/LICENSE-LUCIDE"),
	"\n\n### Catppuccin\n\n",
	include_str!("../assets/themes/LICENSE-catppuccin"),
	"\n\n### Dracula\n\n",
	include_str!("../assets/themes/LICENSE-dracula"),
	"\n\n### Nightfox\n\n",
	include_str!("../assets/themes/LICENSE-nightfox"),
	"\n\n### One Dark and One Light\n\n",
	include_str!("../assets/themes/LICENSE-one"),
	"\n\n### Tokyo Night\n\n",
	include_str!("../assets/themes/LICENSE-tokyo-night"),
);

/// The Rust object that the QML window can read from and call.
#[derive(Default)]
struct Backend {
	/// The files and folders named on the command line.
	initial_files: Vec<String>,
}

#[qobject(NoQmlElement)]
impl Backend {
	qproperty!("initialFiles", Member = initial_files, Constant);

	#[qslot]
	fn version(&self) -> String {
		env!("CARGO_PKG_VERSION").to_owned()
	}

	#[qslot]
	fn credits(&self) -> String {
		CREDITS.to_owned()
	}

	#[qslot(qml_name = "actionNames")]
	fn action_names(&self) -> Vec<String> {
		actions::ACTIONS.iter().map(|a| a.name.to_owned()).collect()
	}

	#[qslot(qml_name = "actionText")]
	fn action_text(&self, name: String) -> String {
		actions::find(&name).map_or_else(String::new, |a| a.text.to_owned())
	}

	#[qslot(qml_name = "actionKeys")]
	fn action_keys(&self, name: String) -> Vec<String> {
		actions::find(&name).map_or_else(Vec::new, |a| {
			a.keys.iter().map(|key| (*key).to_owned()).collect()
		})
	}

	/// Patterns such as `*.mkv` for the file dialog.
	#[qslot(qml_name = "mediaPatterns")]
	fn media_patterns(&self) -> Vec<String> {
		media::patterns()
	}

	#[qslot(qml_name = "subtitlePatterns")]
	fn subtitle_patterns(&self) -> Vec<String> {
		media::subtitle_patterns()
	}

	/// The subtitle files among some dropped files, as plain paths.
	#[qslot(qml_name = "subtitlePaths")]
	fn subtitle_paths(&self, dropped: Vec<String>) -> Vec<String> {
		let mut paths = m3u::plain_paths(dropped);
		paths.retain(|path| media::is_subtitle(path));
		paths
	}

	/// A file's size as text, or nothing if it can't be read.
	#[qslot(qml_name = "fileSize")]
	fn file_size(&self, path: String) -> String {
		std::fs::metadata(path).map_or_else(|_| String::new(), |info| format::size(info.len()))
	}

	#[qslot(qml_name = "formatTime")]
	fn format_time(&self, seconds: f64) -> String {
		format::time(seconds)
	}

	#[qslot(qml_name = "formatDetails")]
	fn format_details(
		&self,
		video: String,
		width: i32,
		height: i32,
		fps: f64,
		audio: String,
	) -> String {
		format::details(&video, width, height, fps, &audio)
	}
}

/// Turns a command-line argument into the full path of a file or folder.
fn full_path(argument: OsString) -> Result<String, String> {
	let path = Path::new(&argument);
	path.canonicalize()
		.map_err(|error| format!("Cannot open {}: {error}", path.display()))?
		.into_os_string()
		.into_string()
		.map_err(|_| format!("{} is not a valid UTF-8 file name", path.display()))
}

fn run() -> Result<i32, String> {
	let initial_files = std::env::args_os()
		.skip(1)
		.map(full_path)
		.collect::<Result<_, _>>()?;
	let backend = Rc::new(RefCell::new(Backend { initial_files }));

	// The order matters. Starting Qt applies the user's regional number format
	// and KDE's chosen graphics system (which may be Vulkan). mpv needs "C"
	// numbers and OpenGL, so set both after Qt starts and before QML loads.
	let mut app = QApp::new();
	native::register();
	native::use_c_number_format()?;
	if !qresource::register_bytes(RESOURCES) {
		return Err("The QML files inside the program are damaged".to_owned());
	}

	Ok(app
		.application_name("videous")
		.register::<History>()
		.register::<Playlists>()
		.register::<Settings>()
		.register::<Theme>()
		.set_initial_object("backend", backend)
		.load_qml_from_file("qrc:/qml/Main.qml")
		.run())
}

fn main() -> ExitCode {
	match run() {
		Ok(0) => ExitCode::SUCCESS,
		Ok(_) => ExitCode::FAILURE,
		Err(message) => {
			eprintln!("{message}");
			ExitCode::FAILURE
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn missing_file_is_an_error() {
		assert!(full_path("/no/such/video.mp4".into()).is_err());
	}

	#[test]
	fn relative_path_becomes_full_path() {
		let path = full_path("Cargo.toml".into()).expect("Cargo.toml exists");
		assert!(path.starts_with('/') && path.ends_with("/Cargo.toml"));
	}
}
