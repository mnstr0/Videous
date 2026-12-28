// SPDX-FileCopyrightText: 2020 George Florea Bănuș <georgefb899@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later
// Adapted from Haruna (src/qml/MpvVideo.qml and src/mpv/mpvitem.cpp).

import QtQuick
import videous.native

// The video, with mpv's values as named properties and the commands the rest
// of the window uses.
MpvItem {
    id: root

    property bool idle: true
    property string mediaTitle: ""
    property real position: 0
    property real duration: 0
    property bool paused: false
    property bool atEnd: false
    property real volume: 100
    property bool muted: false
    property string decoder: ""
    property int videoWidth: 0
    property int videoHeight: 0
    property real frameRate: 0
    property string videoCodec: ""
    property string audioCodec: ""

    property bool failed: false
    readonly property bool hasFile: !idle
    readonly property bool playing: hasFile && !paused

    onMpvPropertyChanged: (name, value) => {
        switch (name) {
        case "idle-active": idle = value ?? true; break
        case "media-title": mediaTitle = value ?? ""; break
        case "time-pos": position = value ?? 0; break
        case "duration": duration = value ?? 0; break
        case "pause": paused = value ?? false; break
        case "eof-reached": atEnd = value ?? false; break
        case "volume": volume = value ?? 100; break
        case "mute": muted = value ?? false; break
        case "hwdec-current": decoder = value ?? ""; break
        case "width": videoWidth = value ?? 0; break
        case "height": videoHeight = value ?? 0; break
        case "container-fps": frameRate = value ?? 0; break
        case "current-tracks/video/codec": videoCodec = value ?? ""; break
        case "current-tracks/audio/codec": audioCodec = value ?? ""; break
        }
    }
    onPlaybackFailed: failed = true

    function openFile(path: string) : void {
        failed = false
        setProperty("pause", false)
        command(["loadfile", path])
    }

    function playPause() : void {
        if (!hasFile) {
            return
        }
        if (atEnd) {
            // Play again from the start.
            seekTo(0)
            setProperty("pause", false)
        } else {
            setProperty("pause", !paused)
        }
    }

    function stop() : void {
        command(["stop"])
    }

    function seekTo(seconds: real) : void {
        command(["seek", seconds.toString(), "absolute"])
    }

    function seekBy(seconds: real) : void {
        if (hasFile) {
            command(["seek", seconds.toString(), "relative+exact"])
        }
    }

    function changeVolume(value: real) : void {
        setProperty("volume", Math.round(Math.max(0, Math.min(100, value))))
    }

    function toggleMute() : void {
        setProperty("mute", !muted)
    }
}
