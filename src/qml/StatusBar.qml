// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import QtQuick.Layouts
import videous

// Details of the open file, and how it is decoded.
Rectangle {
    id: root

    required property var backend
    required property MpvVideo video

    implicitHeight: 26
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
        spacing: 12

        Text {
            Layout.fillWidth: true
            Layout.maximumWidth: Math.ceil(implicitWidth) + 1
            elide: Text.ElideRight
            text: root.backend.formatDetails(root.video.videoCodec, root.video.videoWidth, root.video.videoHeight,
                                             root.video.frameRate, root.video.audioCodec)
            color: Theme.mutedText
            font.family: Theme.monoFontFamily
            font.pixelSize: 12
        }
        // Green when the graphics card decodes, amber when the processor does.
        Text {
            readonly property bool software: root.video.decoder === "no"

            visible: root.video.hasFile && root.video.videoCodec !== "" && root.video.decoder !== ""
            text: "● " + (software ? "software decoding" : root.video.decoder)
            color: software ? Theme.warning : Theme.success
            font.family: Theme.monoFontFamily
            font.pixelSize: 12
        }
        Text {
            visible: root.video.speed !== 1
            text: root.video.speed.toFixed(2) + "× speed"
            color: Theme.accent
            font.family: Theme.monoFontFamily
            font.pixelSize: 12
        }
        Item {
            Layout.fillWidth: true
        }
    }
}
