// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import QtQuick.Controls.Basic
import videous

// A flat button showing one icon.
ToolButton {
    id: root

    property string iconName: ""
    property string tooltip: ""
    // Shown in the accent color with a dot, for something that is turned on.
    property bool lit: false
    property color hoverColor: Theme.hover
    property color pressedColor: Theme.pressed
    property color hoverIconColor: Theme.text

    implicitWidth: 28
    implicitHeight: 28
    padding: 0
    focusPolicy: Qt.NoFocus
    opacity: enabled ? 1 : 0.4
    display: AbstractButton.IconOnly

    icon.source: Theme.iconFolder + iconName + ".svg"
    icon.width: 16
    icon.height: 16
    icon.color: lit ? Theme.accent : hovered ? hoverIconColor : Theme.text

    background: Rectangle {
        radius: Theme.smallRadius
        color: root.pressed ? root.pressedColor : root.hovered ? root.hoverColor : "transparent"
    }

    Rectangle {
        anchors {
            horizontalCenter: parent.horizontalCenter
            bottom: parent.bottom
            bottomMargin: 1
        }
        visible: root.lit
        width: 3
        height: 3
        radius: Theme.retro ? 0 : 1.5
        color: Theme.accent
    }

    AppToolTip {
        text: root.tooltip
        visible: root.hovered && !root.pressed && root.tooltip !== ""
    }
}
