// SPDX-License-Identifier: GPL-3.0-or-later
// Follows Audious (crates/audious-gui/src/about_dialog.rs),
// Copyright (c) 2026 mnstr0, Apache-2.0.

import QtQuick
import videous

// What Videous is and whose work is in it. Shown in the About window and in
// the settings. The license texts are in src/about.rs.
Column {
    id: root

    required property var backend

    readonly property var themes: [
        { name: "Catppuccin", by: "Copyright (c) 2021 Catppuccin", url: "https://github.com/catppuccin/zed" },
        { name: "Dracula", by: "Copyright (c) 2023 Dracula Theme", url: "https://github.com/dracula/zed" },
        { name: "Nightfox", by: "Copyright (c) 2024 Christian Angermann", url: "https://github.com/cange/nightfox.zed" },
        { name: "One Dark and One Light", by: "Copyright (c) 2014 GitHub Inc.",
          url: "https://github.com/zed-industries/zed" },
        { name: "Tokyo Night", by: "Copyright (c) 2024 Austin Saunders",
          url: "https://github.com/ssaunderss/zed-tokyo-night" }
    ]

    component Heading: AppText {
        color: Theme.mutedText
        font.pixelSize: 13
        font.weight: Font.DemiBold
    }
    component Paragraph: AppText {
        width: parent.width
        wrapMode: Text.Wrap
        font.pixelSize: 13
    }
    // A project's name, what Videous owes it, and its address.
    component Project: Column {
        id: project

        required property string name
        required property string about
        required property string url

        width: parent.width
        spacing: 3

        AppText {
            width: parent.width
            wrapMode: Text.Wrap
            text: project.name
            font.weight: Font.Medium
        }
        Paragraph {
            text: project.about
        }
        AppLink {
            url: project.url
            width: Math.min(implicitWidth, parent.width)
        }
    }
    component LicensesLink: AppLink {
        text: "Show license texts"
        onClicked: licensesPopup.open()
    }

    width: parent?.width ?? 0
    spacing: 16

    LicensesPopup {
        id: licensesPopup

        backend: root.backend
    }

    Rectangle {
        width: parent.width
        height: banner.height + 28
        radius: Theme.radius
        color: Qt.alpha(Theme.warning, 0.15)
        border.color: Theme.warning

        Column {
            id: banner

            x: 14
            y: 14
            width: parent.width - 28
            spacing: 4

            AppText {
                width: parent.width
                wrapMode: Text.Wrap
                text: "This app is vibecoded."
                font.pixelSize: 20
                font.weight: Font.Bold
            }
            Paragraph {
                text: "The code was written by an AI (Claude Code), with a human describing what they wanted and testing the result. The parts taken from other projects are listed below."
            }
        }
    }
    LicensesLink {}

    Column {
        width: parent.width
        spacing: 4

        AppText {
            text: "Videous " + root.backend.version()
            font.pixelSize: 18
            font.weight: Font.DemiBold
        }
        Paragraph {
            text: "Copyright (c) 2026 mnstr0"
            color: Theme.mutedText
        }
        Paragraph {
            text: "A video player for Linux that plays your local files, with the graphics card doing the work. It is free software under the GNU General Public License, version 3 or later, and comes with no warranty."
        }
    }

    Heading { text: "Built on two projects" }
    Project {
        name: "Haruna by George Florea Bănuș (video player)"
        about: "How Videous works comes from Haruna, KDE's video player: named actions with their own keys and mouse buttons, playlists in tabs, sorting and grouping, loading a whole folder, picking up where you stopped, and the preview above the seek bar. Several files are adapted from its code. Copyright 2020-2026 George Florea Bănuș, Copyright 2025 Muhammet Sadık Uğursoy, GPL-3.0-or-later."
        url: "https://invent.kde.org/multimedia/haruna"
    }
    Project {
        name: "Audious by mnstr0 (music player)"
        about: "How Videous looks comes from Audious: the retro look and its inks, the title bar with menus in it, the panels, the keys around W, A, S and D, and this window. The code for themes, for saving settings and for exclusive output is adapted from it, and the icons and theme files are copied. Copyright (c) 2026 mnstr0, Apache-2.0."
        url: "https://github.com/mnstr0/audious"
    }

    Heading { text: "Inspired by" }
    Project {
        name: "VLC by VideoLAN (media player)"
        about: "Videous shows HDR video the way VLC does: on its own surface below the window. Only the idea is borrowed; no code was copied. Copyright VLC authors and VideoLAN, GPL-2.0-or-later."
        url: "https://code.videolan.org/videolan/vlc"
    }
    Project {
        name: "Audacious (music player)"
        about: "Audious took its menu bar, playlist tabs and settings window from Audacious, and Videous has them from there. Only the ideas are borrowed; no code was copied."
        url: "https://github.com/audacious-media-player/audacious"
    }
    Project {
        name: "Zed (code editor)"
        about: "Audious took its look and feel from Zed, such as the panels at the sides. The color themes below were made for Zed. Only the ideas are borrowed; no code was copied."
        url: "https://github.com/zed-industries/zed"
    }

    Heading { text: "Runs on" }
    Paragraph {
        text: "Videous uses these projects as they are. All but Qt Bridge are your system's own copies."
    }
    Project {
        name: "mpv (plays the files)"
        about: "Everything you see and hear is played by libmpv. GPL-2.0-or-later and LGPL-2.1-or-later."
        url: "https://mpv.io"
    }
    Project {
        name: "MpvQt by KDE (shows mpv in a Qt window)"
        about: "By the author of Haruna. The drawing of HDR video is adapted from its code. LGPL-2.1 or LGPL-3.0."
        url: "https://invent.kde.org/libraries/mpvqt"
    }
    Project {
        name: "Qt and Qt Bridge for Rust by The Qt Company"
        about: "Qt draws the window, and Qt Bridge connects it to the Rust code. Qt is under the LGPL-3.0 and GPL, Qt Bridge under the LGPL-3.0."
        url: "https://www.qt.io"
    }
    Project {
        name: "FFmpeg (reads the files)"
        about: "mpv decodes with it, and its ffprobe tool finds the lengths and titles in the playlist. LGPL-2.1-or-later or GPL, depending on how your system built it."
        url: "https://ffmpeg.org"
    }

    Project {
        name: "Wayland protocols (HDR on the desktop)"
        about: "Two protocol descriptions come with Videous. MIT license."
        url: "https://gitlab.freedesktop.org/wayland/wayland-protocols"
    }

    Heading { text: "Icons and themes" }
    Project {
        name: "Lucide icons"
        about: "All icons except the window buttons, partly redrawn by Audious for the retro look. ISC, with icons from Feather by Cole Bemis under the MIT license."
        url: "https://lucide.dev"
    }
    Paragraph {
        text: "These color themes come with Videous, converted by Audious from their versions for Zed. Each is under the MIT license."
    }
    Column {
        width: parent.width
        spacing: 4

        Repeater {
            model: root.themes

            Flow {
                id: theme

                required property var modelData

                width: parent.width
                spacing: 10

                AppLink {
                    text: theme.modelData.name
                    url: theme.modelData.url
                }
                AppText {
                    text: theme.modelData.by
                    font.pixelSize: 13
                }
            }
        }
    }

    Heading { text: "Licenses" }
    Paragraph {
        text: "Videous is also built from about 40 Rust libraries, each under its own open-source license (mostly MIT or Apache-2.0). The license texts list all of them, and which file of Videous came from where."
    }
    LicensesLink {}
}
