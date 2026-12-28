// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import videous

SettingsPage {
    id: root

    required property Actions actions

    property string searched: ""

    readonly property var panelKeys: [
        { text: "Move up or down", keys: "W / S" },
        { text: "Select several files", keys: "Shift+W / Shift+S" },
        { text: "Move the selected files", keys: "Alt+Shift+W / Alt+Shift+S" },
        { text: "Play", keys: "F" },
        { text: "Remove", keys: "X" },
        { text: "Previous or next playlist", keys: "Q / E" },
        { text: "Rename the playlist", keys: "F2" },
        { text: "New playlist", keys: "Ctrl+T" },
        { text: "Remove the playlist", keys: "Ctrl+W" },
        { text: "Search", keys: "Ctrl+F" },
        { text: "Select all", keys: "Ctrl+A" },
        { text: "Back to the video", keys: "Esc" }
    ]

    // Whether an action's name or one of its keys has the searched text in it.
    function matches(name: string) : bool {
        const wanted = searched.trim().toLowerCase()
        return [actions.text(name), ...actions.keys[name]].some(text => text.toLowerCase().includes(wanted))
    }

    title: "Shortcuts"

    AppTextField {
        width: parent.width
        placeholderText: "Search for an action or a key"
        onTextEdited: root.searched = text
        // Keep the text when the box is left.
        value: root.searched
    }

    SettingsGroup {
        description: "Click a key to change or remove it, or + to add another."

        Repeater {
            model: root.actions.names

            SettingsRow {
                id: row

                required property string modelData

                title: root.actions.text(modelData)
                visible: root.matches(modelData)

                Row {
                    spacing: 6

                    AppButton {
                        visible: root.actions.changedKeys.includes(row.modelData)
                        text: "Reset"
                        onClicked: {
                            add.forceActiveFocus()
                            Shortcuts.resetKeys(row.modelData)
                        }
                    }
                    Repeater {
                        model: root.actions.keys[row.modelData]

                        AppButton {
                            required property string modelData

                            text: modelData
                            onClicked: keyPopup.ask(row.modelData, modelData, add)
                        }
                    }
                    AppButton {
                        id: add

                        text: "+"
                        onClicked: keyPopup.ask(row.modelData, "", add)
                    }
                }
            }
        }
    }
    AppButton {
        text: "Reset All Shortcuts…"
        onClicked: confirmPopup.ask("Reset Shortcuts", "Give every action its usual keys?", "Reset",
                                    () => Shortcuts.resetAllKeys())
    }

    SettingsGroup {
        title: "In the playlist"
        description: "While the playlist has the keyboard, these keys come first. They can't be changed."

        Repeater {
            model: root.panelKeys

            SettingsRow {
                id: panelRow

                required property var modelData

                title: modelData.text

                AppText {
                    text: panelRow.modelData.keys
                    color: Theme.mutedText
                    font.pixelSize: 13
                }
            }
        }
    }

    KeyPopup {
        id: keyPopup

        actions: root.actions
    }
    ConfirmPopup {
        id: confirmPopup
    }
}
