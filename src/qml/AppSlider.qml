// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import QtQuick.Controls.Basic
import videous

// The bar with a square handle used for seeking and for the volume.
Slider {
    id: root

    // The filled part is dimmer while nothing plays.
    property bool lit: true

    // The wheel turned one notch: 1 for up, -1 for down.
    signal wheelStep(int direction)

    implicitHeight: 24
    padding: 0
    focusPolicy: Qt.NoFocus

    background: Rectangle {
        y: (root.height - height) / 2
        width: root.width
        height: 6
        radius: Theme.retro ? 0 : 3
        color: Theme.track

        Rectangle {
            width: root.visualPosition * parent.width
            height: parent.height
            radius: parent.radius
            color: root.lit ? Theme.bar : Theme.hatch

            Behavior on color {
                ColorAnimation { duration: 400 }
            }
        }
    }

    handle: Rectangle {
        // Centered on the value, so it sticks out by half at both ends.
        x: root.visualPosition * root.width - width / 2
        y: (root.height - height) / 2
        width: 16
        height: 16
        visible: root.enabled
        radius: Theme.retro ? 0 : 8
        color: Theme.border

        Rectangle {
            anchors.fill: parent
            anchors.margins: 1
            radius: parent.radius
            color: Theme.retro ? Theme.text : "#e8e8e8"
        }
    }

    WheelHandler {
        property real turned: 0

        acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
        onWheel: event => {
            // One notch is 120. Finer wheels send parts of it, which add up.
            turned += event.angleDelta.y
            const notches = Math.trunc(turned / 120)
            turned -= notches * 120
            for (let i = 0; i < Math.abs(notches); ++i) {
                root.wheelStep(Math.sign(notches))
            }
        }
    }
}
