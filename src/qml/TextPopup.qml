// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import videous

// A popup with something long to read. W and S or the up and down keys scroll
// it, and Tab moves between its links.
AppPopup {
    id: root

    default property alias texts: page.groups

    height: Math.min(parent.height - 40, 700)
    onOpened: {
        page.contentY = 0
        page.forceActiveFocus()
    }

    SettingsPage {
        id: page

        anchors.fill: parent

        function scroll(distance: real) : void {
            contentY = Math.max(0, Math.min(Math.max(0, contentHeight - height), contentY + distance))
        }

        Keys.onPressed: event => {
            switch (event.key) {
            case Qt.Key_W:
            case Qt.Key_Up: scroll(-80); break
            case Qt.Key_S:
            case Qt.Key_Down: scroll(80); break
            case Qt.Key_PageUp: scroll(-height * 0.9); break
            case Qt.Key_PageDown: scroll(height * 0.9); break
            case Qt.Key_Home: scroll(-contentHeight); break
            case Qt.Key_End: scroll(contentHeight); break
            default: return
            }
            event.accepted = true
        }
    }
}
