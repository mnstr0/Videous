// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import videous

// A short message in the corner of the video, such as "Volume 55%".
Rectangle {
    id: root

    function show(message: string) : void {
        if (!Settings.showMessages) {
            return
        }
        label.text = message
        opacity = 1
        timer.restart()
    }

    width: Math.min(label.implicitWidth, (parent?.width ?? 0) - 40) + 20
    height: label.height + 12
    radius: Theme.radius
    color: Theme.background
    border.color: Theme.border
    opacity: 0
    visible: opacity > 0

    Behavior on opacity {
        NumberAnimation { duration: 120 }
    }
    Timer {
        id: timer

        interval: 1500
        onTriggered: root.opacity = 0
    }
    AppText {
        id: label

        x: 10
        y: 6
        width: root.width - 20
        elide: Text.ElideMiddle
        font.pixelSize: Settings.messageSize
    }
}
