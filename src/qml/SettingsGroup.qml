// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import videous

// A titled box of rows.
Column {
    id: root

    property string title: ""
    property string description: ""
    default property alias rows: box.data

    width: parent?.width ?? 0
    spacing: 8

    AppText {
        visible: root.title !== ""
        text: root.title
        font.weight: Font.DemiBold
    }
    AppText {
        visible: root.description !== ""
        width: parent.width
        wrapMode: Text.Wrap
        text: root.description
        color: Theme.mutedText
        font.pixelSize: 12
    }
    Rectangle {
        width: parent.width
        height: box.height + 2
        radius: Theme.radius
        color: "transparent"
        border.color: Theme.border

        Column {
            id: box

            x: 1
            y: 1
            width: parent.width - 2
        }
    }
}
