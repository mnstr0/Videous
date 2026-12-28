// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import QtQuick.Controls.Basic
import videous

Menu {
    id: root

    padding: 5
    // As wide as the widest entry.
    contentWidth: {
        let widest = 190
        for (let i = 0; i < count; ++i) {
            widest = Math.max(widest, itemAt(i)?.implicitWidth ?? 0)
        }
        return widest
    }

    // Used for entries that open another menu.
    delegate: AppMenuItem {}

    background: Rectangle {
        radius: Theme.radius
        color: Theme.popover
        border.color: Theme.border
    }
}
