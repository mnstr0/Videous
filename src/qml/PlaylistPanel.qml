// SPDX-FileCopyrightText: 2023 George Florea Bănuș <georgefb899@gmail.com>
// SPDX-FileCopyrightText: 2025 Muhammet Sadık Uğursoy <sadikugursoy@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later
// The menus follow Haruna's (src/Playlist/Playlist.qml and PlaylistItemContextMenu.qml).

import QtQuick
import QtQuick.Controls.Basic
import videous

// The playlists: tabs at the top, the files of the chosen one below.
//
// While it has the keyboard, W/S or the up and down keys move between the
// files (with Shift they select a range), F or Enter plays, Q/E switch tabs,
// X or Delete removes files from the list, and Alt+Shift+W/S move them.
FocusScope {
    id: root

    required property Actions actions
    required property MpvVideo video
    required property bool fullscreen

    readonly property bool menuOpen: tabs.menuOpen || panelMenu.visible || rowMenu.visible
                                     || nameBox.visible || confirmBox.visible
    readonly property int rowHeight: 28

    // The keyboard goes back to the video.
    signal leaveRequested()

    function focusList() : void {
        list.forceActiveFocus()
    }

    function createTab() : void {
        nameBox.ask("New Playlist", Playlists.suggestName(), "", name => Playlists.createTab(name))
    }
    function renameTab(tab: int) : void {
        if (tab > 0) {
            const name = Playlists.names[tab]
            nameBox.ask("Rename Playlist", name, name, newName => Playlists.renameTab(tab, newName))
        }
    }
    function removeTab(tab: int) : void {
        if (tab > 0) {
            confirmBox.ask("Remove Playlist", "Remove the playlist “" + Playlists.names[tab]
                           + "”? The videos themselves stay on your disk.", "Remove", () => {
                if (Playlists.removeTab(tab)) {
                    root.video.stop()
                }
            })
        }
    }
    function changeTab(direction: int) : void {
        const count = Playlists.names.length
        Playlists.showTab((Playlists.visibleIndex + direction + count) % count)
    }
    function clearList() : void {
        confirmBox.ask("Clear Playlist", "Take all files off the playlist “" + Playlists.names[Playlists.visibleIndex]
                       + "”? The videos themselves stay on your disk.", "Clear", () => Playlists.clear())
    }
    function showPlaying() : void {
        Playlists.showTab(Playlists.activeIndex)
        list.positionViewAtIndex(Playlists.playingRow, ListView.Center)
    }

    // Keep the rows that the keyboard is on, or that starts playing, in view.
    readonly property int cursorRow: Playlists.cursorRow
    readonly property int playingRow: Playlists.playingRow
    onCursorRowChanged: list.positionViewAtIndex(cursorRow, ListView.Contain)
    onPlayingRowChanged: Qt.callLater(() => list.positionViewAtIndex(playingRow, ListView.Contain))

    // What a key does here, or null if it is not one of ours.
    function keyAction(event: var) : var {
        const modifiers = event.modifiers & ~Qt.KeypadModifier
        const page = Math.max(1, Math.floor(list.height / rowHeight) - 1)
        if (modifiers === Qt.NoModifier || modifiers === Qt.ShiftModifier) {
            const range = modifiers === Qt.ShiftModifier
            switch (event.key) {
            case Qt.Key_W:
            case Qt.Key_Up: return () => Playlists.moveCursor(-1, range)
            case Qt.Key_S:
            case Qt.Key_Down: return () => Playlists.moveCursor(1, range)
            case Qt.Key_PageUp: return () => Playlists.moveCursor(-page, range)
            case Qt.Key_PageDown: return () => Playlists.moveCursor(page, range)
            case Qt.Key_Home: return () => Playlists.moveCursor(-list.count, range)
            case Qt.Key_End: return () => Playlists.moveCursor(list.count, range)
            }
        }
        if (modifiers === Qt.NoModifier) {
            switch (event.key) {
            case Qt.Key_F:
            case Qt.Key_Return:
            case Qt.Key_Enter: return () => Playlists.play(Playlists.cursorRow)
            case Qt.Key_Q: return () => changeTab(-1)
            case Qt.Key_E: return () => changeTab(1)
            case Qt.Key_X:
            case Qt.Key_Delete: return () => Playlists.removeSelected()
            case Qt.Key_F2: return () => renameTab(Playlists.visibleIndex)
            case Qt.Key_Escape: return fullscreen ? null : () => leaveRequested()
            }
        }
        if (modifiers === Qt.ControlModifier) {
            switch (event.key) {
            case Qt.Key_A: return () => Playlists.selectAll(true)
            case Qt.Key_T: return () => createTab()
            case Qt.Key_W: return () => removeTab(Playlists.visibleIndex)
            }
        }
        if (modifiers === (Qt.AltModifier | Qt.ShiftModifier)) {
            switch (event.key) {
            case Qt.Key_W: return () => Playlists.moveSelected(false)
            case Qt.Key_S: return () => Playlists.moveSelected(true)
            }
        }
        return null
    }

    Rectangle {
        anchors.fill: parent
        color: Theme.background
    }

    PlaylistTabs {
        id: tabs

        anchors {
            left: parent.left
            right: buttons.left
        }
        video: root.video
        onCreateRequested: root.createTab()
        onRenameRequested: tab => root.renameTab(tab)
        onRemoveRequested: tab => root.removeTab(tab)
    }
    Row {
        id: buttons

        anchors.right: parent.right
        anchors.rightMargin: 4
        height: tabs.height

        IconButton {
            anchors.verticalCenter: parent.verticalCenter
            iconName: "plus"
            tooltip: "New Playlist"
            onClicked: root.createTab()
        }
        IconButton {
            id: menuButton

            anchors.verticalCenter: parent.verticalCenter
            iconName: "ellipsis"
            tooltip: "Playlist Menu"
            onClicked: panelMenu.popup(menuButton, 0, menuButton.height)
        }
    }
    Rectangle {
        y: tabs.height
        width: parent.width
        height: 1
        color: Theme.border
    }

    ListView {
        id: list

        anchors {
            fill: parent
            topMargin: tabs.height + 1
        }
        focus: true
        clip: true
        model: Playlists
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: AppScrollBar { id: scrollBar }

        // These keys mean something else in the rest of the window. Accepting
        // them here keeps the window from using them first.
        Keys.onShortcutOverride: event => event.accepted = root.keyAction(event) !== null
        Keys.onPressed: event => {
            const action = root.keyAction(event)
            if (action) {
                event.accepted = true
                action()
            }
        }

        // The row boundary closest to a height in the view, from 0 to `count`.
        function gapAt(y: real) : int {
            return Math.max(0, Math.min(count, Math.round((y + contentY - originY) / root.rowHeight)))
        }

        delegate: Rectangle {
            id: row

            required property int index
            required property string title
            required property string length
            required property bool selected

            readonly property bool current: index === Playlists.playingRow
            readonly property bool open: current && root.video.hasFile
                                         && Playlists.visibleIndex === Playlists.activeIndex

            width: ListView.view.width
            height: root.rowHeight
            color: selected ? Theme.track
                   : mouse.hoveredRow === index ? Theme.hover
                   : index % 2 === 1 ? Qt.alpha(Theme.text, 0.03) : "transparent"

            // How much of the file has played.
            Rectangle {
                visible: row.open && root.video.duration > 0
                width: parent.width * Math.min(1, root.video.position / Math.max(1, root.video.duration))
                height: parent.height
                color: Qt.alpha(Theme.accent, 0.18)
            }
            // The row that the keyboard is on.
            Rectangle {
                anchors.fill: parent
                visible: list.activeFocus && row.index === Playlists.cursorRow
                color: "transparent"
                border.color: Theme.mutedText
            }
            AppIcon {
                anchors.verticalCenter: parent.verticalCenter
                x: 10
                visible: row.open
                size: 12
                icon: root.video.playing ? "play" : "pause"
                color: Theme.accent
            }
            AppText {
                anchors {
                    left: parent.left
                    leftMargin: row.open ? 28 : 12
                    right: lengthLabel.left
                    rightMargin: 12
                    verticalCenter: parent.verticalCenter
                }
                elide: Text.ElideRight
                text: row.title
                color: row.current ? Theme.accent : Theme.text
                font.weight: row.open ? Font.Medium : Font.Normal
            }
            AppText {
                id: lengthLabel

                anchors {
                    right: parent.right
                    rightMargin: 14
                    verticalCenter: parent.verticalCenter
                }
                text: row.length
                color: row.current ? Theme.accent : Theme.mutedText
                font.family: Theme.monoFontFamily
                font.pixelSize: 12
            }
        }
    }

    AppText {
        anchors.centerIn: list
        width: list.width - 32
        visible: list.count === 0
        horizontalAlignment: Text.AlignHCenter
        wrapMode: Text.Wrap
        text: "Drop videos or folders here"
        color: Theme.mutedText
    }

    // One area for all rows, so that dragging can move from row to row.
    MouseArea {
        id: mouse

        property int hoveredRow: -1
        property int pressedRow: -1
        property real startY: 0
        property bool dragging: false
        // Pressing one of several selected files may start dragging them all,
        // so selecting only that one has to wait for the release.
        property bool selectLater: false

        function rowAt(y: real) : int {
            return list.indexAt(1, y + list.contentY)
        }

        anchors {
            fill: list
            rightMargin: scrollBar.visible ? scrollBar.width : 0
        }
        hoverEnabled: true
        preventStealing: true
        acceptedButtons: Qt.LeftButton | Qt.RightButton

        onExited: hoveredRow = -1
        onPressed: event => {
            root.focusList()
            pressedRow = rowAt(event.y)
            startY = event.y
            dragging = false
            selectLater = false
            const toggle = (event.modifiers & Qt.ControlModifier) !== 0
            const range = (event.modifiers & Qt.ShiftModifier) !== 0
            if (pressedRow < 0) {
                Playlists.selectAll(false)
            } else if (!toggle && !range && list.itemAtIndex(pressedRow).selected) {
                selectLater = event.button === Qt.LeftButton
            } else {
                Playlists.select(pressedRow, toggle, range)
            }
            if (event.button === Qt.RightButton) {
                rowMenu.popup()
            }
        }
        onPositionChanged: event => {
            hoveredRow = rowAt(event.y)
            if ((pressedButtons & Qt.LeftButton) && pressedRow >= 0 && Math.abs(event.y - startY) > 8) {
                dragging = true
            }
        }
        onReleased: event => {
            if (dragging) {
                Playlists.moveSelectedTo(list.gapAt(event.y))
            } else if (selectLater) {
                Playlists.select(pressedRow, false, false)
            }
            dragging = false
        }
        onCanceled: dragging = false
        onDoubleClicked: event => {
            if (event.button === Qt.LeftButton && pressedRow >= 0) {
                Playlists.play(pressedRow)
            }
        }
    }
    DropArea {
        id: drop

        anchors.fill: parent
        onEntered: drag => drag.accepted = drag.hasUrls
        onDropped: event => {
            const row = event.y < list.y ? list.count : list.gapAt(event.y - list.y)
            Playlists.add(event.urls.map(url => url.toString()), row)
        }
    }
    // Where dragged files will land.
    Rectangle {
        readonly property real pointer: mouse.dragging ? mouse.mouseY : drop.drag.y - list.y

        visible: (mouse.dragging || drop.containsDrag) && list.count > 0
        y: list.y + Math.max(0, Math.min(list.height - 2, list.gapAt(pointer) * root.rowHeight + list.originY - list.contentY - 1))
        width: parent.width
        height: 2
        color: Theme.accent
    }
    // Scroll when something is dragged to the upper or lower end.
    Timer {
        readonly property real pointer: mouse.dragging ? mouse.mouseY : drop.drag.y - list.y
        readonly property int direction: pointer < 20 ? -1 : pointer > list.height - 20 ? 1 : 0

        interval: 50
        repeat: true
        running: (mouse.dragging || drop.containsDrag) && direction !== 0 && list.contentHeight > list.height
        onTriggered: {
            const top = list.originY
            const bottom = top + list.contentHeight - list.height
            list.contentY = Math.max(top, Math.min(bottom, list.contentY + direction * 14))
        }
    }

    AppMenu {
        id: rowMenu

        AppMenuItem {
            text: "Play"
            keys: "F"
            enabled: Playlists.cursorRow >= 0
            onTriggered: Playlists.play(Playlists.cursorRow)
        }
        AppMenuSeparator {}
        AppMenuItem {
            text: "Select All"
            keys: "Ctrl+A"
            onTriggered: Playlists.selectAll(true)
        }
        AppMenuItem {
            text: "Invert Selection"
            onTriggered: Playlists.invertSelection()
        }
        AppMenuItem {
            text: "Scroll to Playing File"
            enabled: Playlists.playingTitle !== ""
            onTriggered: root.showPlaying()
        }
        AppMenuSeparator {}
        AppMenuItem {
            text: "Move Up"
            keys: "Alt+Shift+W"
            enabled: Playlists.selectedCount > 0
            onTriggered: Playlists.moveSelected(false)
        }
        AppMenuItem {
            text: "Move Down"
            keys: "Alt+Shift+S"
            enabled: Playlists.selectedCount > 0
            onTriggered: Playlists.moveSelected(true)
        }
        AppMenuSeparator {}
        AppMenuItem {
            text: "Remove from Playlist"
            keys: "X"
            enabled: Playlists.selectedCount > 0
            onTriggered: Playlists.removeSelected()
        }
    }
    AppMenu {
        id: panelMenu

        ActionItem { actions: root.actions; actionName: "addFiles" }
        ActionItem { actions: root.actions; actionName: "addFolder" }
        AppMenuSeparator {}
        AppMenuItem {
            text: "New Playlist…"
            keys: "Ctrl+T"
            onTriggered: root.createTab()
        }
        ActionItem { actions: root.actions; actionName: "savePlaylist" }
        AppMenuItem {
            text: "Scroll to Playing File"
            enabled: Playlists.playingTitle !== ""
            onTriggered: root.showPlaying()
        }
        AppMenuSeparator {}
        AppMenuItem {
            text: "Clear…"
            enabled: list.count > 0
            onTriggered: root.clearList()
        }
    }

    NamePopup {
        id: nameBox

        onClosed: root.focusList()
    }
    ConfirmPopup {
        id: confirmBox

        onClosed: root.focusList()
    }
}
