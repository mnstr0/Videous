// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import QtQuick.Controls.Basic
import videous

// A box to type in. `picked` runs when Enter is pressed or the box is left.
TextField {
    id: root

    property string value: ""

    signal picked(string value)

    implicitWidth: 180
    implicitHeight: 28
    leftPadding: 8
    rightPadding: 8
    topPadding: 0
    bottomPadding: 0
    verticalAlignment: TextInput.AlignVCenter
    selectByMouse: true
    text: value
    color: acceptableInput ? Theme.text : Theme.danger
    placeholderTextColor: Theme.mutedText
    selectionColor: Theme.bar
    selectedTextColor: Theme.background
    font.family: Theme.fontFamily
    font.pixelSize: 13

    onEditingFinished: {
        const typed = text.trim()
        if (typed !== value) {
            picked(typed)
        }
        // Typing broke the link to the setting, so make it again.
        text = Qt.binding(() => value)
    }

    background: Rectangle {
        radius: Theme.smallRadius
        color: "transparent"
        border.color: root.activeFocus ? Theme.text : Theme.border
    }
}
