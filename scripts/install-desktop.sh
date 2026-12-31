#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Builds Videous and installs it for the current user, with its launcher entry and icon, so it
# appears in the app launcher and can be chosen in "Open With" for videos and music.
#
#   ./scripts/install-desktop.sh            install
#   ./scripts/install-desktop.sh --remove   uninstall
set -euo pipefail
cd "$(dirname "$0")/.."

# ~/.local/bin is on PATH in most desktop sessions (~/.cargo/bin often isn't).
ROOT="$HOME/.local"
APPS="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
ICONS="${XDG_DATA_HOME:-$HOME/.local/share}/icons/hicolor/scalable/apps"

case "${1:-}" in
"") ;;
--remove)
	rm -f "$APPS/videous.desktop" "$ICONS/videous.svg"
	update-desktop-database "$APPS" 2>/dev/null || true
	if [[ -e "$ROOT/bin/videous" ]]; then
		cargo uninstall --root "$ROOT" videous
	fi
	echo "Removed. Your settings and playlists are still in ~/.config/videous."
	exit 0
	;;
*)
	echo "Usage: $0 [--remove]" >&2
	exit 2
	;;
esac

cargo install --path . --locked --root "$ROOT"
install -Dm644 assets/videous.desktop "$APPS/videous.desktop"
install -Dm644 assets/videous.svg "$ICONS/videous.svg"
update-desktop-database "$APPS" 2>/dev/null || true

echo "Installed videous to $ROOT/bin,"
echo "the launcher entry to $APPS and the icon to $ICONS."
