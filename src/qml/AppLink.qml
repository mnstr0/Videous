// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import QtQuick.Controls.Basic
import videous

// Underlined text to click. Opens `url` in the web browser if it has one.
AbstractButton {
    id: root

    property string url: ""

    text: url
    focusPolicy: Qt.TabFocus
    opacity: hovered ? 0.8 : 1
    onClicked: {
        if (url !== "") {
            Qt.openUrlExternally(url)
        }
    }
    Keys.onPressed: event => {
        if ([Qt.Key_F, Qt.Key_Return, Qt.Key_Enter].includes(event.key)) {
            event.accepted = true
            click()
        }
    }

    contentItem: AppText {
        text: root.text
        color: Theme.accent
        font.pixelSize: 13
        font.underline: true
        elide: Text.ElideRight
    }
    background: Rectangle {
        color: root.activeFocus ? Theme.hover : "transparent"
    }

    HoverHandler {
        cursorShape: Qt.PointingHandCursor
    }
}
