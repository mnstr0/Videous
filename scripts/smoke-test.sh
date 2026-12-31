#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Opens the real window on an invisible Wayland desktop, continues a small video where it was
# "stopped" last time, looks at the picture, and quits with Ctrl+Q:
#
#   cargo build
#   ./scripts/smoke-test.sh [target/debug/videous]
#
# It uses its own empty settings folder, so yours stay untouched. The logs and a
# picture of the screen are left in target/smoke-test/.
#
# Needs sway, grim, wtype, dbus-run-session and ffmpeg.
set -euo pipefail

if [[ ${1:-} != --inside ]]; then
	cd "$(dirname "$0")/.."
	PROGRAM=$(realpath "${1:-target/debug/videous}")
	OUT=$PWD/target/smoke-test
	mkdir -p "$OUT"
	# A private D-Bus, gone when the test ends.
	exec dbus-run-session -- "$PWD/scripts/smoke-test.sh" --inside "$PROGRAM" "$OUT"
fi

PROGRAM=$2
OUT=$3
LOG=$OUT/videous.log
START=20

WORK=$(mktemp -d)
PID=
DESKTOP=
cleanup() {
	[[ -z $PID ]] || kill "$PID" 2>/dev/null || true
	[[ -z $DESKTOP ]] || kill "$DESKTOP" 2>/dev/null || true
	[[ -z $DESKTOP ]] || wait "$DESKTOP" 2>/dev/null || true
	rm -rf "$WORK"
}
trap cleanup EXIT

picture() {
	grim -t ppm - | ffmpeg -v error -y -f ppm_pipe -i - -frames:v 1 "$@"
}

fail() {
	echo "FAILED: $1" >&2
	picture "$OUT/screen.png" || true
	echo "--- What Videous printed:" >&2
	cat "$LOG" >&2
	exit 1
}

# wait_for SECONDS WHAT COMMAND...: repeats a command until it works, while Videous runs.
wait_for() {
	local deadline=$((SECONDS + $1)) what=$2
	shift 2
	while ((SECONDS < deadline)); do
		if "$@"; then
			return
		fi
		kill -0 "$PID" 2>/dev/null || fail "Videous stopped before $what"
		sleep 0.2
	done
	fail "gave up waiting for $what"
}

# A magenta video with a tone, long enough for its position to be remembered.
VIDEO=$WORK/clip.mkv
ffmpeg -v error -f lavfi -i "color=c=magenta:s=320x180:r=25:d=120" \
	-f lavfi -i "sine=duration=120" -c:v mpeg4 -c:a flac "$VIDEO"

export XDG_CONFIG_HOME=$WORK/config XDG_DATA_HOME=$WORK/data XDG_CACHE_HOME=$WORK/cache
HISTORY=$XDG_CONFIG_HOME/videous/history.json
mkdir -p "$(dirname "$HISTORY")"

# Draw without a graphics card. See also TRIES below.
export LIBGL_ALWAYS_SOFTWARE=1 GALLIUM_DRIVER=softpipe

# A desktop without a screen, in a folder of its own, so that nothing finds the real one.
unset WAYLAND_DISPLAY DISPLAY SWAYSOCK
export XDG_RUNTIME_DIR=$WORK/runtime
mkdir -m 700 "$XDG_RUNTIME_DIR"
cat >"$WORK/sway.conf" <<'EOF'
xwayland disable
output * resolution 1280x800
default_border none
EOF
WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1 \
	sway --config "$WORK/sway.conf" >"$OUT/sway.log" 2>&1 &
DESKTOP=$!
for _ in {1..50}; do
	SWAYSOCK=$(find "$XDG_RUNTIME_DIR" -name 'sway-ipc.*' -print -quit)
	WAYLAND_DISPLAY=$(find "$XDG_RUNTIME_DIR" -name 'wayland-?' -printf '%f' -quit)
	[[ -z $SWAYSOCK || -z $WAYLAND_DISPLAY ]] || break
	sleep 0.2
done
if [[ -z $SWAYSOCK || -z $WAYLAND_DISPLAY ]]; then
	echo "FAILED: the desktop did not start" >&2
	cat "$OUT/sway.log" >&2
	exit 1
fi
export SWAYSOCK WAYLAND_DISPLAY

# The title names the file once mpv has opened it.
window_exists() {
	swaymsg -t get_tree 2>/dev/null | grep -F '"name": "clip.mkv - Videous"' >/dev/null
}

# A spot inside the video, away from the mouse pointer. Red and blue bright, green dark: magenta.
video_is_visible() {
	local color
	color=$(picture -vf "crop=40:40:780:300,scale=1:1" -f rawvideo -pix_fmt rgb24 - | od -An -tu1)
	read -r red green blue <<<"$color"
	((red > 200 && green < 60 && blue > 200))
}

# Without a graphics card, mpv's table for resizing the picture is damaged in some runs, and the
# video stays dark or striped until the program ends. It happens in mpv's own window too (seen
# with mpv 0.41 and Mesa 26.2), often with Mesa's "llvmpipe" and rarely with "softpipe". So a
# wrong picture gets a few fresh starts. If Videous can't draw at all, every one of them fails.
TRIES=4
for ((try = 1; ; try++)); do
	echo "[{\"path\": \"$VIDEO\", \"position\": $START}]" >"$HISTORY"
	"$PROGRAM" "$VIDEO" >"$LOG" 2>&1 &
	PID=$!
	wait_for 30 "the window opened the video" window_exists
	if ((try == TRIES)); then
		wait_for 10 "the video was drawn" video_is_visible
		break
	fi
	# In a subshell, so that giving up only ends this try.
	if (wait_for 10 "the video was drawn" video_is_visible) 2>/dev/null; then
		break
	fi
	kill -0 "$PID" 2>/dev/null || fail "Videous stopped before the video was drawn"
	echo "The picture was wrong in try $try of $TRIES. Starting again."
	kill "$PID"
	wait "$PID" 2>/dev/null || true
done

# Long enough to see that the position moves.
sleep 3
picture "$OUT/screen.png"

# The desktop has no keyboard until wtype adds one. Without the wait, the key can be down before
# Videous has connected to that keyboard, and then it only hears the key being released.
wtype -s 1000 -M ctrl q -m ctrl
has_quit() { ! kill -0 "$PID" 2>/dev/null; }
for _ in {1..50}; do
	if has_quit; then
		break
	fi
	sleep 0.2
done
has_quit || fail "Ctrl+Q did not close Videous"
STATUS=0
wait "$PID" || STATUS=$?
PID=
((STATUS == 0)) || fail "Videous ended with status $STATUS"

# It continued from the old position, played on, and saved the new one.
POSITION=$(sed -n 's/.*"position": *\([0-9.]*\).*/\1/p' "$HISTORY")
awk -v p="$POSITION" -v start="$START" 'BEGIN { exit !(start + 2 < p + 0 && p + 0 < start + 60) }' ||
	fail "the saved position is $POSITION, after continuing from $START"

# Some mistakes are only printed, and the window goes on without the video or a widget.
if grep -E ' ERROR videous|panicked' "$LOG" >&2; then
	fail "Videous reported the errors above"
fi

echo "OK: played from $START s to $POSITION s, drew the video and quit cleanly"
