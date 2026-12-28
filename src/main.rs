// SPDX-License-Identifier: GPL-3.0-or-later

mod video_item;

use std::cell::RefCell;
use std::ffi::OsString;
use std::path::Path;
use std::process::ExitCode;
use std::rc::Rc;

use qtbridge::{QApp, qobject};

/// The Rust object that the QML window can read from and call.
#[derive(Default)]
struct Backend {
    initial_file: String,
}

#[qobject(NoQmlElement)]
impl Backend {
    qproperty!("initialFile", Member = initial_file, Constant);

    #[qslot(qml_name = "reportHwdec")]
    fn report_hwdec(&self, value: String) {
        println!("hwdec-current: {value}");
    }
}

/// Turns the command-line argument into a full path to an existing file.
fn video_path(argument: Option<OsString>) -> Result<String, String> {
    let argument = argument.ok_or("Usage: videous VIDEO_FILE")?;
    let path = Path::new(&argument);
    let full_path = path
        .canonicalize()
        .map_err(|error| format!("Cannot open {}: {error}", path.display()))?;
    if !full_path.is_file() {
        return Err(format!("{} is not a file", path.display()));
    }
    full_path
        .into_os_string()
        .into_string()
        .map_err(|_| format!("{} is not a valid UTF-8 file name", path.display()))
}

fn run() -> Result<i32, String> {
    let initial_file = video_path(std::env::args_os().nth(1))?;
    let backend = Rc::new(RefCell::new(Backend { initial_file }));

    // The order matters. Starting Qt applies the user's regional number format
    // and KDE's chosen graphics system (which may be Vulkan). mpv needs "C"
    // numbers and OpenGL, so set both after Qt starts and before QML loads.
    let mut app = QApp::new();
    video_item::register();
    video_item::use_c_number_format()?;

    Ok(app
        .application_name("videous")
        .set_initial_object("backend", backend)
        .load_qml(include_bytes!("qml/Main.qml"))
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
    fn missing_argument_shows_usage() {
        assert!(video_path(None).unwrap_err().starts_with("Usage"));
    }

    #[test]
    fn missing_file_is_an_error() {
        assert!(video_path(Some("/no/such/video.mp4".into())).is_err());
    }

    #[test]
    fn folder_is_an_error() {
        assert!(video_path(Some("src".into())).is_err());
    }

    #[test]
    fn relative_path_becomes_full_path() {
        let path = video_path(Some("Cargo.toml".into())).unwrap();
        assert!(path.starts_with('/') && path.ends_with("/Cargo.toml"));
    }
}
