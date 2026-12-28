// SPDX-FileCopyrightText: 2020 George Florea Bănuș <georgefb899@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later
// Adapted from Haruna (src/qml/HProgressBar.qml).

import QtQuick
import QtQuick.Layouts
import videous

// Elapsed time, seek bar and total time.
Rectangle {
    id: root

    required property var backend
    required property MpvVideo video

    readonly property alias pressed: slider.pressed

    implicitHeight: 34
    color: Theme.background

    Rectangle {
        width: parent.width
        height: 1
        color: Theme.border
    }

    RowLayout {
        anchors {
            fill: parent
            leftMargin: 12
            rightMargin: 12
        }
        spacing: 16

        Text {
            Layout.preferredWidth: 56
            horizontalAlignment: Text.AlignRight
            text: root.backend.formatTime(slider.value)
            color: root.video.playing ? Theme.accent : Theme.mutedText
            font.family: Theme.monoFontFamily
            font.pixelSize: 12
        }

        AppSlider {
            id: slider

            property bool pausedBefore: false

            Layout.fillWidth: true
            enabled: root.video.hasFile && root.video.duration > 0
            lit: root.video.playing
            to: Math.max(root.video.duration, 0.001)

            // Follow the video, except while the user holds the handle.
            Binding on value {
                value: root.video.position
                when: !slider.pressed
                restoreMode: Binding.RestoreNone
            }

            onMoved: root.video.seekTo(value)
            // Hold the video still while dragging, then carry on as before.
            onPressedChanged: {
                if (pressed) {
                    pausedBefore = root.video.paused
                    root.video.setProperty("pause", true)
                } else {
                    root.video.setProperty("pause", pausedBefore)
                }
            }
            onWheelStep: direction => root.video.seekBy(direction * Settings.smallStep)

            HoverHandler {
                id: hover
            }

            // The time under the mouse.
            Rectangle {
                readonly property real fraction: Math.max(0, Math.min(1, hover.point.position.x / slider.width))

                visible: hover.hovered && slider.enabled
                x: Math.max(0, Math.min(slider.width - width, fraction * slider.width - width / 2))
                y: -height - 6
                width: hoverTime.implicitWidth + 12
                height: hoverTime.implicitHeight + 8
                color: Theme.background
                border.color: Theme.border

                Text {
                    id: hoverTime

                    anchors.centerIn: parent
                    text: root.backend.formatTime(parent.fraction * slider.to)
                    color: Theme.text
                    font.family: Theme.monoFontFamily
                    font.pixelSize: 12
                }
            }
        }

        Text {
            Layout.preferredWidth: 56
            text: root.backend.formatTime(root.video.duration)
            color: Theme.mutedText
            font.family: Theme.monoFontFamily
            font.pixelSize: 12
        }
    }
}
