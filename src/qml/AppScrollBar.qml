// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import QtQuick.Controls.Basic
import videous

ScrollBar {
    id: root

    policy: size < 1 ? ScrollBar.AlwaysOn : ScrollBar.AlwaysOff
    padding: 2

    contentItem: Rectangle {
        implicitWidth: 6
        implicitHeight: 24
        radius: Theme.retro ? 0 : 3
        color: root.pressed || root.hovered ? Theme.mutedText : Theme.border
    }
}
