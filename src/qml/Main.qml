// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import videous.mpv

Kirigami.ApplicationWindow {
    id: root

    // The Rust Backend object, handed over by main.rs.
    required property var backend
    property bool failed: false

    title: "Videous"
    width: 1280
    height: 720
    visible: true

    MpvVideo {
        id: video

        anchors.fill: parent

        // mpv can only show video once its drawing area exists.
        onReady: command(["loadfile", root.backend.initialFile])
        onPlaybackFailed: root.failed = true
        onHwdecCurrentChanged: {
            if (hwdecCurrent !== "") {
                root.backend.reportHwdec(hwdecCurrent)
            }
        }
    }

    Rectangle {
        anchors {
            top: parent.top
            left: parent.left
            margins: Kirigami.Units.largeSpacing
        }
        width: label.implicitWidth + Kirigami.Units.largeSpacing * 2
        height: label.implicitHeight + Kirigami.Units.largeSpacing
        radius: Kirigami.Units.cornerRadius
        color: "#b0000000"

        QQC2.Label {
            id: label

            anchors.centerIn: parent
            color: "white"
            text: root.failed
                ? "mpv could not play this file"
                : "hwdec-current: " + (video.hwdecCurrent || "(waiting)")
        }
    }
}
