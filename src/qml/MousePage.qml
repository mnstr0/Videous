// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import videous

SettingsPage {
    id: root

    required property Actions actions

    title: "Mouse"

    SettingsGroup {
        title: "Over the video"
        description: "What the mouse does while it is over the picture."

        Repeater {
            model: Shortcuts.mouseInputs()

            SettingsRow {
                id: row

                required property string modelData

                title: Shortcuts.mouseText(modelData)

                AppDropdown {
                    options: root.actions.choices
                    value: root.actions.mouse[row.modelData]
                    onPicked: id => Shortcuts.setMouseAction(row.modelData, id)
                }
            }
        }
    }
    AppButton {
        text: "Reset Mouse…"
        onClicked: confirmPopup.ask("Reset Mouse", "Give every button and the wheel their usual actions?", "Reset",
                                    () => Shortcuts.resetMouse())
    }

    ConfirmPopup {
        id: confirmPopup
    }
}
