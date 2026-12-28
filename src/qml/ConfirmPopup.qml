// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import videous

// Asks before something is removed.
AppPopup {
    id: root

    property string question: ""
    property string buttonText: ""
    // What to do after a yes.
    property var action: null

    function ask(newTitle: string, newQuestion: string, newButtonText: string, newAction: var) : void {
        title = newTitle
        question = newQuestion
        buttonText = newButtonText
        action = newAction
        open()
    }

    width: Math.min(parent.width, 400)
    height: 118 + label.height
    onOpened: cancel.forceActiveFocus()

    AppText {
        id: label

        width: parent.width
        wrapMode: Text.Wrap
        text: root.question
    }
    Row {
        anchors {
            right: parent.right
            bottom: parent.bottom
        }
        spacing: 8

        AppButton {
            id: cancel

            text: "Cancel"
            Keys.onReturnPressed: click()
            Keys.onRightPressed: confirm.forceActiveFocus()
            onClicked: root.close()
        }
        AppButton {
            id: confirm

            text: root.buttonText
            Keys.onReturnPressed: click()
            Keys.onLeftPressed: cancel.forceActiveFocus()
            onClicked: {
                root.close()
                root.action()
            }
        }
    }
}
