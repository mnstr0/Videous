// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import videous
import videous.native

SettingsPage {
    id: root

    title: "General"

    PortalFileDialog {
        id: folderDialog

        onAccepted: paths => Settings.screenshotFolder = paths[0]
    }

    SettingsGroup {
        title: "Window"

        SettingsRow {
            title: "Show the toolbar"
            description: "The bar with the play button, the title and the volume."

            AppSwitch {
                on: Settings.showToolbar
                onFlipped: on => Settings.showToolbar = on
            }
        }
        SettingsRow {
            title: "Remember the window's size"

            AppSwitch {
                on: Settings.rememberWindow
                onFlipped: on => Settings.rememberWindow = on
            }
        }
        SettingsRow {
            title: "Start in full screen"
            description: "When a video is opened from the file manager or a terminal."

            AppSwitch {
                on: Settings.startFullscreen
                onFlipped: on => Settings.startFullscreen = on
            }
        }
    }

    SettingsGroup {
        title: "Recent files"

        SettingsRow {
            title: "Files in the \"Open Recent\" menu"

            AppNumber {
                value: Settings.recentFiles
                to: 30
                onPicked: value => Settings.recentFiles = value
            }
        }
        SettingsRow {
            title: "Forget all played files"
            description: "Also forgets where you stopped watching."

            AppButton {
                text: "Forget"
                onClicked: History.clear()
            }
        }
    }

    SettingsGroup {
        title: "Messages over the video"

        SettingsRow {
            title: "Show messages"
            description: "Such as the new volume or the time after a jump."

            AppSwitch {
                on: Settings.showMessages
                onFlipped: on => Settings.showMessages = on
            }
        }
        SettingsRow {
            title: "Text size"

            AppNumber {
                enabled: Settings.showMessages
                value: Settings.messageSize
                from: 12
                to: 72
                step: 2
                onPicked: value => Settings.messageSize = value
            }
        }
    }

    SettingsGroup {
        title: "Screenshots"

        SettingsRow {
            title: "Folder"
            description: Settings.screenshotFolder !== "" ? Settings.screenshotFolder : "Your Pictures folder"

            Row {
                spacing: 6

                AppButton {
                    visible: Settings.screenshotFolder !== ""
                    text: "Reset"
                    onClicked: Settings.screenshotFolder = ""
                }
                AppButton {
                    text: "Choose…"
                    onClicked: folderDialog.showFolders("Folder for Screenshots")
                }
            }
        }
        SettingsRow {
            title: "File type"

            AppDropdown {
                options: [
                    { id: "png", label: "PNG" },
                    { id: "jpg", label: "JPEG" },
                    { id: "webp", label: "WebP" }
                ]
                value: Settings.screenshotFormat
                onPicked: id => Settings.screenshotFormat = id
            }
        }
    }
}
