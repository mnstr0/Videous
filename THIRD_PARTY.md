# Third-party work in Videous

Videous is licensed under GPL-3.0-or-later (see `LICENSE`). These parts come from, or are
adapted from, other projects.

## Haruna

<https://invent.kde.org/multimedia/haruna>, GPL-3.0-or-later,
Copyright 2020-2026 George Florea Bănuș,
Copyright 2025 Muhammet Sadık Uğursoy. Adapted at commit `611fb95a`.

| Our file | Adapted from |
|---|---|
| `src/workspace.rs` | `src/qml/Main.qml`, `src/qml/MpvVideo.qml`, `src/qml/Footer.qml` (full screen, hiding bars and cursor), `src/qml/HProgressBar.qml` (seek bar) |
| `src/player.rs` | `src/qml/MpvVideo.qml`, `src/mpv/mpvitem.cpp` |
| `src/video/preview.rs` | `src/mpv/mpvpreview.cpp` |
| `src/m3u.rs` | `src/Playlist/m3uparser.cpp` |
| `src/media.rs` | `src/Playlist/playlistmodel.cpp` (loading a folder) |
| `src/playlist.rs` | `src/Playlist/playlistmodel.cpp`, `src/Playlist/playlistfilterproxymodel.cpp` |
| `src/sorting.rs` | `src/Playlist/playlistsortproxymodel.cpp` (what to sort and group by) |
| `src/sort_dialog.rs` | `src/Playlist/PlaylistAdvancedSortWindow.qml` (what it offers) |
| `src/library.rs` | `src/Playlist/playlistsmanager.cpp` |
| `src/playlist_panel.rs` | `src/Playlist/Playlist.qml`, `src/Playlist/PlaylistItemContextMenu.qml`, `src/Playlist/PlaylistTabDelegate.qml`, `src/Playlist/PlaylistTabBar.qml` (menus) |

`src/actions.rs` follows Haruna's idea of named actions, and `src/shortcuts.rs` its named mouse
inputs. No code was copied for those.

## MpvQt

<https://invent.kde.org/libraries/mpvqt>, LGPL-2.1-only OR LGPL-3.0-only,
Copyright 2023 George Florea Bănuș. `Renderer` in `src/video/mod.rs` follows
`src/mpvrenderer.cpp`. The LGPL-3.0 text is in `assets/licenses/LICENSE-mpvqt`.

## VLC

<https://code.videolan.org/videolan/vlc>, GPL-2.0-or-later, Copyright VLC authors and VideoLAN.
`src/video/desktop.rs` follows VLC's idea of putting HDR video on its own surface below the window,
as in its `modules/gui/qt/maininterface/compositor_wayland_module.c` at commit `129f3ee`. No code
was copied.

## Wayland protocols

<https://gitlab.freedesktop.org/wayland/wayland-protocols>, MIT license, in
`assets/licenses/LICENSE-wayland-protocols`. The program contains code made from
them by the `wayland-protocols` library.

## Audious

<https://github.com/mnstr0/audious>, Apache-2.0, Copyright (c) 2026 mnstr0.

| Our file | Adapted from |
|---|---|
| `src/theme.rs` | `crates/audious-gui/src/retro.rs`, `crates/audious-gui/src/theme.rs`, `crates/audious-gui/src/ui/theme.rs` |
| `src/store.rs` | `crates/audious-library/src/paths.rs`, `crates/audious-library/src/settings.rs` |
| `src/ui/` | `crates/audious-gui/src/ui/` (the widgets) |
| `src/menu_bar.rs` | `crates/audious-gui/src/menu_bar.rs` |
| `src/library_panel.rs` | `crates/audious-gui/src/library_panel.rs` (rows and keys) |
| `src/pointer.rs` | `crates/audious-gui/src/pointer.rs` |
| `src/playlist_panel.rs` | `crates/audious-gui/src/playlist_view.rs` (dragging) |
| `src/sound_card.rs`, `src/reservation.rs` | `crates/audious-core/src/exclusive.rs` |
| `src/card_volume.rs` | `crates/audious-core/src/hw_volume.rs` |
| `scripts/install-desktop.sh` | `scripts/install-desktop.sh` |
| `assets/icons/` | `crates/audious-gui/assets/icons/` (unchanged; `chevron-up.svg` was added) |
| `assets/themes/` | `crates/audious-gui/assets/themes/` (unchanged) |
| `src/about.rs`, `src/about_dialog.rs` | `crates/audious-gui/src/about_dialog.rs` (what the About window shows) |

`src/ui/text_input.rs` and `src/ui/window_frame.rs` go back to the `input.rs` and
`window_shadow.rs` examples of Zed's GPUI (<https://github.com/zed-industries/zed>, Apache-2.0).

## Lucide icons

<https://lucide.dev>, ISC and MIT licenses, in `assets/icons/LICENSE-LUCIDE`. All icons except
the window buttons come from here. Audious redrew those in `assets/icons/pixel/`,
except `library.svg` and `refresh.svg`, which were redrawn for Videous.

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

All libraries, among them GPUI by Zed Industries, and their licenses are in
`assets/licenses/LICENSE-rust-crates`, written by `scripts/update-crate-licenses.py`.
