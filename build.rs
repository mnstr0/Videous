// SPDX-License-Identifier: GPL-3.0-or-later

//! Cargo runs this before compiling the app. It builds the C++ video item in
//! `cpp/` and tells Cargo which system libraries to link.

use std::path::PathBuf;
use std::process::Command;

const HEADER: &str = "cpp/mpvvideoitem.h";
const SOURCE: &str = "cpp/mpvvideoitem.cpp";

fn main() {
    for file in ["build.rs", HEADER, SOURCE] {
        println!("cargo::rerun-if-changed={file}");
    }

    let headers = PathBuf::from(qmake_query("QT_INSTALL_HEADERS"));
    let libs = qmake_query("QT_INSTALL_LIBS");
    let moc = PathBuf::from(qmake_query("QT_INSTALL_LIBEXECS")).join("moc");

    // Qt classes need extra generated code for signals and properties.
    // Qt's "moc" tool reads the header and writes that code.
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("Cargo sets OUT_DIR"));
    let moc_output = out_dir.join("moc_mpvvideoitem.cpp");
    let status = Command::new(&moc)
        .arg(HEADER)
        .arg("-o")
        .arg(&moc_output)
        .status()
        .unwrap_or_else(|e| panic!("could not run {}: {e}", moc.display()));
    assert!(status.success(), "moc failed for {HEADER}");

    let mut build = cc::Build::new();
    build
        .cpp(true)
        .std("c++20")
        .include("cpp")
        // The MpvQt headers include each other without the "MpvQt/" prefix.
        .include("/usr/include/MpvQt")
        .include(&headers)
        .file(SOURCE)
        .file(&moc_output);
    for module in ["QtCore", "QtGui", "QtQml", "QtQuick"] {
        build.include(headers.join(module));
    }
    build.compile("videous_mpv");

    println!("cargo::rustc-link-search=native={libs}");
    for lib in ["MpvQt", "Qt6Quick", "Qt6Qml", "Qt6Gui", "Qt6Core"] {
        println!("cargo::rustc-link-lib=dylib={lib}");
    }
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
