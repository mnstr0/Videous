// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import QtQuick.Layouts
import videous

// One setting: what it is on the left, its control on the right.
Rectangle {
    id: root

    required property string title
    property string description: ""
    default property alias control: holder.data

    implicitHeight: Math.max(labels.implicitHeight, holder.implicitHeight) + 16
    width: parent?.width ?? 0
    color: holder.activeFocus ? Theme.hover : "transparent"

    // A line above every row but the first.
    Rectangle {
        visible: root.y > 0
        width: parent.width
        height: 1
        color: Theme.border
    }

    RowLayout {
        anchors {
            fill: parent
            leftMargin: 12
            rightMargin: 12
        }
        spacing: 16

        Column {
            id: labels

            Layout.fillWidth: true
            spacing: 2

            AppText {
                width: parent.width
                wrapMode: Text.Wrap
                text: root.title
            }
            AppText {
                width: parent.width
                visible: root.description !== ""
                wrapMode: Text.Wrap
                text: root.description
                color: Theme.mutedText
                font.pixelSize: 12
            }
        }
        FocusScope {
            id: holder

            implicitWidth: childrenRect.width
            implicitHeight: childrenRect.height
        }
    }
}
