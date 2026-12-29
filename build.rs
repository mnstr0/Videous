// SPDX-License-Identifier: GPL-3.0-or-later

//! Cargo runs this before compiling the app. It builds the C++ in `cpp/`,
//! packs the QML files and icons into one file that goes inside the program,
//! and tells Cargo which system libraries to link.

use std::path::{Path, PathBuf};
use std::process::Command;

/// C++ classes. Each has a `.h` and a `.cpp` file in `cpp/`.
const CLASSES: [&str; 6] = [
	"cardreservation",
	"colormanager",
	"desktop",
	"hdritem",
	"mpvitem",
	"portalfiledialog",
];

/// Wayland protocols that `wayland-client` doesn't include, for HDR. Each has an
/// `.xml` file in `cpp/protocols/`.
const PROTOCOLS: [&str; 2] = ["color-management-v1", "viewporter"];

fn main() {
	println!("cargo::rerun-if-changed=build.rs");
	println!("cargo::rerun-if-changed=cpp");
	let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("Cargo sets OUT_DIR"));
	let qt_tools = PathBuf::from(qmake_query("QT_INSTALL_LIBEXECS"));

	compile_cpp(&qt_tools.join("moc"), &out_dir);
	pack_resources(&qt_tools.join("rcc"), &out_dir);
}

fn compile_cpp(moc: &Path, out_dir: &Path) {
	let headers = PathBuf::from(qmake_query("QT_INSTALL_HEADERS"));
	let libs = qmake_query("QT_INSTALL_LIBS");
	let version = qmake_query("QT_VERSION");

	let protocols = generate_protocols(out_dir);

	let mut build = cc::Build::new();
	build
		.cpp(true)
		.std("c++20")
		.include("cpp")
		.include(out_dir)
		// The MpvQt headers include each other without the "MpvQt/" prefix.
		.include("/usr/include/MpvQt")
		.include(&headers)
		// Qt only gives the window's Wayland surface to those who include its
		// private headers.
		.include(headers.join(format!("QtGui/{version}")))
		.include(headers.join(format!("QtGui/{version}/QtGui")))
		.include(headers.join(format!("QtCore/{version}")))
		.file("cpp/hdrsurface.cpp")
		.file("cpp/register.cpp");
	for module in ["QtCore", "QtDBus", "QtGui", "QtOpenGL", "QtQml", "QtQuick"] {
		build.include(headers.join(module));
	}
	for class in CLASSES {
		// Qt classes need extra generated code for signals and properties.
		// Qt's "moc" tool reads the header and writes that code.
		let generated = out_dir.join(format!("moc_{class}.cpp"));
		let header = format!("cpp/{class}.h");
		run(Command::new(moc).arg(&header).arg("-o").arg(&generated));
		build.file(format!("cpp/{class}.cpp")).file(generated);
	}
	build.compile("videous_native");
	// After the code that uses it, because the linker reads them in this order.
	protocols.compile("videous_protocols");

	println!("cargo::rustc-link-search=native={libs}");
	for lib in [
		"MpvQt",
		"mpv",
		"Qt6Quick",
		"Qt6Qml",
		"Qt6OpenGL",
		"Qt6Gui",
		"Qt6DBus",
		"Qt6Core",
		"EGL",
		"wayland-egl",
		"wayland-client",
	] {
		println!("cargo::rustc-link-lib=dylib={lib}");
	}
}

/// Turns the protocol descriptions into C code with Wayland's own tool.
fn generate_protocols(out_dir: &Path) -> cc::Build {
	let mut build = cc::Build::new();
	for protocol in PROTOCOLS {
		let description = format!("cpp/protocols/{protocol}.xml");
		let code = out_dir.join(format!("{protocol}.c"));
		let header = out_dir.join(format!("{protocol}.h"));
		for (kind, output) in [("private-code", &code), ("client-header", &header)] {
			run(Command::new("wayland-scanner")
				.arg(kind)
				.arg(&description)
				.arg(output));
		}
		build.file(code);
	}
	build
}

/// Packs `src/qml` and `assets/icons` with Qt's "rcc" tool. The app then finds
/// them under `qrc:/qml/` and `qrc:/icons/`.
fn pack_resources(rcc: &Path, out_dir: &Path) {
	let mut entries = String::new();
	for (folder, prefix) in [
		("src/qml", "qml"),
		("assets/icons", "icons"),
		("assets/icons/pixel", "icons/pixel"),
	] {
		println!("cargo::rerun-if-changed={folder}");
		let folder = Path::new(folder)
			.canonicalize()
			.expect("the resource folder exists");
		for entry in std::fs::read_dir(&folder).expect("the resource folder is readable") {
			let path = entry.expect("the resource folder is readable").path();
			let is_resource = path
				.extension()
				.is_some_and(|extension| extension == "qml" || extension == "svg");
			if !is_resource {
				continue;
			}
			let name = path.file_name().expect("a file has a name").display();
			entries += &format!(
				"<file alias=\"{prefix}/{name}\">{}</file>\n",
				path.display()
			);
		}
	}
	let list = out_dir.join("videous.qrc");
	std::fs::write(
		&list,
		format!("<RCC><qresource prefix=\"/\">\n{entries}</qresource></RCC>\n"),
	)
	.expect("OUT_DIR is writable");
	run(Command::new(rcc)
		.arg("--binary")
		.arg(&list)
		.arg("-o")
		.arg(out_dir.join("videous.rcc")));
}

/// Asks Qt where it is installed.
fn qmake_query(key: &str) -> String {
	let output = Command::new("qmake6")
		.args(["-query", key])
		.output()
		.expect("could not run qmake6; is qt6-base installed?");
	assert!(output.status.success(), "qmake6 -query {key} failed");
	String::from_utf8(output.stdout)
		.expect("qmake6 printed invalid text")
		.trim()
		.to_owned()
}

/// Runs a build tool and stops the build if it fails.
fn run(command: &mut Command) {
	let status = command
		.status()
		.unwrap_or_else(|error| panic!("could not run {command:?}: {error}"));
	assert!(status.success(), "{command:?} failed");
}
