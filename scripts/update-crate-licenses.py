#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Writes assets/licenses/LICENSE-rust-crates: the Rust libraries that Videous
is built from, with their license texts. Run it after changing Cargo.lock."""

import json
import re
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUTPUT = ROOT / "assets/licenses/LICENSE-rust-crates"
APACHE = ROOT / "assets/licenses/LICENSE-audious"
# For libraries that only name their license.
MIT = """MIT License

Copyright (c) the authors named above

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE."""


WTFPL = """            DO WHAT THE FUCK YOU WANT TO PUBLIC LICENSE
                    Version 2, December 2004

 Copyright (C) 2004 Sam Hocevar <sam@hocevar.net>

 Everyone is permitted to copy and distribute verbatim or modified
 copies of this license document, and changing it is allowed as long
 as the name is changed.

            DO WHAT THE FUCK YOU WANT TO PUBLIC LICENSE
   TERMS AND CONDITIONS FOR COPYING, DISTRIBUTION AND MODIFICATION

  0. You just DO WHAT THE FUCK YOU WANT TO."""
TEXTS = {"MIT": MIT, "WTFPL": WTFPL}


def run(*command):
    return subprocess.run(command, cwd=ROOT, check=True, capture_output=True, text=True).stdout


def license_text(folder, license):
    """The texts a library comes with. Of MIT and Apache, the short one."""
    names = sorted(path.name for path in folder.iterdir() if re.match(r"(LICEN[CS]E|COPYING)", path.name))
    chosen = [name for name in names if "MIT" in name] or [name for name in names if (folder / name).is_file()]
    chosen += [name for name in names if "UNICODE" in name]
    if not chosen and "Apache" not in license:
        if license not in TEXTS:
            raise SystemExit(f"{folder.name} has no text for its license, {license}")
        return TEXTS[license]
    paths = [folder / name for name in chosen] or [APACHE]
    return "\n\n".join(path.read_text().strip() for path in paths)


def main():
    used = set(run("cargo", "tree", "-e", "normal", "--prefix", "none", "--format", "{p}").splitlines())
    used = {tuple(line.replace(" v", " ").split()[:2]) for line in used if line}
    groups = {}
    for package in json.loads(run("cargo", "metadata", "--format-version", "1"))["packages"]:
        name = package["name"]
        if (name, package["version"]) not in used or name == "videous":
            continue
        by = ", ".join(re.sub(r"\s*<.*?>", "", author) for author in package["authors"])
        line = f"{name} ({package['license']})" + (f", by {by}" if by else "") + f"\n  {package['repository']}"
        groups.setdefault(license_text(Path(package["manifest_path"]).parent, package["license"]), set()).add(line)
    parts = ["\n".join(sorted(lines)) + "\n\n" + text for text, lines in groups.items()]
    OUTPUT.write_text(("\n\n" + "-" * 70 + "\n\n").join(sorted(parts)) + "\n")


main()
