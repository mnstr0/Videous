// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import QtQuick.Controls.Basic
import videous

// A button with a thin outline, showing text and maybe an icon after it.
Button {
    id: root

    property string trailingIcon: ""

    implicitHeight: 28
    leftPadding: 10
    rightPadding: 10
    focusPolicy: Qt.TabFocus
    opacity: enabled ? 1 : 0.4

    contentItem: Row {
        spacing: 6

        AppText {
            anchors.verticalCenter: parent.verticalCenter
            width: Math.min(implicitWidth, 260)
            elide: Text.ElideRight
            text: root.text
            font.pixelSize: 13
        }
        AppIcon {
            anchors.verticalCenter: parent.verticalCenter
            visible: root.trailingIcon !== ""
            icon: root.trailingIcon
        }
    }
    background: Rectangle {
        radius: Theme.smallRadius
        color: root.pressed ? Theme.pressed : root.hovered || root.activeFocus ? Theme.hover : "transparent"
        border.color: root.activeFocus ? Theme.text : Theme.border
    }
}
