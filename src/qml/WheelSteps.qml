// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick

// Turns wheel movement into whole notches.
WheelHandler {
    id: root

    property real turned: 0

    // The wheel turned one notch: 1 for up, -1 for down.
    signal stepped(int direction, int modifiers)

    acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
    onWheel: event => {
        // One notch is 120. Finer wheels send parts of it, which add up.
        turned += orientation === Qt.Vertical ? event.angleDelta.y : event.angleDelta.x
        const notches = Math.trunc(turned / 120)
        turned -= notches * 120
        for (let i = 0; i < Math.abs(notches); ++i) {
            stepped(Math.sign(notches), event.modifiers)
        }
    }
}
