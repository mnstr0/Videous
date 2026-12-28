// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import QtQuick.Controls.Basic
import videous

// A menu entry. An entry that opens another menu has an arrow at its end.
MenuItem {
    id: root

    property string keys: ""

    implicitHeight: 26
    implicitWidth: label.implicitWidth + keyLabel.implicitWidth + 48
    arrow: null

    contentItem: Item {
        AppText {
            id: label

            anchors.verticalCenter: parent.verticalCenter
            text: root.text
        }
        AppText {
            id: keyLabel

            anchors {
                verticalCenter: parent.verticalCenter
                right: parent.right
            }
            text: root.keys
            color: Theme.mutedText
            font.pixelSize: 12
        }
        AppIcon {
            anchors {
                verticalCenter: parent.verticalCenter
                right: parent.right
            }
            visible: root.subMenu !== null
            icon: "chevron-right"
        }
    }
    background: Rectangle {
        radius: Theme.smallRadius
        color: root.highlighted ? Theme.pressed : "transparent"
    }
}
