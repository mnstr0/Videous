// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import QtQuick.Controls.Basic
import videous

// A menu entry that runs a named action and shows its key.
MenuItem {
    id: root

    required property Actions actions
    required property string actionName

    implicitHeight: 26
    implicitWidth: label.implicitWidth + keys.implicitWidth + 48
    text: actions.backend.actionText(actionName)
    onTriggered: actions.trigger(actionName)

    contentItem: Item {
        Text {
            id: label

            anchors.verticalCenter: parent.verticalCenter
            text: root.text
            color: Theme.text
            font.family: Theme.fontFamily
            font.pixelSize: 14
        }
        Text {
            id: keys

            anchors {
                verticalCenter: parent.verticalCenter
                right: parent.right
            }
            text: root.actions.shortcutText(root.actionName)
            color: Theme.mutedText
            font.family: Theme.fontFamily
            font.pixelSize: 12
        }
    }
    background: Rectangle {
        color: root.highlighted ? Theme.pressed : "transparent"
    }
}
