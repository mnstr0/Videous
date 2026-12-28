// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import videous
import videous.native

SettingsPage {
    id: root

    title: "Subtitles"

    PortalFileDialog {
        id: folderDialog

        onAccepted: paths => {
            if (!Settings.subtitleFolders.includes(paths[0])) {
                Settings.subtitleFolders = Settings.subtitleFolders.concat(paths[0])
            }
        }
    }

    SettingsGroup {
        title: "Choosing"
        description: "These are used from the next file you open."

        SettingsRow {
            title: "Show subtitles"
            description: "Turns them on when a file has them."

            AppSwitch {
                on: Settings.showSubtitles
                onFlipped: on => Settings.showSubtitles = on
            }
        }
        SettingsRow {
            title: "Preferred language"
            description: "Language codes, best first, such as en,ja."

            AppTextField {
                value: Settings.subtitleLanguage
                onPicked: value => Settings.subtitleLanguage = value
            }
        }
        SettingsRow {
            title: "More folders to search"
            description: "The video's own folder is always searched."

            AppButton {
                text: "Add…"
                onClicked: folderDialog.showFolders("Folder with Subtitles")
            }
        }
        Repeater {
            model: Settings.subtitleFolders

            SettingsRow {
                id: folder

                required property string modelData

                title: modelData

                AppButton {
                    text: "Remove"
                    onClicked: Settings.subtitleFolders = Settings.subtitleFolders.filter(path => path !== folder.modelData)
                }
            }
        }
    }

    SettingsGroup {
        title: "Look"
        description: "Subtitles that bring their own style keep it."

        SettingsRow {
            title: "Font"

            AppDropdown {
                options: ["sans-serif", "serif", "monospace"].concat(Qt.fontFamilies())
                         .map(family => ({ id: family, label: family }))
                value: Settings.subtitleFont
                onPicked: id => Settings.subtitleFont = id
            }
        }
        SettingsRow {
            title: "Size"

            AppNumber {
                value: Settings.subtitleSize
                from: 10
                to: 150
                step: 2
                onPicked: value => Settings.subtitleSize = value
            }
        }
        SettingsRow {
            title: "Color"

            ColorField {
                value: Settings.subtitleColor
                onPicked: value => Settings.subtitleColor = value
            }
        }
        SettingsRow {
            title: "Border color"

            ColorField {
                value: Settings.subtitleBorderColor
                onPicked: value => Settings.subtitleBorderColor = value
            }
        }
        SettingsRow {
            title: "Border width"

            AppNumber {
                value: Settings.subtitleBorderSize
                to: 10
                step: 0.5
                onPicked: value => Settings.subtitleBorderSize = value
            }
        }
    }
}
