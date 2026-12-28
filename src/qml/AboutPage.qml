// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import videous

SettingsPage {
    id: root

    required property var backend

    title: "About"

    SettingsGroup {
        SettingsRow {
            title: "Videous " + root.backend.version()
            description: "A local video player for Linux. Free software under the GNU General Public License, version 3 or later."
        }
    }
    AppText {
        width: parent.width
        wrapMode: Text.Wrap
        text: root.backend.credits()
        color: Theme.mutedText
        font.family: Theme.monoFontFamily
        font.pixelSize: 11
    }
}
