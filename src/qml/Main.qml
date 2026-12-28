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
    visible: true
    color: Theme.background
    flags: Qt.Window | Qt.FramelessWindowHint

    onVisibilityChanged: visibility => {
        if (visibility === Window.Windowed || visibility === Window.Maximized) {
            previousVisibility = visibility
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

    Actions {
        id: appActions

        backend: root.backend
        video: player
        shortcutsEnabled: !titleBar.menuOpen && !fileDialog.open

        onOpenFileRequested: {
            root.message = ""
            fileDialog.show("Open File", "Videos", [
                "*.mkv", "*.mp4", "*.m4v", "*.webm", "*.avi", "*.mov", "*.wmv", "*.flv", "*.ts", "*.m2ts",
                "*.mpg", "*.mpeg", "*.ogv", "*.3gp", "*.vob"
            ])
        }
        onToggleFullscreenRequested: root.toggleFullscreen()
        onExitFullscreenRequested: root.exitFullscreen()
    }

    PortalFileDialog {
        id: fileDialog

        onAccepted: paths => player.openFile(paths[0])
        onFailed: message => root.message = "The file dialog could not open: " + message
    }

    // The window's thin outline, needed because the desktop draws no frame.
    Rectangle {
        id: frame

        readonly property int line: root.visibility === Window.Windowed ? 1 : 0

        anchors.fill: parent
        color: Theme.background
        border.width: line
        border.color: Theme.border

        Item {
            id: content

            anchors.fill: parent
            anchors.margins: frame.line
            clip: true

            // Full screen gives the video everything; the bars slide over it.
            Rectangle {
                anchors {
                    fill: parent
                    topMargin: root.fullscreen ? 0 : topBars.height
                    bottomMargin: root.fullscreen ? 0 : bottomBars.height
                }
                color: "black"

                MpvVideo {
                    id: player

                    anchors.fill: parent
                    // mpv can only show video once its drawing area exists.
                    onReady: {
                        if (root.backend.initialFile !== "") {
                            openFile(root.backend.initialFile)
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
                          : "Press " + appActions.shortcutText("openFile") + " to open a video"
                    color: player.failed || root.message !== "" ? Theme.danger : Theme.mutedText
                    font.family: Theme.fontFamily
                    font.pixelSize: 14
                }

                MouseArea {
                    id: mouse

                    property bool resting: false

                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: root.fullscreen && resting ? Qt.BlankCursor : Qt.ArrowCursor
                    onPositionChanged: {
                        resting = false
                        restTimer.restart()
                    }
                    onDoubleClicked: appActions.trigger("toggleFullscreen")

                    Timer {
                        id: restTimer

                        interval: 2000
                        onTriggered: mouse.resting = true
                    }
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
                    fullscreen: root.fullscreen
                }
                ControlBar {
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
                }
            }
        }
    }

    ResizeEdges {
        anchors.fill: parent
        visible: root.visibility === Window.Windowed
    }
}
