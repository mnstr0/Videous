#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Packs the portable Linux downloads into dist/:
#
#   Videous-<version>-x86_64.AppImage       the player as one runnable file
#   videous-<version>-linux-x86_64.tar.gz   the same files as a normal folder
#
#   cargo build --release --locked
#   ./scripts/package-linux.sh
#
# The release workflow (.github/workflows/release.yml) runs this on Ubuntu. Qt, MpvQt, mpv,
# FFmpeg and ffprobe go inside, because distributions ship different versions of them. glibc,
# the graphics drivers, ALSA, PipeWire and Wayland's own library come from the user's system.
set -euo pipefail
cd "$(dirname "$0")/.."

VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
ARCH=$(uname -m)
DIST=$PWD/dist
TOOLS=$PWD/target/tools
NAME="videous-$VERSION-linux-$ARCH"

if [[ ! -x target/release/videous ]]; then
	echo "target/release/videous is missing. Run: cargo build --release --locked" >&2
	exit 1
fi

# Downloads a tool once.
fetch() {
	local file="$TOOLS/$1-$ARCH.AppImage"
	if [[ ! -x "$file" ]]; then
		echo "Downloading $1"
		curl -fsSL --retry 3 -o "$file.part" \
			"https://github.com/linuxdeploy/$1/releases/download/continuous/$1-$ARCH.AppImage"
		chmod +x "$file.part"
		mv "$file.part" "$file"
	fi
}

mkdir -p "$DIST" "$TOOLS"
fetch linuxdeploy
fetch linuxdeploy-plugin-qt
fetch linuxdeploy-plugin-appimage

STAGE=$(mktemp -d)
trap 'rm -rf "$STAGE"' EXIT
APPDIR="$STAGE/$NAME"

# The AppRun script that linuxdeploy writes runs every file in this folder first.
install -Dm644 assets/apprun-hook.sh "$APPDIR/apprun-hooks/videous.sh"

DOCS="$APPDIR/usr/share/doc/videous"
mkdir -p "$DOCS"
cp LICENSE THIRD_PARTY.md assets/licenses/* "$DOCS/"

# Run the tools without FUSE, which CI machines and containers often lack.
export APPIMAGE_EXTRACT_AND_RUN=1
export QMAKE=qmake6
# Where the Qt plugin looks for the QML modules that the window imports.
export QML_SOURCES_PATHS=$PWD/src/qml
export EXTRA_PLATFORM_PLUGINS=libqwayland.so
export EXTRA_QT_MODULES="svg;waylandcompositor"
# Distribution builds are already stripped, and the bundled strip is too old for some of them.
export NO_STRIP=1

# linuxdeploy leaves JACK's library to the system, but mpv can't start without it and many
# desktops don't have it.
LIBJACK=$(ldconfig -p | awk '/libjack\.so\.0/ && !found { print $NF; found = 1 }')

"$TOOLS/linuxdeploy-$ARCH.AppImage" \
	--appdir "$APPDIR" \
	--executable target/release/videous \
	--executable "$(command -v ffprobe)" \
	--library "$LIBJACK" \
	--desktop-file assets/videous.desktop \
	--icon-file assets/videous.svg \
	--plugin qt

tar -C "$STAGE" -czf "$DIST/$NAME.tar.gz" "$NAME"
echo "Made dist/$NAME.tar.gz"

LDAI_OUTPUT="$DIST/Videous-$VERSION-$ARCH.AppImage" \
	"$TOOLS/linuxdeploy-plugin-appimage-$ARCH.AppImage" --appdir "$APPDIR"
echo "Made dist/Videous-$VERSION-$ARCH.AppImage"
