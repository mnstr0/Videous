// SPDX-FileCopyrightText: 2023 George Florea Bănuș <georgefb899@gmail.com>
// SPDX-FileCopyrightText: 2025 Muhammet Sadık Uğursoy <sadikugursoy@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later
// The menus follow Haruna's (src/Playlist/Playlist.qml and PlaylistItemContextMenu.qml).

import QtQuick
import QtQuick.Controls.Basic
import videous
import videous.native

// The playlists: tabs at the top, the files of the chosen one below.
//
// While it has the keyboard, W/S or the up and down keys move between the
// files (with Shift they select a range), F or Enter plays, Q/E switch tabs,
// X or Delete removes files from the list, Alt+Shift+W/S move them, and Ctrl+F
// searches.
FocusScope {
    id: root

    required property Actions actions
    required property MpvVideo video
    required property bool fullscreen

    readonly property bool menuOpen: tabs.menuOpen || panelMenu.visible || rowMenu.visible
                                     || nameBox.visible || confirmBox.visible || sortBox.visible
                                     || sortMenu.visible || searchField.activeFocus
    readonly property int rowHeight: 28

    // The keyboard goes back to the video.
    signal leaveRequested()

    function focusList() : void {
        list.forceActiveFocus()
    }

    function createTab() : void {
        nameBox.selectEnding = true
        nameBox.ask("New Playlist", Playlists.suggestName(), "", name => Playlists.isFreeName(name), name => Playlists.createTab(name))
    }
    function renameTab(tab: int) : void {
        if (tab > 0) {
            const name = Playlists.names[tab]
            nameBox.selectEnding = true
            nameBox.ask("Rename Playlist", name, name, newName => Playlists.isFreeName(newName), newName => Playlists.renameTab(tab, newName))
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

    // Files on disk

    function fileName(path: string) : string {
        return path.substring(path.lastIndexOf("/") + 1)
    }
    function renameFile() : void {
        const path = Playlists.selectedPaths()[0]
        const folder = path.substring(0, path.lastIndexOf("/") + 1)
        const name = fileName(path)
        nameBox.selectEnding = false
        nameBox.ask("Rename File", name, name, newName => !newName.includes("/"), newName => {
            const problem = desktop.renameFile(path, folder + newName)
            if (problem !== "") {
                video.message("The file could not be renamed: " + problem)
                return
            }
            video.fileRenamed(path, folder + newName)
            History.fileRenamed(path, folder + newName)
            Playlists.fileRenamed(path, folder + newName)
        })
    }
    function trashFiles() : void {
        // The same file can be in the list twice.
        const paths = Array.from(new Set(Playlists.selectedPaths()))
        const what = paths.length === 1 ? "“" + fileName(paths[0]) + "”" : paths.length + " files"
        confirmBox.ask("Move to Trash", "Move " + what + " from your disk to the trash?", "Move to Trash", () => {
            if (video.hasFile && paths.includes(video.path)) {
                video.stop()
            }
            const moved = desktop.moveToTrash(paths)
            Playlists.forgetFiles(moved)
            if (moved.length < paths.length) {
                video.message(paths.length - moved.length + " of " + paths.length + " could not be moved to the trash")
            }
        })
    }

    // Searching

    property bool searching: false

    function openSearch() : void {
        searching = true
        searchField.forceActiveFocus()
        searchField.selectAll()
    }
    function closeSearch() : void {
        searching = false
        Playlists.setSearch("")
        focusList()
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
            case Qt.Key_Escape: return searching ? () => closeSearch() : fullscreen ? null : () => leaveRequested()
            }
        }
        if (modifiers === Qt.ControlModifier) {
            switch (event.key) {
            case Qt.Key_A: return () => Playlists.selectAll(true)
            case Qt.Key_F: return () => openSearch()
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

    Desktop {
        id: desktop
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
            id: sortButton

            anchors.verticalCenter: parent.verticalCenter
            iconName: Playlists.sortRules[0]?.startsWith("-") ? "sort-descending" : "sort-ascending"
            tooltip: "Sort and Group"
            lit: Playlists.sortRules.length > 0 || Playlists.groupRules.length > 0
            onClicked: sortMenu.popup(sortButton, 0, sortButton.height)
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

    Item {
        id: searchBar

        y: tabs.height + 1
        width: parent.width
        height: root.searching ? 38 : 0
        visible: root.searching

        AppTextField {
            id: searchField

            anchors {
                left: parent.left
                right: closeButton.left
                margins: 6
                verticalCenter: parent.verticalCenter
            }
            placeholderText: "Search this playlist"
            value: Playlists.search
            onTextEdited: Playlists.setSearch(text)
            Keys.onShortcutOverride: event => event.accepted = event.key === Qt.Key_Escape
            Keys.onEscapePressed: root.closeSearch()
            Keys.onDownPressed: root.focusList()
            onAccepted: {
                root.focusList()
                if (Playlists.cursorRow < 0) {
                    Playlists.moveCursor(-list.count, false)
                }
            }
        }
        IconButton {
            id: closeButton

            anchors {
                right: parent.right
                rightMargin: 4
                verticalCenter: parent.verticalCenter
            }
            iconName: "close"
            tooltip: "Close Search (Esc)"
            onClicked: root.closeSearch()
        }
    }
    // Other playlists have searches of their own.
    Connections {
        target: Playlists

        function onChanged() : void {
            if (Playlists.search !== "") {
                root.searching = true
            } else if (!searchField.activeFocus) {
                root.searching = false
            }
        }
    }

    ListView {
        id: list

        anchors {
            fill: parent
            topMargin: tabs.height + 1 + searchBar.height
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

        section.property: "heading"
        section.delegate: Rectangle {
            required property string section

            width: ListView.view.width
            height: section !== "" ? 26 : 0
            visible: section !== ""
            color: Qt.alpha(Theme.text, 0.06)

            AppText {
                anchors {
                    fill: parent
                    leftMargin: 12
                    rightMargin: 12
                }
                verticalAlignment: Text.AlignVCenter
                // The end of a folder's path says the most.
                elide: Text.ElideLeft
                text: parent.section
                color: Theme.mutedText
                font.pixelSize: 12
                font.weight: Font.DemiBold
            }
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
        text: Playlists.search !== "" ? "Nothing found" : "Drop videos or folders here"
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
            if ((pressedButtons & Qt.LeftButton) && pressedRow >= 0 && Playlists.canMove
                    && Math.abs(event.y - startY) > 8) {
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
            const row = event.y < list.y || !Playlists.canMove ? list.count : list.gapAt(event.y - list.y)
            Playlists.add(event.urls.map(url => url.toString()), row)
        }
    }
    // Where dragged files will land.
    Rectangle {
        readonly property real pointer: mouse.dragging ? mouse.mouseY : drop.drag.y - list.y

        visible: (mouse.dragging || drop.containsDrag) && list.count > 0 && Playlists.canMove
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
            enabled: Playlists.selectedCount > 0 && Playlists.canMove
            onTriggered: Playlists.moveSelected(false)
        }
        AppMenuItem {
            text: "Move Down"
            keys: "Alt+Shift+S"
            enabled: Playlists.selectedCount > 0 && Playlists.canMove
            onTriggered: Playlists.moveSelected(true)
        }
        AppMenuSeparator {}
        AppMenuItem {
            text: "Remove from Playlist"
            keys: "X"
            enabled: Playlists.selectedCount > 0
            onTriggered: Playlists.removeSelected()
        }
        AppMenuSeparator {}
        AppMenu {
            title: "File"

            AppMenuItem {
                text: "Show in File Manager"
                enabled: Playlists.selectedCount > 0
                onTriggered: desktop.showInFolder(Playlists.selectedPaths())
            }
            AppMenuItem {
                text: "Copy Name"
                enabled: Playlists.selectedCount > 0
                onTriggered: desktop.copyText(Playlists.selectedPaths().map(root.fileName).join("\n"))
            }
            AppMenuItem {
                text: "Copy Path"
                enabled: Playlists.selectedCount > 0
                onTriggered: desktop.copyText(Playlists.selectedPaths().join("\n"))
            }
            AppMenuItem {
                text: "Read Details Again"
                enabled: Playlists.selectedCount > 0
                onTriggered: Playlists.refreshSelected()
            }
            AppMenuSeparator {}
            AppMenuItem {
                text: "Rename…"
                enabled: Playlists.selectedCount === 1
                onTriggered: root.renameFile()
            }
            AppMenuItem {
                text: "Move to Trash…"
                enabled: Playlists.selectedCount > 0
                onTriggered: root.trashFiles()
            }
        }
    }
    AppMenu {
        id: sortMenu

        // The one rule in use, if it is a simple one.
        readonly property string rule: Playlists.sortRules.length === 1 ? Playlists.sortRules[0] : ""
        readonly property bool descending: rule.startsWith("-")

        // Sorts by one field, in the present direction.
        component SortItem: AppMenuItem {
            required property string field

            text: Playlists.fieldLabel(field)
            ticked: sortMenu.rule.replace("-", "") === field
            onTriggered: Playlists.setOrder([(sortMenu.descending ? "-" : "") + field], Playlists.groupRules)
        }

        AppMenuItem {
            text: "Your Own Order"
            ticked: Playlists.sortRules.length === 0
            onTriggered: Playlists.setOrder([], Playlists.groupRules)
        }
        SortItem { field: "name" }
        SortItem { field: "title" }
        SortItem { field: "duration" }
        SortItem { field: "date" }
        SortItem { field: "size" }
        SortItem { field: "track" }
        SortItem { field: "sampleRate" }
        SortItem { field: "bitrate" }
        AppMenuSeparator {}
        AppMenuItem {
            text: "Descending"
            ticked: sortMenu.descending
            enabled: sortMenu.rule !== ""
            onTriggered: {
                const rule = sortMenu.rule
                Playlists.setOrder([sortMenu.descending ? rule.substring(1) : "-" + rule], Playlists.groupRules)
            }
        }
        AppMenuItem {
            readonly property bool byFolder: Playlists.groupRules.length === 1 && Playlists.groupRules[0] === "folder"

            text: "Group by Folder"
            ticked: byFolder
            onTriggered: Playlists.setOrder(Playlists.sortRules, byFolder ? [] : ["folder"])
        }
        AppMenuItem {
            text: "More Sorting and Groups…"
            onTriggered: sortBox.open()
        }
        AppMenuSeparator {}
        // Afterwards the files can be moved by hand.
        AppMenuItem {
            text: "Make This Your Own Order"
            enabled: Playlists.sortRules.length > 0 || Playlists.groupRules.length > 0
            onTriggered: Playlists.keepOrder()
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
        AppMenuItem {
            text: "Search…"
            keys: "Ctrl+F"
            onTriggered: root.openSearch()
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
    SortPopup {
        id: sortBox

        onClosed: root.focusList()
    }
    ConfirmPopup {
        id: confirmBox

        onClosed: root.focusList()
    }
}
