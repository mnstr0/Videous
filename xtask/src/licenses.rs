// SPDX-License-Identifier: GPL-3.0-or-later

//! Writes `assets/licenses/LICENSE-rust-crates`: the Rust libraries that Videous is built from,
//! with their license texts.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

const OUTPUT: &str = "assets/licenses/LICENSE-rust-crates";
const APACHE: &str = "assets/licenses/LICENSE-audious";

/// For libraries that only name their license.
const TEXTS: [(&str, &str); 2] = [
	("MIT", include_str!("MIT.txt")),
	("WTFPL", include_str!("WTFPL.txt")),
];

pub fn update() -> Result<(), String> {
	let root = Path::new(env!("CARGO_MANIFEST_DIR"))
		.parent()
		.ok_or("xtask has no folder above it")?;
	let tree = cargo(
		root,
		&[
			"tree",
			"--package",
			"videous",
			"-e",
			"normal",
			"--prefix",
			"none",
			"--format",
			"{p}",
		],
	)?;
	let used = tree
		.lines()
		.filter_map(name_and_version)
		.collect::<HashSet<_>>();
	let metadata = cargo(root, &["metadata", "--format-version", "1"])?;
	let metadata: Value = serde_json::from_str(&metadata).map_err(|error| error.to_string())?;

	// The libraries that share each text.
	let mut groups = BTreeMap::<String, BTreeSet<String>>::new();
	for package in metadata["packages"].as_array().into_iter().flatten() {
		let (name, version) = (field(package, "name")?, field(package, "version")?);
		if name == "videous" || !used.contains(&(name, version)) {
			continue;
		}
		let folder = Path::new(field(package, "manifest_path")?)
			.parent()
			.ok_or_else(|| format!("{name} has no folder"))?;
		let license = field(package, "license")?;
		let text = license_text(folder, license, &root.join(APACHE))?;
		groups.entry(text).or_default().insert(credit(package)?);
	}

	let mut parts = groups
		.into_iter()
		.map(|(text, lines)| {
			let lines = lines.into_iter().collect::<Vec<_>>().join("\n");
			format!("{lines}\n\n{text}")
		})
		.collect::<Vec<_>>();
	parts.sort();
	let line = format!("\n\n{}\n\n", "-".repeat(70));
	let output = root.join(OUTPUT);
	std::fs::write(&output, parts.join(&line) + "\n")
		.map_err(|error| format!("cannot write {}: {error}", output.display()))
}

fn cargo(root: &Path, arguments: &[&str]) -> Result<String, String> {
	let program = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
	let output = Command::new(program)
		.args(arguments)
		.current_dir(root)
		.output()
		.map_err(|error| format!("cannot run cargo: {error}"))?;
	if !output.status.success() {
		let problem = String::from_utf8_lossy(&output.stderr);
		return Err(format!("cargo {} failed:\n{problem}", arguments[0]));
	}
	String::from_utf8(output.stdout).map_err(|error| error.to_string())
}

/// Reads `serde v1.0.230 (proc-macro)`.
fn name_and_version(line: &str) -> Option<(&str, &str)> {
	let mut words = line.split_whitespace();
	Some((words.next()?, words.next()?.strip_prefix('v')?))
}

fn field<'a>(package: &'a Value, key: &str) -> Result<&'a str, String> {
	package[key]
		.as_str()
		.ok_or_else(|| format!("{} doesn't tell its {key}", package["name"]))
}

/// Who made a library, and where it is from, if it tells.
fn credit(package: &Value) -> Result<String, String> {
	let authors = package["authors"].as_array().into_iter().flatten();
	let authors = authors
		.filter_map(Value::as_str)
		.map(without_address)
		.collect::<Vec<_>>()
		.join(", ");
	let by = if authors.is_empty() {
		String::new()
	} else {
		format!(", by {authors}")
	};
	let from = package["repository"]
		.as_str()
		.map(|address| format!("\n  {address}"))
		.unwrap_or_default();
	Ok(format!(
		"{} ({}){by}{from}",
		field(package, "name")?,
		field(package, "license")?
	))
}

/// `Jo Doe` for `Jo Doe <jo@example.org>`.
fn without_address(author: &str) -> &str {
	author
		.split_once('<')
		.map_or(author, |(name, _)| name.trim_end())
}

/// The texts a library comes with. Of MIT and Apache, the short one.
fn license_text(folder: &Path, license: &str, apache: &Path) -> Result<String, String> {
	let problem = |error| format!("cannot read {}: {error}", folder.display());
	let mut names = Vec::new();
	for file in folder.read_dir().map_err(problem)? {
		let file = file.map_err(problem)?;
		let name = file.file_name().to_string_lossy().into_owned();
		let is_license = ["LICENSE", "LICENCE", "COPYING"]
			.iter()
			.any(|start| name.starts_with(start));
		if is_license && file.path().is_file() {
			names.push(name);
		}
	}
	names.sort();
	let with = |part: &str| {
		names
			.iter()
			.filter(|name| name.contains(part))
			.collect::<Vec<_>>()
	};
	let mut chosen = with("MIT");
	if chosen.is_empty() {
		chosen = names.iter().collect();
	}
	for name in with("UNICODE") {
		if !chosen.contains(&name) {
			chosen.push(name);
		}
	}

	let mut paths = chosen
		.iter()
		.map(|name| folder.join(name))
		.collect::<Vec<PathBuf>>();
	if paths.is_empty() {
		if !license.contains("Apache") {
			return TEXTS
				.iter()
				.find(|(name, _)| *name == license)
				.map(|(_, text)| text.trim_end().to_owned())
				.ok_or_else(|| {
					format!(
						"{} has no text for its license, {license}",
						folder.display()
					)
				});
		}
		paths.push(apache.to_owned());
	}
	let texts = paths.iter().map(|path| {
		let text = std::fs::read_to_string(path)
			.map_err(|error| format!("cannot read {}: {error}", path.display()))?;
		Ok(text.replace("\r\n", "\n").trim().to_owned())
	});
	Ok(texts.collect::<Result<Vec<_>, String>>()?.join("\n\n"))
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn reads_what_cargo_prints() {
		assert_eq!(
			name_and_version("serde v1.0.2 (*)"),
			Some(("serde", "1.0.2"))
		);
		assert_eq!(name_and_version(""), None);
	}

	#[test]
	fn leaves_out_mail_addresses() {
		assert_eq!(without_address("Jo Doe <jo@example.org>"), "Jo Doe");
		assert_eq!(without_address("The Developers"), "The Developers");
	}
}
