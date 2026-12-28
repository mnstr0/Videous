// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import videous

// Asks for the name of a playlist or file.
AppPopup {
    id: root

    property string oldName: ""
    property string typedName: ""
    // Tells whether a name can be used.
    property var check: null
    // What to do with the name.
    property var action: null

    property bool selectEnding: true

    readonly property string cleanName: typedName.trim()
    readonly property bool usable: cleanName === oldName || (visible && check(cleanName))

    // `name` is what the box starts with. It may stay as it is if it is `current`.
    function ask(newTitle: string, name: string, current: string, newCheck: var, newAction: var) : void {
        title = newTitle
        oldName = current
        typedName = name
        check = newCheck
        action = newAction
        open()
    }

    function accept() : void {
        if (usable && cleanName !== "") {
            const name = cleanName
            close()
            if (name !== oldName) {
                action(name)
            }
        }
    }

    width: Math.min(parent.width, 360)
    height: 156
    onOpened: {
        field.forceActiveFocus()
        // For a file, without its ending.
        const dot = typedName.lastIndexOf(".")
        field.select(0, selectEnding || dot <= 0 ? typedName.length : dot)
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
