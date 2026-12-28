// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Window
import videous

// Every setting, on pages listed at the left. Changes apply at once.
//
// W/S or the up and down keys move between the settings, A/D or left and right
// change a number or color, F, Space or Enter press a button, Q/E switch pages.
AppPopup {
    id: root

    required property var backend
    required property Actions actions

    readonly property var pages: [
        { title: "Appearance", component: appearance },
        { title: "General", component: general },
        { title: "Playback", component: playback },
        { title: "Playlist", component: playlist },
        { title: "Audio", component: audio },
        { title: "Subtitles", component: subtitles },
        { title: "Mouse", component: mouse },
        { title: "Shortcuts", component: shortcuts },
        { title: "About", component: about }
    ]
    property int pageIndex: 0

    // The theme under the mouse, shown before it is chosen. Empty for none.
    readonly property string previewedTheme: (loader.item as AppearancePage)?.previewedTheme ?? ""

    title: "Settings"
    width: Math.min(parent.width, Math.max(560, parent.width * 0.75))
    height: Math.min(parent.height, Math.max(320, parent.height * 0.75))

    onOpened: keys.forceActiveFocus()

    // Opens the popup on the list of themes.
    function selectTheme() : void {
        pageIndex = 0
        open()
        Qt.callLater(() => (loader.item as AppearancePage)?.focusThemes())
    }

    function showPage(index: int) : void {
        pageIndex = (index + pages.length) % pages.length
        keys.forceActiveFocus()
    }

    function moveFocus(forward: bool) : void {
        const start = keys.Window.activeFocusItem ?? keys
        start.nextItemInFocusChain(forward).forceActiveFocus(forward ? Qt.TabFocusReason : Qt.BacktabFocusReason)
    }

    // Runs a function of the control that has the keyboard, if it has one.
    function pressControl() : bool {
        const control = keys.Window.activeFocusItem
        if (typeof control?.click !== "function") {
            return false
        }
        control.click()
        return true
    }
    function changeControl(direction: int) : bool {
        const control = keys.Window.activeFocusItem
        if (typeof control?.change !== "function") {
            return false
        }
        control.change(direction)
        return true
    }

    Component { id: appearance; AppearancePage {} }
    Component { id: general; GeneralPage {} }
    Component { id: playback; PlaybackPage { actions: root.actions } }
    Component { id: playlist; PlaylistPage { actions: root.actions } }
    Component { id: audio; AudioPage {} }
    Component { id: subtitles; SubtitlesPage {} }
    Component { id: mouse; MousePage { actions: root.actions } }
    Component { id: shortcuts; ShortcutsPage { actions: root.actions } }
    Component { id: about; AboutPage { backend: root.backend } }

    FocusScope {
        id: keys

        anchors.fill: parent

        Keys.onPressed: event => {
            if (event.modifiers & ~(Qt.KeypadModifier | Qt.ShiftModifier)) {
                return
            }
            switch (event.key) {
            case Qt.Key_W:
            case Qt.Key_Up: root.moveFocus(false); break
            case Qt.Key_S:
            case Qt.Key_Down: root.moveFocus(true); break
            case Qt.Key_Q: root.showPage(root.pageIndex - 1); break
            case Qt.Key_E: root.showPage(root.pageIndex + 1); break
            case Qt.Key_A:
            case Qt.Key_Left: event.accepted = root.changeControl(-1); return
            case Qt.Key_D:
            case Qt.Key_Right: event.accepted = root.changeControl(1); return
            case Qt.Key_F:
            case Qt.Key_Return:
            case Qt.Key_Enter: event.accepted = root.pressControl(); return
            default: return
            }
            event.accepted = true
        }

        Column {
            id: sidebar

            width: 150
            spacing: 2

            Repeater {
                model: root.pages

                Rectangle {
                    id: tab

                    required property int index
                    required property var modelData

                    width: sidebar.width
                    height: 28
                    radius: Theme.smallRadius
                    color: index === root.pageIndex ? Theme.pressed : area.containsMouse ? Theme.hover : "transparent"

                    AppText {
                        x: 8
                        anchors.verticalCenter: parent.verticalCenter
                        text: tab.modelData.title
                    }
                    MouseArea {
                        id: area

                        anchors.fill: parent
                        hoverEnabled: true
                        onClicked: root.showPage(tab.index)
                    }
                }
            }
        }
        Rectangle {
            id: line

            x: sidebar.width + 8
            width: 1
            height: parent.height
            color: Theme.border
        }
        Loader {
            id: loader

            anchors {
                left: line.right
                leftMargin: 16
                right: parent.right
                top: parent.top
                bottom: parent.bottom
            }
            active: root.visible
            sourceComponent: root.pages[root.pageIndex].component
        }
        Connections {
            target: keys.Window.window

            // Keep the control that has the keyboard in view.
            function onActiveFocusItemChanged() : void {
                const page = loader.item as SettingsPage
                const item = keys.Window.activeFocusItem
                for (let above = item; page && above; above = above.parent) {
                    if (above === page) {
                        page.reveal(item)
                        return
                    }
                }
            }
        }
    }
}
