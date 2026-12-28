// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import videous

SettingsPage {
    title: "Audio"

    SettingsGroup {
        SettingsRow {
            title: "Volume step"
            description: "Shift+W, Shift+S and the mouse wheel on the volume bar."

            AppNumber {
                value: Settings.volumeStep
                from: 1
                to: 25
                unit: "%"
                onPicked: value => Settings.volumeStep = value
            }
        }
        SettingsRow {
            title: "Preferred language"
            description: "Language codes, best first, such as en,ja. Used from the next file. Leave it empty to let the file decide."

            AppTextField {
                value: Settings.audioLanguage
                onPicked: value => Settings.audioLanguage = value
            }
        }
    }
}
