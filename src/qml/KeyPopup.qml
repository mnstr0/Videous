// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import videous
import videous.native

// Waits for a key press and gives that key to an action.
AppPopup {
    id: root

    required property Actions actions

    property string actionName: ""
    // The key to replace. Empty adds one.
    property string oldKey: ""
    // A pressed key that another action has. Empty while waiting for a key.
    property string takenKey: ""
    // What gets the keyboard afterwards.
    property Item returnTo: null

    function ask(name: string, key: string, returnItem: Item) : void {
        actionName = name
        oldKey = key
        takenKey = ""
        returnTo = returnItem
        open()
    }

    function press(key: string) : void {
        const owner = Shortcuts.owner(key)
        if (owner === "" || owner === actionName) {
            finish(key)
        } else {
            takenKey = key
            replace.forceActiveFocus()
        }
    }

    function finish(key: string) : void {
        close()
        Shortcuts.replaceKey(actionName, oldKey, key)
    }

    title: actions.text(actionName)
    width: Math.min(parent.width, 420)
    height: 156
    onOpened: listener.forceActiveFocus()
    onClosed: returnTo.forceActiveFocus()

    Desktop {
        id: desktop
    }

    Item {
        id: listener

        anchors.fill: parent
        // Escape is left alone, so it closes the popup.
        Keys.onPressed: event => {
            if (event.key === Qt.Key_Escape) {
                return
            }
            event.accepted = true
            const key = desktop.keyText(event.key, event.modifiers)
            if (key !== "" && !event.isAutoRepeat) {
                root.press(key)
            }
        }
    }
    AppText {
        width: parent.width
        wrapMode: Text.Wrap
        text: root.takenKey === "" ? "Press the new key, or Esc to cancel."
              : root.takenKey + " is the key for “" + root.actions.text(Shortcuts.owner(root.takenKey))
                + "”. Take it from there?"
    }
    Row {
        anchors {
            right: parent.right
            bottom: parent.bottom
        }
        spacing: 8

        AppButton {
            visible: root.takenKey === "" && root.oldKey !== ""
            text: "Remove " + root.oldKey
            focusPolicy: Qt.NoFocus
            onClicked: root.finish("")
        }
        AppButton {
            id: cancel

            text: "Cancel"
            Keys.onReturnPressed: click()
            Keys.onRightPressed: replace.forceActiveFocus()
            onClicked: root.close()
        }
        AppButton {
            id: replace

            visible: root.takenKey !== ""
            text: "Take " + root.takenKey
            Keys.onReturnPressed: click()
            Keys.onLeftPressed: cancel.forceActiveFocus()
            onClicked: root.finish(root.takenKey)
        }
    }
}
