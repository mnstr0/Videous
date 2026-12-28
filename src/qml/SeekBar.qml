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

            // The time under the mouse, and what the video shows there.
            Rectangle {
                id: bubble

                readonly property real fraction: slider.pressed ? slider.visualPosition
                                                 : Math.max(0, Math.min(1, hover.point.position.x / slider.width))
                readonly property bool hasPicture: Settings.showPreview && root.video.hasMovingPicture
                                                   && root.video.aspectRatio > 0

                visible: (hover.hovered || slider.pressed) && slider.enabled
                x: Math.max(0, Math.min(slider.width - width, fraction * slider.width - width / 2))
                y: -height - 6
                width: (hasPicture ? preview.width : hoverTime.implicitWidth) + 12
                height: hoverTime.implicitHeight + 8 + (hasPicture ? preview.height + 6 : 0)
                color: Theme.background
                border.color: Theme.border

                Loader {
                    id: preview

                    // Tall videos get a narrower picture instead of a huge one.
                    readonly property real pictureHeight: Math.min(Settings.previewWidth / Math.max(root.video.aspectRatio, 0.1),
                                                                   Settings.previewWidth)

                    x: 6
                    y: 6
                    width: Math.round(pictureHeight * root.video.aspectRatio)
                    height: Math.round(pictureHeight)
                    // Nothing is loaded before the mouse is over the bar.
                    active: bubble.hasPicture && (bubble.visible || item !== null)
                    sourceComponent: Preview {
                        path: root.video.path
                        time: bubble.fraction * slider.to
                    }
                }
                Text {
                    id: hoverTime

                    anchors {
                        horizontalCenter: parent.horizontalCenter
                        bottom: parent.bottom
                        bottomMargin: 4
                    }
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
