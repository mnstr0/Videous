// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import QtQuick.Controls.Basic
import videous

ToolTip {
    id: root

    delay: 600
    padding: 6

    contentItem: Text {
        text: root.text
        color: Theme.text
        font.family: Theme.fontFamily
        font.pixelSize: 12
    }
    background: Rectangle {
        radius: Theme.smallRadius
        color: Theme.popover
        border.color: Theme.border
    }
}
