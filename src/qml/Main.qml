// SPDX-FileCopyrightText: 2020 George Florea Bănuș <georgefb899@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later
// Adapted from Haruna (src/qml/Main.qml, src/qml/MpvVideo.qml and src/qml/Footer.qml).

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Window
import videous
import videous.native

ApplicationWindow {
    id: root

    // The Rust Backend object, handed over by main.rs.
    required property var backend

    readonly property bool fullscreen: visibility === Window.FullScreen
    // What to go back to when leaving full screen.
    property int previousVisibility: Window.Windowed
    property string message: ""

    title: player.hasFile && player.mediaTitle !== "" ? player.mediaTitle + " - Videous" : "Videous"
    width: 1280
    height: 800
    minimumWidth: 480
    minimumHeight: 270
    // Shown at the end of start(), once it has its size and colors.
    visible: false
    // HDR video is drawn below the window, so nothing may cover it there.
    color: player.hdrActive ? "transparent" : Theme.background
    flags: Qt.Window | Qt.FramelessWindowHint

    onVisibilityChanged: visibility => {
        if (visibility === Window.Windowed || visibility === Window.Maximized) {
            previousVisibility = visibility
        }
    }

    // The colors in use. A change of any part applies the whole look.
    readonly property string previewedTheme: settingsPopup.previewedTheme
    readonly property string look: [Settings.retro, Settings.ink, Settings.theme, previewedTheme].join("|")

    onLookChanged: applyLook()
    onWidthChanged: sizeTimer.restart()
    onHeightChanged: sizeTimer.restart()
    Component.onCompleted: start()

    function applyLook() : void {
        if (previewedTheme !== "") {
            Theme.apply(Settings.retro, "", previewedTheme)
        } else {
            Theme.apply(Settings.retro, Settings.ink, Settings.theme)
        }
    }

    function start() : void {
        applyLook()
        Playlists.load()
        if (Settings.rememberWindow) {
            width = Settings.windowWidth
            height = Settings.windowHeight
            if (Settings.windowMaximized) {
                previousVisibility = Window.Maximized
            }
        }
        if (Settings.startFullscreen && backend.initialFiles.length > 0) {
            showFullScreen()
        } else if (previousVisibility === Window.Maximized) {
            showMaximized()
        } else {
            showNormal()
        }
    }

    function saveSettings() : void {
        saveTimer.stop()
        const problem = Settings.save()
        if (problem !== "") {
            messageText.show("The settings could not be saved: " + problem)
        }
    }

    function savePlaylists() : void {
        playlistTimer.stop()
        const problem = Playlists.save()
        if (problem !== "") {
            messageText.show("The playlists could not be saved: " + problem)
        }
    }

    // Files dropped on the video. Subtitles are added to the open file.
    function dropFiles(paths: list<string>) : void {
        const subtitles = player.hasFile ? backend.subtitlePaths(paths) : []
        subtitles.forEach(path => player.addSubtitle(path))
        if (paths.length > subtitles.length) {
            openPaths(paths)
        }
    }

    function openPaths(paths: list<string>) : void {
        message = ""
        Playlists.open(paths, Settings.loadSiblings)
    }

    // Changes often come in bursts, such as dragging the volume, so wait a moment.
    Timer {
        id: saveTimer

        interval: 500
        onTriggered: root.saveSettings()
    }
    Timer {
        id: sizeTimer

        interval: 300
        onTriggered: {
            if (root.visibility === Window.Windowed) {
                Settings.windowWidth = root.width
                Settings.windowHeight = root.height
            }
            if (root.visibility === Window.Windowed || root.visibility === Window.Maximized) {
                Settings.windowMaximized = root.visibility === Window.Maximized
            }
        }
    }
    Connections {
        target: Settings

        function onChanged() : void {
            saveTimer.restart()
        }
    }
    Timer {
        id: playlistTimer

        interval: 1000
        onTriggered: root.savePlaylists()
    }
    Connections {
        target: Playlists

        function onEdited() : void {
            // Not restarted, so that a long row of changes is saved in between.
            playlistTimer.start()
        }
        function onPlayRequested(path: string) : void {
            root.message = ""
            player.openFile(path)
        }
        function onProblem(text: string) : void {
            messageText.show(text)
        }
    }
    Connections {
        target: player

        function onAtEndChanged() : void {
            if (player.atEnd) {
                appActions.finish()
            }
        }
    }
    Connections {
        target: Qt.application

        function onAboutToQuit() : void {
            player.rememberPosition()
            player.exclusive.close()
            root.saveSettings()
            root.savePlaylists()
        }
    }

    function exitFullscreen() : void {
        if (!fullscreen) {
            return
        }
        const wasMaximized = previousVisibility === Window.Maximized
        // The desktop ignores "maximize" while the window is still full screen,
        // so full screen has to end first.
        showNormal()
        if (wasMaximized) {
            showMaximized()
        }
    }

    function toggleFullscreen() : void {
        if (fullscreen) {
            exitFullscreen()
        } else {
            showFullScreen()
        }
    }

    // Whether Ctrl+P has opened the playlist over the full screen video.
    property bool playlistOverVideo: false

    onFullscreenChanged: playlistOverVideo = false

    // Shows the playlist and gives it the keyboard, or hides it.
    function togglePlaylist() : void {
        if (fullscreen) {
            playlistOverVideo = !playlistPanel.shown
        } else {
            Settings.showPlaylist = !Settings.showPlaylist
        }
        if (fullscreen ? playlistOverVideo : Settings.showPlaylist) {
            playlistPanel.focusList()
        } else {
            player.forceActiveFocus()
        }
    }

    Actions {
        id: appActions

        backend: root.backend
        video: player
        shortcutsEnabled: !titleBar.menuOpen && !fileDialog.open && !settingsPopup.visible && !playlistPanel.menuOpen
                          && !videoMenu.visible && !aboutPopup.visible

        onOpenFileRequested: {
            root.message = ""
            fileDialog.whenDone = paths => root.openPaths(paths)
            fileDialog.show("Open File", "Videos, music and playlists", root.backend.mediaPatterns())
        }
        onOpenFolderRequested: {
            root.message = ""
            fileDialog.whenDone = paths => root.openPaths(paths)
            fileDialog.showFolders("Open Folder")
        }
        onAddFilesRequested: {
            fileDialog.whenDone = paths => Playlists.add(paths, -1)
            fileDialog.show("Add Files", "Videos, music and playlists", root.backend.mediaPatterns())
        }
        onAddFolderRequested: {
            fileDialog.whenDone = paths => Playlists.add(paths, -1)
            fileDialog.showFolders("Add Folder")
        }
        onSavePlaylistRequested: {
            fileDialog.whenDone = paths => {
                const problem = Playlists.saveCopy(paths[0])
                messageText.show(problem === "" ? "Saved " + paths[0] : "The playlist could not be saved: " + problem)
            }
            fileDialog.showSave("Save a Copy", Playlists.names[Playlists.visibleIndex] + ".m3u8")
        }
        onAddSubtitleRequested: {
            fileDialog.whenDone = paths => paths.forEach(path => player.addSubtitle(path))
            fileDialog.show("Add Subtitle File", "Subtitles", root.backend.subtitlePatterns())
        }
        onPlaylistRequested: root.togglePlaylist()
        onContextMenuRequested: videoMenu.popup()
        onSettingsRequested: settingsPopup.open()
        onSelectThemeRequested: settingsPopup.selectTheme()
        onAboutRequested: aboutPopup.open()
        onToggleFullscreenRequested: root.toggleFullscreen()
        onExitFullscreenRequested: root.exitFullscreen()
    }

    PortalFileDialog {
        id: fileDialog

        // What to do with the chosen files.
        property var whenDone: null

        onAccepted: paths => whenDone(paths)
        onFailed: message => root.message = "The file dialog could not open: " + message
    }

    SettingsPopup {
        id: settingsPopup

        backend: root.backend
        actions: appActions
        video: player
    }
    AboutPopup {
        id: aboutPopup

        backend: root.backend
    }

    // The window's thin outline, needed because the desktop draws no frame.
    Rectangle {
        id: frame

        readonly property int line: root.visibility === Window.Windowed ? 1 : 0

        anchors.fill: parent
        color: root.color
        border.width: line
        border.color: Theme.border

        Item {
            id: content

            anchors.fill: parent
            anchors.margins: frame.line
            clip: true

            readonly property bool playlistOnLeft: Settings.playlistSide === "left"
            readonly property real playlistSpace: Settings.showPlaylist ? playlistPanel.width : 0
            readonly property real nowPlayingSpace: Settings.showNowPlaying ? nowPlaying.width : 0

            // Full screen gives the video everything; the rest slides over it.
            Rectangle {
                anchors {
                    fill: parent
                    leftMargin: root.fullscreen ? 0 : content.playlistOnLeft ? content.playlistSpace : content.nowPlayingSpace
                    rightMargin: root.fullscreen ? 0 : content.playlistOnLeft ? content.nowPlayingSpace : content.playlistSpace
                    topMargin: root.fullscreen ? 0 : topBars.height
                    bottomMargin: root.fullscreen ? 0 : bottomBars.height
                }
                color: player.hdrActive ? "transparent" : "black"

                MpvVideo {
                    id: player

                    anchors.fill: parent
                    onMessage: text => messageText.show(text)
                    // mpv can only show video once its drawing area exists.
                    onReady: {
                        if (root.backend.initialFiles.length > 0) {
                            root.openPaths(root.backend.initialFiles)
                        }
                    }
                }

                Text {
                    anchors.centerIn: parent
                    width: parent.width - 48
                    horizontalAlignment: Text.AlignHCenter
                    wrapMode: Text.Wrap
                    textFormat: Text.PlainText
                    visible: !player.hasFile || root.message !== ""
                    text: root.message !== "" ? root.message
                          : player.failed ? "This file could not be played"
                          : Playlists.playingTitle !== "" ? appActions.withShortcut("Play " + Playlists.playingTitle, "playPause")
                          : appActions.withShortcut("Open a video", "openFile")
                    color: player.failed || root.message !== "" ? Theme.danger : Theme.mutedText
                    font.family: Theme.fontFamily
                    font.pixelSize: 14
                }

                MessageText {
                    id: messageText

                    x: 20
                    // Below the bars that slide over the video in full screen.
                    y: 20 + (root.fullscreen ? topBars.y + topBars.height : 0)
                }

                DropArea {
                    anchors.fill: parent
                    onEntered: drag => drag.accepted = drag.hasUrls
                    onDropped: drop => root.dropFiles(drop.urls.map(url => url.toString()))
                }

                MouseArea {
                    id: mouse

                    property bool resting: false
                    // What a double-click has to undo, because its first half
                    // already ran as a single click.
                    property string undo: ""

                    // A click outside an open menu closes it, and then arrives
                    // here too. It should do nothing else.
                    readonly property bool menuOpen: titleBar.menuOpen || playlistPanel.menuOpen
                    property bool menuJustClosed: false
                    property bool closesMenu: false

                    onMenuOpenChanged: {
                        menuJustClosed = !menuOpen
                        Qt.callLater(() => menuJustClosed = false)
                    }

                    function nameOf(button: int) : string {
                        switch (button) {
                        case Qt.LeftButton: return "Left"
                        case Qt.MiddleButton: return "Middle"
                        case Qt.RightButton: return "Right"
                        case Qt.BackButton: return "Back"
                        case Qt.ForwardButton: return "Forward"
                        }
                        return ""
                    }
                    function click(button: int) : void {
                        const action = appActions.mouse[nameOf(button)]
                        // With no file open, Play starts one, which Pause doesn't undo.
                        const canUndo = appActions.switches.includes(action) && (action !== "playPause" || player.hasFile)
                        undo = canUndo ? action : ""
                        appActions.trigger(action)
                    }
                    function doubleClick(button: int) : void {
                        const action = appActions.mouse["Double" + nameOf(button)] ?? ""
                        if (action === "") {
                            click(button)
                            return
                        }
                        appActions.trigger(undo)
                        appActions.trigger(action)
                    }
                    function turnWheel(direction: int, modifiers: int) : void {
                        const held = modifiers & Qt.AltModifier ? "Alt" : modifiers & Qt.ShiftModifier ? "Shift"
                                     : modifiers & Qt.ControlModifier ? "Ctrl" : ""
                        appActions.trigger(appActions.mouse[held + (direction > 0 ? "WheelUp" : "WheelDown")])
                    }

                    anchors.fill: parent
                    hoverEnabled: true
                    acceptedButtons: Qt.LeftButton | Qt.MiddleButton | Qt.RightButton | Qt.BackButton | Qt.ForwardButton
                    cursorShape: root.fullscreen && resting ? Qt.BlankCursor : Qt.ArrowCursor
                    onPositionChanged: {
                        resting = false
                        restTimer.restart()
                    }
                    onPressed: {
                        player.forceActiveFocus()
                        closesMenu = menuJustClosed
                    }
                    onClicked: event => {
                        if (!closesMenu) {
                            click(event.button)
                        }
                    }
                    onDoubleClicked: event => doubleClick(event.button)

                    WheelSteps {
                        onStepped: (direction, modifiers) => mouse.turnWheel(direction, modifiers)
                    }
                    // With Alt held, Qt reports the wheel as turning sideways.
                    WheelSteps {
                        orientation: Qt.Horizontal
                        acceptedModifiers: Qt.AltModifier
                        onStepped: (direction, modifiers) => mouse.turnWheel(direction, modifiers)
                    }
                    VideoMenu {
                        id: videoMenu

                        actions: appActions
                        video: player
                    }

                    Timer {
                        id: restTimer

                        interval: 2000
                        onTriggered: mouse.resting = true
                    }
                }
            }

            PlaylistPanel {
                id: playlistPanel

                readonly property bool atEdge: mouse.containsMouse
                                               && (content.playlistOnLeft ? mouse.mouseX < 10 : mouse.mouseX > mouse.width - 10)
                readonly property bool shown: root.fullscreen
                                              ? root.playlistOverVideo || menuOpen
                                                || (Settings.playlistOnHover && (atEdge || playlistHover.hovered))
                                              : Settings.showPlaylist

                actions: appActions
                video: player
                fullscreen: root.fullscreen
                x: content.playlistOnLeft ? (shown ? 0 : -width) : (shown ? content.width - width : content.width)
                y: topBars.y + topBars.height
                width: Math.min(Settings.playlistWidth, content.width * 0.45)
                height: bottomBars.y - y
                // Out of the window, so nothing in it should be reached with Tab.
                visible: root.fullscreen || shown
                onLeaveRequested: player.forceActiveFocus()

                Behavior on x {
                    enabled: root.fullscreen
                    NumberAnimation { duration: 120 }
                }

                HoverHandler {
                    id: playlistHover
                }
                Rectangle {
                    x: content.playlistOnLeft ? parent.width - 1 : 0
                    width: 1
                    height: parent.height
                    color: Theme.border
                }
                PanelEdge {
                    atLeft: content.playlistOnLeft
                    onResized: width => Settings.playlistWidth = width
                }
            }

            NowPlaying {
                id: nowPlaying

                visible: Settings.showNowPlaying && !root.fullscreen
                backend: root.backend
                video: player
                x: content.playlistOnLeft ? content.width - width : 0
                y: topBars.y + topBars.height
                width: Math.min(260, content.width * 0.45)
                height: bottomBars.y - y

                Rectangle {
                    x: content.playlistOnLeft ? 0 : parent.width - 1
                    width: 1
                    height: parent.height
                    color: Theme.border
                }
            }

            Column {
                id: topBars

                readonly property bool shown: !root.fullscreen || topHover.hovered || titleBar.menuOpen
                                              || (mouse.containsMouse && mouse.mouseY < height)

                width: parent.width
                y: shown ? 0 : -height
                Behavior on y {
                    enabled: root.fullscreen
                    NumberAnimation { duration: 120 }
                }

                HoverHandler {
                    id: topHover
                }
                TitleBar {
                    id: titleBar

                    width: parent.width
                    actions: appActions
                    video: player
                    fullscreen: root.fullscreen
                }
                ControlBar {
                    visible: Settings.showToolbar
                    width: parent.width
                    backend: root.backend
                    video: player
                    actions: appActions
                }
            }

            Column {
                id: bottomBars

                readonly property bool shown: !root.fullscreen || bottomHover.hovered || seekBar.pressed
                                              || (mouse.containsMouse && mouse.mouseY > mouse.height - height * 2)

                width: parent.width
                y: shown ? parent.height - height : parent.height
                Behavior on y {
                    enabled: root.fullscreen
                    NumberAnimation { duration: 120 }
                }

                HoverHandler {
                    id: bottomHover
                }
                SeekBar {
                    id: seekBar

                    width: parent.width
                    backend: root.backend
                    video: player
                }
                StatusBar {
                    width: parent.width
                    backend: root.backend
                    video: player
                    actions: appActions
                }
            }
        }
    }

    ResizeEdges {
        anchors.fill: parent
        visible: root.visibility === Window.Windowed
    }
}
