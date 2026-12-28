// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import videous

// A strip along the inner side of a panel that changes its width when dragged.
MouseArea {
    id: root

    // The side of the window that the panel is on.
    required property bool atLeft

    signal resized(int width)

    x: atLeft ? parent.width - width : 0
    width: 5
    height: parent.height
    cursorShape: Qt.SplitHCursor
    preventStealing: true

    onPositionChanged: event => {
        const x = mapToItem(parent, event.x, 0).x
        resized(Math.round(Math.max(180, Math.min(1000, atLeft ? x : parent.width - x))))
    }
}
