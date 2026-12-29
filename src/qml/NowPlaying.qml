// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import QtQuick.Controls.Basic
import videous

// Details of the open file, as in Audious's panel of the same name.
Rectangle {
    id: root

    required property var backend
    required property MpvVideo video

    readonly property string path: video.hasFile ? video.path : ""
    readonly property int slash: path.lastIndexOf("/")
    readonly property string fileName: path.substring(slash + 1)

    // Pairs of a label and a value. Empty values are not shown.
    readonly property var details: [
        ["File", fileName],
        ["Folder", path.substring(0, slash)],
        ["Size", path !== "" ? backend.fileSize(path) : ""],
        ["Length", video.duration > 0 ? backend.formatTime(video.duration) : ""],
        ["Video", backend.formatDetails(video.videoCodec, 0, 0, 0, "")],
        ["Picture", backend.formatDetails("", video.videoWidth, video.videoHeight, video.frameRate, "")],
        ["HDR", video.hdrKind === "" ? "" : video.hdrKind + (video.hdrActive ? "" : ", shown in normal colors")],
        ["Decoder", video.videoCodec === "" ? "" : video.decoder === "no" ? "software" : video.decoder],
        ["Audio", backend.formatDetails("", 0, 0, 0, video.audioCodec)],
        ["Sound", video.sampleRate > 0 ? video.channels + " · " + video.sampleRate / 1000 + " kHz" : ""],
        ["Output", video.exclusive.active ? SoundCards.name(video.exclusive.held) + " · " + (video.exclusive.quality[1] ?? "") : ""],
        ["Subtitles", video.subtitleTrack > 0 ? video.trackName(video.subtitleTracks, video.subtitleTrack) : ""]
    ]

    color: Theme.background

    AppText {
        id: header

        x: 12
        height: 30
        verticalAlignment: Text.AlignVCenter
        text: "NOW PLAYING"
        color: Theme.mutedText
        font.pixelSize: 12
        font.weight: Font.DemiBold
    }
    Rectangle {
        y: 30
        width: parent.width
        height: 1
        color: Theme.border
    }

    AppText {
        anchors.centerIn: parent
        visible: !root.video.hasFile
        text: "Nothing is playing"
        color: Theme.mutedText
    }

    Flickable {
        anchors {
            fill: parent
            topMargin: 31
        }
        visible: root.video.hasFile
        contentHeight: column.height + 24
        boundsBehavior: Flickable.StopAtBounds
        clip: true
        ScrollBar.vertical: AppScrollBar {}

        Column {
            id: column

            x: 12
            y: 12
            width: parent.width - 24
            spacing: 8

            AppText {
                width: parent.width
                bottomPadding: 6
                wrapMode: Text.Wrap
                text: root.video.mediaTitle
                color: Theme.accent
                font.weight: Font.Medium
            }
            Repeater {
                model: root.details.filter(detail => detail[1] !== "")

                Row {
                    id: detail

                    required property var modelData

                    width: column.width

                    AppText {
                        width: 72
                        text: detail.modelData[0]
                        color: Theme.mutedText
                        font.pixelSize: 12
                    }
                    AppText {
                        width: parent.width - 72
                        wrapMode: Text.WrapAnywhere
                        text: detail.modelData[1]
                        font.family: Theme.monoFontFamily
                        font.pixelSize: 12
                    }
                }
            }
        }
    }
}
