// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import videous

// Asks for the name of a playlist.
AppPopup {
    id: root

    property string oldName: ""
    property string typedName: ""
    // What to do with the name.
    property var action: null

    readonly property string cleanName: typedName.trim()
    readonly property bool usable: cleanName === oldName || Playlists.isFreeName(cleanName)

    // `name` is what the box starts with. It may stay as it is if it is `current`.
    function ask(newTitle: string, name: string, current: string, newAction: var) : void {
        title = newTitle
        oldName = current
        typedName = name
        action = newAction
        open()
    }

    function accept() : void {
        if (usable && cleanName !== "") {
            close()
            action(cleanName)
        }
    }

    width: Math.min(parent.width, 360)
    height: 156
    onOpened: {
        field.forceActiveFocus()
        field.selectAll()
    }

    AppTextField {
        id: field

        width: parent.width
        value: root.typedName
        onTextEdited: root.typedName = text
        onAccepted: root.accept()
    }
    AppText {
        anchors.top: field.bottom
        anchors.topMargin: 6
        visible: root.cleanName !== "" && !root.usable
        text: "This name is taken or can't be used"
        color: Theme.danger
        font.pixelSize: 12
    }
    AppButton {
        anchors {
            right: parent.right
            bottom: parent.bottom
        }
        text: "OK"
        enabled: root.usable && root.cleanName !== ""
        Keys.onReturnPressed: root.accept()
        onClicked: root.accept()
    }
}
