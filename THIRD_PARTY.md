# Third-party work in Videous

Videous is licensed under GPL-3.0-or-later (see `LICENSE`). These parts come from, or are
adapted from, other projects.

## Haruna

<https://invent.kde.org/multimedia/haruna>, GPL-3.0-or-later,
Copyright 2020 George Florea Bănuș. Adapted at commit `611fb95a`.

| Our file | Adapted from |
|---|---|
| `src/qml/Main.qml` | `src/qml/Main.qml`, `src/qml/MpvVideo.qml`, `src/qml/Footer.qml` (full screen, hiding bars and cursor) |
| `src/qml/MpvVideo.qml` | `src/qml/MpvVideo.qml`, `src/mpv/mpvitem.cpp` |
| `src/qml/SeekBar.qml` | `src/qml/HProgressBar.qml` |

`src/actions.rs` and `src/qml/Actions.qml` follow Haruna's idea of named actions, and
`cpp/mpvitem.cpp` its redraw after Stop. No code was copied for those.

## Audious

<https://github.com/mnstr0/audious>, Apache-2.0, Copyright (c) 2026 mnstr0.

| Our file | Adapted from |
|---|---|
| `src/theme.rs` | `crates/audious-gui/src/retro.rs`, `crates/audious-gui/src/ui/theme.rs` |
| `assets/icons/*.svg` | `crates/audious-gui/assets/icons/pixel/` (unchanged) |

The QML widgets copy the sizes and look of Audious's own, but none of its code.

## Lucide icons

<https://lucide.dev>, ISC and MIT licenses, in `assets/icons/LICENSE-LUCIDE`. Audious redrew
the play, pause, stop and volume icons from these.
