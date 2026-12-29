// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import videous

SettingsPage {
    title: "Audio"

    SettingsGroup {
        title: "Exclusive output (ALSA)"

        SettingsRow {
            title: "Exclusive output"
            description: "Plays straight to the sound card, so that a DAC gets the file's own samples (bit-perfect). "
                         + "While a file is open, other apps can't use the card and the desktop's volume has no effect on it."

            AppSwitch {
                on: Settings.exclusive
                onFlipped: on => Settings.exclusive = on
            }
        }
        SettingsRow {
            id: cardRow

            readonly property string card: Settings.soundCard || SoundCards.suggested()
            readonly property string volumeControl: SoundCards.volumeControl(card)

            title: "Sound card"
            description: volumeControl !== "" ? "The volume bar moves this card's own volume control, which keeps the samples as they are."
                         : "This card has no volume control of its own. Only a volume of 100% keeps the samples as they are."

            AppDropdown {
                options: SoundCards.selectors().map(card => ({ id: card, label: SoundCards.name(card) }))
                value: cardRow.card
                onPicked: id => Settings.soundCard = id
            }
        }
    }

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
