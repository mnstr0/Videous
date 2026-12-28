// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import videous

// The full license text of everything that comes from other projects.
TextPopup {
    id: root

    required property var backend

    title: "Licenses"
    width: Math.min(parent.width, 680)

    Repeater {
        // The texts are long, so they are only made when someone looks.
        model: root.visible ? root.backend.noticeNames() : []

        Column {
            id: notice

            required property string modelData

            width: parent.width
            spacing: 4

            AppText {
                text: notice.modelData
                font.weight: Font.DemiBold
            }
            AppText {
                width: parent.width
                visible: text !== ""
                wrapMode: Text.Wrap
                text: root.backend.noticeCredit(notice.modelData)
                font.pixelSize: 13
            }
            AppText {
                width: parent.width
                wrapMode: Text.Wrap
                text: root.backend.noticeLicense(notice.modelData)
                color: Theme.mutedText
                font.family: Theme.monoFontFamily
                font.pixelSize: 11
            }
        }
    }
}
