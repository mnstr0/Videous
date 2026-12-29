// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Window
import videous

// The window's own title bar: menus, the app's name and the window buttons.
Rectangle {
    id: root

    required property Actions actions
    required property MpvVideo video
    required property bool fullscreen

    readonly property bool menuOpen: fileMenu.visible || playbackMenu.visible || audioMenu.visible
                                     || subtitleMenu.visible || viewMenu.visible || aboutMenu.visible

    implicitHeight: 34
    color: Theme.background

    function toggleMaximized() : void {
        const window = Window.window
        if (window.visibility === Window.Maximized) {
            window.showNormal()
        } else {
            window.showMaximized()
        }
    }

    // Drag the bar to move the window, double-click it to maximize.
    DragHandler {
        target: null
        enabled: !root.fullscreen
        onActiveChanged: {
            if (active) {
                root.Window.window.startSystemMove()
            }
        }
    }
    TapHandler {
        enabled: !root.fullscreen
        onDoubleTapped: root.toggleMaximized()
    }

    Rectangle {
        anchors.bottom: parent.bottom
        width: parent.width
        height: 1
        color: Theme.border
    }

    MenuBar {
        id: menuBar

        anchors.verticalCenter: parent.verticalCenter
        x: 8
        padding: 0
        spacing: 2
        background: null

        delegate: MenuBarItem {
            id: title

            implicitHeight: 24
            leftPadding: 6
            rightPadding: 6
            topPadding: 0
            bottomPadding: 0
            contentItem: Text {
                text: title.text
                verticalAlignment: Text.AlignVCenter
                color: Theme.text
                font.family: Theme.fontFamily
                font.pixelSize: 12
            }
            background: Rectangle {
                radius: Theme.smallRadius
                color: title.highlighted ? Theme.pressed : title.hovered ? Theme.hover : "transparent"
            }
        }

        AppMenu {
            id: fileMenu

            title: "File"
            ActionItem { actions: root.actions; actionName: "openFile" }
            ActionItem { actions: root.actions; actionName: "openFolder" }
            RecentMenu {}
            AppMenuSeparator {}
            ActionItem { actions: root.actions; actionName: "settings" }
            AppMenuSeparator {}
            ActionItem { actions: root.actions; actionName: "quit" }
        }
        AppMenu {
            id: playbackMenu

            title: "Playback"
            ActionItem { actions: root.actions; actionName: "playPause" }
            ActionItem { actions: root.actions; actionName: "stop" }
            ActionItem { actions: root.actions; actionName: "next" }
            ActionItem { actions: root.actions; actionName: "previous" }
            AppMenuSeparator {}
            ActionItem { actions: root.actions; actionName: "repeat" }
            ActionItem { actions: root.actions; actionName: "shuffle" }
            AppMenuSeparator {}
            ActionItem { actions: root.actions; actionName: "seekForwardSmall" }
            ActionItem { actions: root.actions; actionName: "seekBackwardSmall" }
            ActionItem { actions: root.actions; actionName: "seekForwardMedium" }
            ActionItem { actions: root.actions; actionName: "seekBackwardMedium" }
            ActionItem { actions: root.actions; actionName: "seekForwardBig" }
            ActionItem { actions: root.actions; actionName: "seekBackwardBig" }
            ActionItem { actions: root.actions; actionName: "frameForward" }
            ActionItem { actions: root.actions; actionName: "frameBackward" }
            AppMenuSeparator {}
            ActionItem { actions: root.actions; actionName: "speedUp" }
            ActionItem { actions: root.actions; actionName: "speedDown" }
            ActionItem { actions: root.actions; actionName: "speedReset" }
            AppMenuSeparator {}
            ActionItem { actions: root.actions; actionName: "screenshot" }
        }
        TrackMenu {
            id: audioMenu

            title: "Audio"
            video: root.video
            tracks: root.video.audioTracks
            onPicked: id => root.video.setAudioTrack(id)

            AppMenuSeparator {}
            ActionItem { actions: root.actions; actionName: "audioNext" }
            ActionItem { actions: root.actions; actionName: "audioPrevious" }
            AppMenuSeparator {}
            ActionItem { actions: root.actions; actionName: "volumeUp" }
            ActionItem { actions: root.actions; actionName: "volumeDown" }
            ActionItem { actions: root.actions; actionName: "mute" }
            AppMenuSeparator {}
            ActionItem { actions: root.actions; actionName: "exclusive"; ticked: Settings.exclusive }
        }
        TrackMenu {
            id: subtitleMenu

            title: "Subtitles"
            video: root.video
            tracks: root.video.subtitleTracks
            onPicked: id => root.video.setSubtitleTrack(id)

            AppMenuSeparator {}
            ActionItem {
                actions: root.actions
                actionName: "addSubtitle"
                enabled: root.video.hasFile
            }
            AppMenuSeparator {}
            ActionItem {
                actions: root.actions
                actionName: "subtitleToggle"
                ticked: root.video.hasFile ? root.video.subtitleTrack > 0 : Settings.showSubtitles
            }
            ActionItem { actions: root.actions; actionName: "subtitleNext" }
            ActionItem { actions: root.actions; actionName: "subtitlePrevious" }
            ActionItem { actions: root.actions; actionName: "subtitleEarlier" }
            ActionItem { actions: root.actions; actionName: "subtitleLater" }
        }
        AppMenu {
            id: viewMenu

            title: "View"
            ActionItem { actions: root.actions; actionName: "playlist" }
            ActionItem { actions: root.actions; actionName: "nowPlaying" }
            AppMenuSeparator {}
            ActionItem { actions: root.actions; actionName: "toggleFullscreen" }
            ActionItem { actions: root.actions; actionName: "selectTheme" }
        }
        AppMenu {
            id: aboutMenu

            title: "About"
            ActionItem { actions: root.actions; actionName: "about" }
        }
    }

    // The app's name. As in Audious, clicking it opens the About window.
    Rectangle {
        id: appName

        anchors.centerIn: parent
        visible: x > menuBar.x + menuBar.width && x + width < windowButtons.x
        width: nameText.implicitWidth + 20
        height: nameText.implicitHeight + 4
        radius: Theme.retro ? 0 : height / 2
        color: nameArea.containsMouse ? Theme.hover : "transparent"

        AppText {
            id: nameText

            anchors.centerIn: parent
            text: "Videous"
            color: nameArea.containsMouse ? Theme.text : Theme.mutedText
        }
        MouseArea {
            id: nameArea

            anchors.fill: parent
            hoverEnabled: true
            // Dragging the name should not move the window.
            preventStealing: true
            cursorShape: Qt.PointingHandCursor
            onClicked: root.actions.trigger("about")
        }
    }

    Row {
        id: windowButtons

        anchors.right: parent.right

        component WindowButton: IconButton {
            width: 34
            height: 33
        }

        WindowButton {
            iconName: root.fullscreen ? "minimize-2" : "maximize-2"
            tooltip: root.actions.tooltip("toggleFullscreen")
            onClicked: root.actions.trigger("toggleFullscreen")
        }
        WindowButton {
            visible: !root.fullscreen
            iconName: "window-minimize"
            onClicked: root.Window.window.showMinimized()
        }
        WindowButton {
            visible: !root.fullscreen
            iconName: root.Window.visibility === Window.Maximized ? "window-restore" : "window-maximize"
            onClicked: root.toggleMaximized()
        }
        WindowButton {
            visible: !root.fullscreen
            iconName: "window-close"
            hoverColor: Theme.danger
            pressedColor: Theme.danger
            hoverIconColor: "white"
            onClicked: root.Window.window.close()
        }
    }
}
