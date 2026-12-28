#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Writes assets/licenses/LICENSE-rust-crates: the Rust libraries that Videous
is built from, with their license texts. Run it after changing Cargo.lock.

Qt Bridge is left out, because the About window lists it by itself."""

import json
import re
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUTPUT = ROOT / "assets/licenses/LICENSE-rust-crates"
APACHE = ROOT / "assets/licenses/LICENSE-audious"


def run(*command):
    return subprocess.run(command, cwd=ROOT, check=True, capture_output=True, text=True).stdout


def license_text(folder):
    """The texts a library comes with. Of MIT and Apache, the short one."""
    names = sorted(path.name for path in folder.iterdir() if re.match(r"(LICEN[CS]E|COPYING)", path.name))
    chosen = [name for name in names if "MIT" in name] or [name for name in names if (folder / name).is_file()]
    chosen += [name for name in names if "UNICODE" in name]
    # Libraries without a text of their own offer the Apache license.
    paths = [folder / name for name in chosen] or [APACHE]
    return "\n\n".join(path.read_text().strip() for path in paths)


def main():
    used = set(run("cargo", "tree", "-e", "normal", "--prefix", "none", "--format", "{p}").splitlines())
    used = {tuple(line.replace(" v", " ").split()[:2]) for line in used if line}
    groups = {}
    for package in json.loads(run("cargo", "metadata", "--format-version", "1"))["packages"]:
        name = package["name"]
        if (name, package["version"]) not in used or name == "videous" or name.startswith("qtbridge"):
            continue
        by = ", ".join(re.sub(r"\s*<.*?>", "", author) for author in package["authors"])
        line = f"{name} ({package['license']})" + (f", by {by}" if by else "") + f"\n  {package['repository']}"
        groups.setdefault(license_text(Path(package["manifest_path"]).parent), set()).add(line)
    parts = ["\n".join(sorted(lines)) + "\n\n" + text for text, lines in groups.items()]
    OUTPUT.write_text(("\n\n" + "-" * 70 + "\n\n").join(sorted(parts)) + "\n")


main()
