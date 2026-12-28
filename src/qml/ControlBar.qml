// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import QtQuick.Layouts
import videous

// The playback buttons, the title and time, and the volume.
Rectangle {
    id: root

    required property var backend
    required property MpvVideo video
    required property Actions actions

    // Whether there is something to play.
    readonly property bool hasFiles: Playlists.summary !== "" || Playlists.playingTitle !== ""

    implicitHeight: 36
    color: Theme.background

    Rectangle {
        anchors.bottom: parent.bottom
        width: parent.width
        height: 1
        color: Theme.border
    }

    RowLayout {
        anchors {
            fill: parent
            leftMargin: 8
            rightMargin: 16
        }
        spacing: 4

        IconButton {
            iconName: "skip-back"
            tooltip: root.actions.tooltip("previous")
            enabled: root.hasFiles
            onClicked: root.actions.trigger("previous")
        }
        IconButton {
            iconName: root.video.playing ? "pause" : "play"
            tooltip: root.actions.tooltip("playPause")
            enabled: root.video.hasFile || root.hasFiles
            onClicked: root.actions.trigger("playPause")
        }
        IconButton {
            iconName: "square"
            tooltip: root.actions.tooltip("stop")
            enabled: root.video.hasFile
            onClicked: root.actions.trigger("stop")
        }
        IconButton {
            iconName: "skip-forward"
            tooltip: root.actions.tooltip("next")
            enabled: root.hasFiles
            onClicked: root.actions.trigger("next")
        }
        IconButton {
            iconName: "shuffle"
            tooltip: root.actions.tooltip("shuffle")
            lit: Settings.shuffle
            onClicked: root.actions.trigger("shuffle")
        }
        IconButton {
            iconName: Settings.repeat === "one" || Settings.repeat === "stop" ? "repeat-1" : "repeat"
            tooltip: root.actions.repeatText() + " (" + root.actions.shortcutText("repeat") + ")"
            lit: Settings.repeat !== "off"
            onClicked: root.actions.trigger("repeat")
        }

        Text {
            Layout.leftMargin: 8
            Layout.fillWidth: true
            Layout.maximumWidth: Math.ceil(implicitWidth) + 1
            text: root.video.hasFile ? root.video.mediaTitle : "videous"
            textFormat: Text.PlainText
            elide: Text.ElideRight
            color: root.video.playing ? Theme.accent : root.video.hasFile ? Theme.text : Theme.mutedText
            font.family: Theme.fontFamily
            font.pixelSize: 14
            font.weight: root.video.hasFile ? Font.Medium : Font.Normal
        }
        Text {
            Layout.leftMargin: 8
            visible: root.video.hasFile
            text: root.backend.formatTime(root.video.position)
            color: root.video.playing ? Theme.accent : Theme.mutedText
            font.family: Theme.monoFontFamily
            font.pixelSize: 14
        }
        Text {
            visible: root.video.hasFile
            text: "/ " + root.backend.formatTime(root.video.duration)
            color: Theme.mutedText
            font.family: Theme.monoFontFamily
            font.pixelSize: 14
        }

        Item {
            Layout.fillWidth: true
        }

        IconButton {
            iconName: root.video.muted || root.video.volume === 0 ? "volume-x"
                      : root.video.volume < 50 ? "volume-1" : "volume-2"
            tooltip: root.actions.tooltip("mute")
            onClicked: root.actions.trigger("mute")
        }
        AppSlider {
            id: volume

            Layout.preferredWidth: 110
            Layout.leftMargin: 4
            to: 100
            lit: !root.video.muted

            Binding on value {
                value: root.video.volume
                when: !volume.pressed
                restoreMode: Binding.RestoreNone
            }

            onMoved: root.video.changeVolume(value)
            onWheelStep: direction => root.actions.trigger(direction > 0 ? "volumeUp" : "volumeDown")

            AppToolTip {
                delay: 0
                text: Math.round(volume.value) + "%"
                visible: volume.hovered || volume.pressed
            }
        }
    }
}
