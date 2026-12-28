// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Window
import videous

// A page of the settings popup, or of another one with a lot in it. It scrolls
// when it is too tall, and keeps the control that has the keyboard in view.
Flickable {
    id: root

    property string title: ""
    readonly property Item focused: Window.activeFocusItem
    default property alias groups: column.data

    contentHeight: column.height
    boundsBehavior: Flickable.StopAtBounds
    clip: true
    ScrollBar.vertical: AppScrollBar {}

    onFocusedChanged: {
        for (let above = focused?.parent; above; above = above.parent) {
            if (above === column) {
                reveal(focused)
                return
            }
        }
    }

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
            visible: text !== ""
            text: root.title
            font.pixelSize: 18
            font.weight: Font.DemiBold
        }
    }
}
