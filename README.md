# Videous <small><i>(vih-dee-OHS)</i></small>

A local video player for Linux, written in Rust and modeled on KDE's [Haruna](https://invent.kde.org/multimedia/haruna). Hardware decoding, real HDR, bit-perfect sound, playlist tabs, color themes, and the `W A S D` keys of its sister app, the music player [Audious](https://github.com/mnstr0/audious).

<p align="center">
	<img src="assets/screenshots/videous.png" alt="The Videous window in the One Dark theme: the library and a playlist on the left, a video in the middle, the Now Playing panel with details of the file on the right, and the seek bar and status bar along the bottom" width="100%">
</p>

## Project status

- **Fully vibecoded.** The code was written by an AI coding agent ([Claude Code](https://claude.ai/code)), steered by a human who describes what they want, tests the result and asks for changes. Some of it is adapted from other projects ([Acknowledgements](#acknowledgements)). Read and use it with that in mind.
- **Active development.** Videous is a work in progress. Things may be rough or broken, and settings or file formats may change between versions. Bug reports and feedback are welcome.

## Features

**Playback**

- Plays what [mpv](https://mpv.io) plays, including MKV, MP4, WebM, AVI, MOV and most music files
- Hardware decoding on NVIDIA (NVDEC, or VDPAU for older cards), AMD and Intel (VA-API). The status bar shows what is in use
- **HDR:** on a screen in HDR mode, HDR10 and HLG videos keep their full brightness and colors. Everywhere else they are converted to normal colors
- **Exclusive output:** bypasses PipeWire and plays straight to the sound card, so a DAC gets the file's own samples. The status bar shows whether it does, and what changes them if not
- Continues each file where you stopped
- Small preview pictures above the seek bar
- Keeps the screen on during a video, and the computer awake during music, until you pause or stop
- Changing the speed, stepping frame by frame, and screenshots as PNG, JPEG or WebP

**Audio tracks and subtitles**

- Switch tracks from the menus or the keyboard, and set the languages you prefer
- Add a subtitle file from the menu or drop it on the window; more folders can be searched automatically
- Shift subtitles in time, and choose their font, size, colors and border

**Library**

- Add the folders that your videos are in, and browse each one as a tree in the Library panel. It follows changes on the disk by itself (on network drives within a minute)
- Play a whole folder: it becomes a playlist of everything inside it, named after the folder
- Press `+` on a folder to make its playlist without playing it
- Open a single file, or add files and folders to the playlist on screen

**Playlists**

- Playlist tabs, saved as M3U8 and restored between sessions
- Opening a file also lists the other videos and music in its folder (can be turned off)
- Search, sort by several things at once, and group under headings. Your own order is kept and comes back when sorting is turned off
- Repeat a file or the whole playlist, stop after each file, or shuffle
- Show files in the file manager, rename them or move them to the trash

**Window**

- **Color themes:** One Dark by default, with One Light, Catppuccin, Dracula, Nightfox and Tokyo Night built in
- An optional retro look with square corners, pixel icons and fixed-width text, in one color on black or in a theme's colors. Switch it on in Settings → Appearance
- A Now Playing panel with the details of the file
- Full screen shows only the video; the bars, the library, the playlist and Now Playing slide in at the edges
- Every shortcut can be changed, and each mouse button and scroll direction can run any action

## Getting started

### Download

Ready-made downloads for Linux (x86_64) are on the [Releases](https://github.com/mnstr0/Videous/releases) page:

- **AppImage**: one file that brings its own mpv. Make it executable (`chmod +x`), then run it. It needs a distribution at least as new as Ubuntu 26.04.
- **.deb**: for Ubuntu 26.04.
- **tar.gz**: the contents of the AppImage as a folder. Unpack it and run `AppRun`.

All of them need a Wayland desktop, a graphics driver and a file-dialog portal (see below). To build Videous yourself instead, read on.

### Prerequisites

On Arch Linux:

```bash
sudo pacman -S --needed base-devel rustup pkgconf clang mpv ffmpeg alsa-lib wayland fontconfig libxkbcommon-x11 vulkan-icd-loader
rustup default stable
```

You also need:

- **A Wayland desktop**, such as KDE Plasma or GNOME. On X11 the window opens, but it can't show video.
- **A graphics driver with Vulkan and OpenGL**, plus your card's video decoding driver if you want hardware decoding.
- **A file-dialog portal**: `xdg-desktop-portal-kde` (KDE) or `xdg-desktop-portal-gnome` (GNOME).

Other distributions need the same libraries with their development files, mpv 0.38 or newer, and libclang, which is only used while building. Rust must be 1.88 or newer.

### Build and run

```bash
git clone https://github.com/mnstr0/Videous.git
cd Videous
cargo build --release                    # builds target/release/videous
cargo run --release                      # open the player
cargo run --release -- film.mkv ~/Videos # open files and folders
```

### Desktop integration

```bash
./scripts/install-desktop.sh            # build and install to ~/.local/bin, plus launcher entry and icon
./scripts/install-desktop.sh --remove   # uninstall (keeps your settings and playlists)
```

### Troubleshooting

- **The picture looks wrong:** set Settings → Playback → Hardware decoding to **Compatible**, or to **Off** to use the processor.
- **HDR videos aren't shown in HDR:** turn on HDR for the screen in your desktop's settings. The status bar shows "→ SDR" while a video is being converted.
- **Other apps are silent:** with exclusive output, only Videous can use the sound card while a file plays. Stop it, or pause it and switch to another window, to let other apps use the card.

## Keyboard shortcuts

The keys follow Audious, with the left hand resting on `W A S D`. Every arrow key has a WASD twin, and `Shift` turns a move into a player control.

| | `W` / `S` (`↑` / `↓`) | `A` / `D` (`←` / `→`) |
|---|---|---|
| **On its own** | Forward / back 30 s | Back / forward 5 s |
| **`Shift`** | Volume up / down | Previous / next file (`A` / `D` only) |
| **`Ctrl`** | | Back / forward 15 s (arrow keys only) |

| Key | Action |
|---|---|
| `Space` / `Shift + Space` | Play or pause / stop |
| `F` or `F11` / `Esc` | Full screen / leave it |
| `V` | Mute |
| `[` / `]` / `Backspace` | Slower / faster / normal speed |
| `,` / `.` | Previous / next frame |
| `#` / `@` | Next / previous audio track |
| `J` / `Shift + J` | Next / previous subtitle track |
| `Ctrl + S` | Show or hide subtitles |
| `Z` / `Shift + Z` | Subtitles 0.1 s earlier / later |
| `R` / `Shift + R` | Change repeat / shuffle |
| `Shift + P` | Take a screenshot |
| `Ctrl + B` / `Ctrl + P` / `Ctrl + Shift + B` | Library / playlist / Now Playing panel |
| `Ctrl + Shift + X` | Exclusive output |
| `Ctrl + O` / `Ctrl + Shift + O` | Open a file / add a subtitle file |
| `Ctrl + Shift + S` | Settings |

While the playlist has the keyboard, `W` / `S` move through it, `F` or `Enter` plays, `X` or `Delete` removes, `Q` / `E` change tabs, `Ctrl + F` searches and `Alt + Shift + W` / `S` move the selected files.

While the library has the keyboard, `W` / `S` move through it, `D` / `A` open and close folders, `Ctrl + →` / `Ctrl + ←` expand and collapse them all, `F` or `Enter` plays a folder as a playlist or opens a file, `Alt + E` adds it to the playlist on screen and `F5` reads the folders again.

Over the video, a click plays or pauses, a double-click switches full screen, a right click opens a menu and scrolling changes the volume. The settings list every shortcut and mouse action, and let you change them and the length of each jump.

## Configuration and data

Everything is kept in `~/.config/videous/`:

| File | Contents |
|---|---|
| `settings.json` | Settings, library folders, window size, volume |
| `shortcuts.json` | The keys and mouse actions you changed |
| `history.json` | Recent files and where you stopped (clear it in Settings → General) |
| `playlists/`, `playlists.json` | Your playlists as M3U8 files, and the order and sorting of the tabs |

A damaged settings file is kept as `settings.json.bad`, so it can be recovered.

## Development

| Folder | Purpose |
|---|---|
| `src/` | The window and its dialogs, the player, settings, playlists and sound cards. `workspace.rs` is the window and `state.rs` everything it shows |
| `src/ui/` | Buttons, menus and the other widgets, made with [GPUI](https://www.gpui.rs) |
| `src/video/` | Shows mpv's picture on a Wayland surface below the window, also in HDR |
| `assets/` | Icons, themes and license texts |
| `xtask/` | The tool behind `cargo xtask licenses`, not part of the player |

Each action, such as "Mute", has its name and default keys in `src/actions.rs`, and what it does in `src/state.rs` or `src/workspace.rs`. Before sending a change:

```bash
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build && scripts/smoke-test.sh   # opens a hidden window and plays a video
```

GitHub runs the same checks on Ubuntu 26.04 for every pull request into `main` and every commit pushed to it (`.github/workflows/test.yml`).

After changing dependencies, run `cargo xtask licenses`. Merging a pull request that raises the version makes a release; see [docs/RELEASING.md](docs/RELEASING.md).

## Acknowledgements

Videous is built on two projects:

- **[Haruna](https://invent.kde.org/multimedia/haruna)** by George Florea Bănuș, KDE's video player. How Videous works comes from it: named actions, playlist tabs, sorting and grouping, loading a whole folder and the seek bar previews. Several files are adapted from its code.
- **[Audious](https://github.com/mnstr0/audious)**, the music player. How Videous looks comes from it, along with the keys, icons and theme files, and the code for the widgets, themes, settings and exclusive output.

It runs on:

- **[mpv](https://mpv.io)**, which plays everything you see and hear, and **[FFmpeg](https://ffmpeg.org)**, which reads the files.
- **[GPUI](https://www.gpui.rs)** by Zed Industries, which draws the window.

It also includes work from:

- **[MpvQt](https://invent.kde.org/libraries/mpvqt)** by KDE: the drawing of the video follows its code.
- **Color themes**, converted by Audious from their Zed versions: [Catppuccin](https://github.com/catppuccin/zed), [Dracula](https://github.com/dracula/zed), [Nightfox](https://github.com/cange/nightfox.zed), [Tokyo Night](https://github.com/ssaunderss/zed-tokyo-night) and Zed's own [One Dark and One Light](https://github.com/zed-industries/zed/tree/main/assets/themes/one).
- **[Lucide](https://lucide.dev)**: most of the icons.
- **[Wayland protocols](https://gitlab.freedesktop.org/wayland/wayland-protocols)**: used for HDR, sharp scaling and the timing of pictures.

And takes inspiration from (only the ideas are borrowed; no code was copied):

- **[VLC](https://code.videolan.org/videolan/vlc)** by VideoLAN: putting video on its own surface below the window.
- **[Audacious](https://github.com/audacious-media-player/audacious)** and **[Zed](https://github.com/zed-industries/zed)**, through Audious: the menu bar, playlist tabs and side panels.

Thank you to everyone who builds and maintains them, and to the authors of the Rust crates Videous is built from.

## License

Licensed under the GNU General Public License, version 3 or later ([`LICENSE`](LICENSE)).

**Forks:** you're welcome to fork Videous, but please give your fork a different name and logo, and don't present it as the official Videous or as made or endorsed by its author. Saying your project is "based on Videous", with a link back here, is fine and appreciated.

Work from other projects stays under its own license:

| What | License | Where to find it |
|---|---|---|
| Code adapted from Haruna | GPL-3.0-or-later | [`THIRD_PARTY.md`](THIRD_PARTY.md), file by file |
| Code, icons and themes from Audious | Apache-2.0 | [`LICENSE-audious`](assets/licenses/LICENSE-audious), [`NOTICE-audious`](assets/licenses/NOTICE-audious) |
| Code adapted from MpvQt | LGPL-2.1 or LGPL-3.0 | [`LICENSE-mpvqt`](assets/licenses/LICENSE-mpvqt) |
| Lucide icons | ISC and MIT | [`LICENSE-LUCIDE`](assets/icons/LICENSE-LUCIDE) |
| Color themes | MIT | [`assets/themes/`](assets/themes/) |
| Wayland protocols | MIT | [`LICENSE-wayland-protocols`](assets/licenses/LICENSE-wayland-protocols) |
| Every Rust crate Videous is built from | Mostly MIT or Apache-2.0 | [`LICENSE-rust-crates`](assets/licenses/LICENSE-rust-crates) |

The app shows the same credits and license texts under **About → About Videous…**.
