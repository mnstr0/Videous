// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import QtQuick.Controls.Basic
import videous

// An on/off switch. The owner changes the setting when it is flipped.
AbstractButton {
    id: root

    required property bool on

    signal flipped(bool on)

    implicitWidth: 32
    implicitHeight: 18
    focusPolicy: Qt.TabFocus
    onClicked: flipped(!on)

    background: Rectangle {
        radius: Theme.retro ? 0 : height / 2
        color: root.on ? Theme.bar : Theme.track
        border.width: root.on ? 0 : 1
        border.color: Theme.border

        Rectangle {
            x: root.on ? parent.width - width - 2 : 2
            y: 2
            width: 14
            height: 14
            radius: Theme.retro ? 0 : 7
            // The retro knob looks like a gap in the bar.
            color: !Theme.retro ? "white" : root.on ? Theme.background : Theme.mutedText

            Behavior on x {
                NumberAnimation { duration: 80 }
            }
        }
    }
}
