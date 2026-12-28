// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import QtQuick.Controls.Basic
import videous

// A flat button showing one icon.
ToolButton {
    id: root

    property string iconName: ""
    property string tooltip: ""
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
    icon.color: hovered ? hoverIconColor : Theme.text

    background: Rectangle {
        radius: Theme.smallRadius
        color: root.pressed ? root.pressedColor : root.hovered ? root.hoverColor : "transparent"
    }

    AppToolTip {
        text: root.tooltip
        visible: root.hovered && !root.pressed && root.tooltip !== ""
    }
}
