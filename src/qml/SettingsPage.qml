// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import QtQuick.Controls.Basic
import videous

// A page of the settings popup. It scrolls when it is too tall.
Flickable {
    id: root

    required property string title
    default property alias groups: column.data

    contentHeight: column.height
    boundsBehavior: Flickable.StopAtBounds
    clip: true
    ScrollBar.vertical: AppScrollBar {}

    // Scrolls so that `item`, somewhere on this page, can be seen.
    function reveal(item: Item) : void {
        const top = item.mapToItem(column, 0, 0).y - 24
        const bottom = top + item.height + 48
        if (top < contentY) {
            contentY = Math.max(0, top)
        } else if (bottom > contentY + height) {
            contentY = Math.max(0, Math.min(contentHeight, bottom) - height)
        }
    }

    Column {
        id: column

        width: root.width - 16
        spacing: 20

        AppText {
            text: root.title
            font.pixelSize: 18
            font.weight: Font.DemiBold
        }
    }
}
