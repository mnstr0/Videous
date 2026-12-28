// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import videous

SettingsPage {
    id: root

    required property Actions actions

    title: "Playlist"

    SettingsGroup {
        title: "Playing"

        SettingsRow {
            title: "Repeat"
            description: root.actions.withShortcut("What happens when a file ends", "repeat")

            AppDropdown {
                options: root.actions.repeatModes
                value: Settings.repeat
                onPicked: id => Settings.repeat = id
            }
        }
        SettingsRow {
            title: "Shuffle"
            description: "Plays the files in a random order, each one once."

            AppSwitch {
                on: Settings.shuffle
                onFlipped: root.actions.toggleShuffle()
            }
        }
        SettingsRow {
            title: "Load the whole folder"
            description: "Opening one file also lists the other videos and music in its folder."

            AppSwitch {
                on: Settings.loadSiblings
                onFlipped: on => Settings.loadSiblings = on
            }
        }
    }

    SettingsGroup {
        title: "Panel"

        SettingsRow {
            title: "Side"
            description: "The Now Playing panel is on the other side."

            AppDropdown {
                options: [
                    { id: "left", label: "Left" },
                    { id: "right", label: "Right" }
                ]
                value: Settings.playlistSide
                onPicked: id => Settings.playlistSide = id
            }
        }
        SettingsRow {
            title: "Open at the edge in full screen"
            description: "Shows the playlist while the mouse is at its side of the screen."

            AppSwitch {
                on: Settings.playlistOnHover
                onFlipped: on => Settings.playlistOnHover = on
            }
        }
    }
}
