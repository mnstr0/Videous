// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import QtQuick.Layouts
import videous

// Details of the open file and how it is decoded, the size of the playlist, and
// a button for the panel at each side.
Rectangle {
    id: root

    required property var backend
    required property MpvVideo video
    required property Actions actions

    component PanelButton: IconButton {
        required property bool atLeft

        readonly property bool isPlaylist: (Settings.playlistSide === "left") === atLeft
        readonly property bool shown: isPlaylist ? Settings.showPlaylist : Settings.showNowPlaying
        readonly property string actionName: isPlaylist ? "playlist" : "nowPlaying"

        implicitHeight: 24
        iconName: "panel-" + (atLeft ? "left" : "right") + (shown ? "-close" : "-open")
        tooltip: root.actions.tooltip(actionName)
        onClicked: root.actions.trigger(actionName)
    }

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
            leftMargin: 6
            rightMargin: 6
        }
        spacing: 12

        PanelButton { atLeft: true }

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
        // Green when the screen shows it in HDR.
        Text {
            visible: root.video.hdrKind !== ""
            text: root.video.hdrKind + (root.video.hdrActive ? "" : " → SDR")
            color: root.video.hdrActive ? Theme.success : Theme.mutedText
            font.family: Theme.monoFontFamily
            font.pixelSize: 12
        }
        // Only with exclusive output. Green when the card gets the file's own
        // samples, amber when something changes them.
        Text {
            readonly property var quality: root.video.exclusive.quality

            Layout.fillWidth: true
            Layout.maximumWidth: Math.ceil(implicitWidth) + 1
            elide: Text.ElideRight
            visible: quality.length > 0
            text: "● " + (quality[1] ?? "")
            color: quality[0] === "perfect" ? Theme.success : quality[0] === "changed" ? Theme.warning : Theme.mutedText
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
        Text {
            text: Playlists.summary
            color: Theme.mutedText
            font.family: Theme.monoFontFamily
            font.pixelSize: 12
        }
        PanelButton { atLeft: false }
    }
}
