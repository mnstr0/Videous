// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import QtQuick.Controls.Basic
import videous

// A menu entry. An entry that opens another menu has an arrow at its end.
MenuItem {
    id: root

    property string keys: ""
    // Shows a check mark, for something that is chosen or turned on.
    property bool ticked: false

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
                right: keyLabel.left
                rightMargin: root.keys === "" ? 0 : 8
            }
            visible: root.subMenu !== null || root.ticked
            icon: root.ticked ? "check" : "chevron-right"
        }
    }
    background: Rectangle {
        radius: Theme.smallRadius
        color: root.highlighted ? Theme.pressed : "transparent"
    }
}
