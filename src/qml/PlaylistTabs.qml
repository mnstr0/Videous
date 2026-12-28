// SPDX-FileCopyrightText: 2023 George Florea Bănuș <georgefb899@gmail.com>
// SPDX-FileCopyrightText: 2025 Muhammet Sadık Uğursoy <sadikugursoy@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later
// The menus follow Haruna's (src/Playlist/PlaylistTabDelegate.qml and PlaylistTabBar.qml).

import QtQuick
import videous

// The row of tabs above the playlist, one for each playlist.
Item {
    id: root

    required property MpvVideo video

    readonly property bool menuOpen: menu.visible

    signal createRequested()
    signal renameRequested(int tab)
    signal removeRequested(int tab)

    implicitHeight: 30

    // Scrolls so that the chosen tab can be seen.
    function reveal() : void {
        const tab = tabs.itemAt(Playlists.visibleIndex)
        if (tab) {
            view.contentX = Math.max(0, Math.min(tab.x, Math.max(view.contentX, tab.x + tab.width - view.width)))
        }
    }

    Connections {
        target: Playlists

        // The new tabs get their places a moment later.
        function onNamesChanged() : void {
            Qt.callLater(root.reveal)
        }
        function onChanged() : void {
            Qt.callLater(root.reveal)
        }
    }

    Flickable {
        id: view

        anchors.fill: parent
        contentWidth: row.width
        boundsBehavior: Flickable.StopAtBounds
        clip: true

        Row {
            id: row

            Repeater {
                id: tabs

                model: Playlists.names

                Rectangle {
                    id: tab

                    required property int index
                    required property string modelData

                    readonly property bool chosen: index === Playlists.visibleIndex
                    readonly property bool active: index === Playlists.activeIndex && root.video.hasFile

                    width: Math.min(128, label.implicitWidth + (active ? 18 : 0) + (index > 0 ? 18 : 0) + 24)
                    height: root.height
                    color: chosen ? Theme.track : index === area.hoveredTab ? Theme.hover : "transparent"

                    Rectangle {
                        anchors.right: parent.right
                        width: 1
                        height: parent.height
                        color: Theme.border
                    }
                    // Where a dragged tab will land.
                    Rectangle {
                        visible: area.target === tab.index
                        x: area.pressedTab < tab.index ? parent.width - 2 : 0
                        width: 2
                        height: parent.height
                        color: Theme.accent
                    }
                    AppIcon {
                        id: mark

                        anchors.verticalCenter: parent.verticalCenter
                        x: 10
                        visible: tab.active
                        size: 12
                        icon: root.video.playing ? "play" : "pause"
                        color: Theme.accent
                    }
                    AppText {
                        id: label

                        anchors.verticalCenter: parent.verticalCenter
                        x: tab.active ? 28 : 12
                        width: parent.width - x - (tab.index > 0 ? 26 : 10)
                        elide: Text.ElideRight
                        text: tab.modelData
                        font.pixelSize: 13
                    }
                    IconButton {
                        anchors {
                            verticalCenter: parent.verticalCenter
                            right: parent.right
                            rightMargin: 6
                        }
                        z: 1
                        visible: tab.index > 0 && tab.chosen
                        implicitWidth: 18
                        implicitHeight: 18
                        icon.width: 12
                        icon.height: 12
                        iconName: "close"
                        onClicked: root.removeRequested(tab.index)
                    }
                }
            }
        }

        // Below the tabs' close buttons, which are drawn later.
        MouseArea {
            id: area

            property int pressedTab: -1
            property int hoveredTab: -1
            property real startX: 0
            // The tab whose place a dragged one will take, or -1.
            property int target: -1

            function tabAt(x: real) : int {
                return row.childAt(x, 5)?.index ?? -1
            }

            anchors.fill: row
            z: -1
            hoverEnabled: true
            preventStealing: true
            acceptedButtons: Qt.LeftButton | Qt.RightButton | Qt.MiddleButton
            onExited: hoveredTab = -1
            onPressed: event => {
                pressedTab = tabAt(event.x)
                startX = event.x
                if (event.button === Qt.LeftButton) {
                    Playlists.showTab(pressedTab)
                } else if (event.button === Qt.RightButton) {
                    menu.tab = pressedTab
                    menu.popup()
                } else if (pressedTab > 0) {
                    root.removeRequested(pressedTab)
                }
            }
            onPositionChanged: event => {
                hoveredTab = tabAt(event.x)
                const dragging = (pressedButtons & Qt.LeftButton) && pressedTab > 0
                        && (target >= 0 || Math.abs(event.x - startX) > 8)
                if (dragging) {
                    target = Math.max(1, tabAt(Math.max(0, Math.min(row.width - 1, event.x))))
                }
            }
            onReleased: {
                const place = target
                target = -1
                if (place > 0 && place !== pressedTab) {
                    Playlists.moveTab(pressedTab, place)
                }
            }
            onCanceled: target = -1
            onDoubleClicked: event => {
                if (event.button === Qt.LeftButton && pressedTab > 0) {
                    root.renameRequested(pressedTab)
                }
            }
        }
    }

    AppMenu {
        id: menu

        property int tab: 0

        AppMenuItem {
            text: "New Playlist…"
            keys: "Ctrl+T"
            onTriggered: root.createRequested()
        }
        AppMenuItem {
            text: "Rename…"
            keys: "F2"
            enabled: menu.tab > 0
            onTriggered: root.renameRequested(menu.tab)
        }
        AppMenuItem {
            text: "Make a Copy"
            onTriggered: Playlists.copyTab(menu.tab)
        }
        AppMenuSeparator {}
        AppMenuItem {
            text: "Remove…"
            keys: "Ctrl+W"
            enabled: menu.tab > 0
            onTriggered: root.removeRequested(menu.tab)
        }
    }
}
