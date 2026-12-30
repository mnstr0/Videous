# Third-party work in Videous

Videous is licensed under GPL-3.0-or-later (see `LICENSE`). These parts come from, or are
adapted from, other projects.

## Haruna

<https://invent.kde.org/multimedia/haruna>, GPL-3.0-or-later,
Copyright 2020-2026 George Florea Bănuș,
Copyright 2025 Muhammet Sadık Uğursoy. Adapted at commit `611fb95a`.

| Our file | Adapted from |
|---|---|
| `src/qml/Main.qml` | `src/qml/Main.qml`, `src/qml/MpvVideo.qml`, `src/qml/Footer.qml` (full screen, hiding bars and cursor) |
| `src/qml/MpvVideo.qml` | `src/qml/MpvVideo.qml`, `src/mpv/mpvitem.cpp` |
| `src/qml/SeekBar.qml` | `src/qml/HProgressBar.qml` |
| `src/qml/Preview.qml` | `src/mpv/mpvpreview.cpp` |
| `src/m3u.rs` | `src/Playlist/m3uparser.cpp` |
| `src/media.rs` | `src/Playlist/playlistmodel.cpp` (loading a folder) |
| `src/playlist.rs` | `src/Playlist/playlistmodel.cpp`, `src/Playlist/playlistfilterproxymodel.cpp` |
| `src/sorting.rs` | `src/Playlist/playlistsortproxymodel.cpp` (what to sort and group by) |
| `src/library.rs` | `src/Playlist/playlistsmanager.cpp` |
| `src/qml/PlaylistPanel.qml` | `src/Playlist/Playlist.qml`, `src/Playlist/PlaylistItemContextMenu.qml` (menus) |
| `src/qml/PlaylistTabs.qml` | `src/Playlist/PlaylistTabDelegate.qml`, `src/Playlist/PlaylistTabBar.qml` (menus) |

`src/actions.rs` and `src/qml/Actions.qml` follow Haruna's idea of named actions,
`src/shortcuts.rs` its named mouse inputs, and `cpp/mpvitem.cpp` its redraw after Stop. No code was copied for those.

## MpvQt

<https://invent.kde.org/libraries/mpvqt>, LGPL-2.1-only OR LGPL-3.0-only,
Copyright 2023 George Florea Bănuș. `HdrRenderer` in `cpp/hdritem.cpp` is adapted from
`src/mpvrenderer.cpp`. The LGPL-3.0 text is the same as in `assets/licenses/LICENSE-qtbridge`.

## VLC

<https://code.videolan.org/videolan/vlc>, GPL-2.0-or-later, Copyright VLC authors and VideoLAN.
`cpp/hdrsurface.cpp` follows VLC's idea of putting HDR video on its own surface below the window,
as in its `modules/gui/qt/maininterface/compositor_wayland_module.c` at commit `129f3ee`. No code
was copied.

## Wayland protocols

<https://gitlab.freedesktop.org/wayland/wayland-protocols>, MIT license, in
`assets/licenses/LICENSE-wayland-protocols`. `cpp/protocols/` has two of them, unchanged.

## Audious

<https://github.com/mnstr0/audious>, Apache-2.0, Copyright (c) 2026 mnstr0.

| Our file | Adapted from |
|---|---|
| `src/theme.rs` | `crates/audious-gui/src/retro.rs`, `crates/audious-gui/src/theme.rs`, `crates/audious-gui/src/ui/theme.rs` |
| `src/store.rs` | `crates/audious-library/src/paths.rs`, `crates/audious-library/src/settings.rs` |
| `src/sound_card.rs`, `cpp/cardreservation.cpp` | `crates/audious-core/src/exclusive.rs` |
| `src/card_volume.rs` | `crates/audious-core/src/hw_volume.rs` |
| `scripts/install-desktop.sh` | `scripts/install-desktop.sh` |
| `assets/icons/` | `crates/audious-gui/assets/icons/` (unchanged) |
| `assets/themes/` | `crates/audious-gui/assets/themes/` (unchanged) |
| `src/about.rs`, `src/qml/AboutText.qml` | `crates/audious-gui/src/about_dialog.rs` (what the About window shows) |

The QML widgets copy the sizes and look of Audious's own, but none of its code.

## Lucide icons

<https://lucide.dev>, ISC and MIT licenses, in `assets/icons/LICENSE-LUCIDE`. All icons except
the window buttons come from here. Audious redrew those in `assets/icons/pixel/`.

## Color themes

All under the MIT license, whose texts are in `assets/themes/`. Audious converted them to its
own format.

| Theme | From |
|---|---|
| Catppuccin | <https://github.com/catppuccin/zed>, Copyright (c) 2021 Catppuccin |
| Dracula | <https://github.com/dracula/zed>, Copyright (c) 2023 Dracula Theme |
| Nightfox | <https://github.com/cange/nightfox.zed>, Copyright (c) 2024 Christian Angermann |
| One Dark, One Light | <https://github.com/zed-industries/zed>, Copyright (c) 2014 GitHub Inc. |
| Tokyo Night | <https://github.com/ssaunderss/zed-tokyo-night>, Copyright (c) 2024 Austin Saunders |

## Rust libraries

Qt Bridge for Rust, Copyright The Qt Company Ltd., is under the LGPL-3.0, in
`assets/licenses/LICENSE-qtbridge`. All other libraries and their licenses are in
`assets/licenses/LICENSE-rust-crates`, written by `scripts/update-crate-licenses.py`.
