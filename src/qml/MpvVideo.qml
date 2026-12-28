// SPDX-FileCopyrightText: 2020 George Florea Bănuș <georgefb899@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later
// Adapted from Haruna (src/qml/MpvVideo.qml and src/mpv/mpvitem.cpp).

import QtQuick
import QtCore as Core
import videous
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
    property int sampleRate: 0
    property string channels: ""

    property real speed: 1

    // The open file, or empty.
    property string path: ""
    property bool failed: false
    readonly property bool hasFile: !idle
    readonly property bool playing: hasFile && !paused

    // Something worth telling the user for a moment.
    signal message(string text)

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
        case "speed": speed = value ?? 1; break
        case "current-tracks/video/codec": videoCodec = value ?? ""; break
        case "current-tracks/audio/codec": audioCodec = value ?? ""; break
        case "audio-params/samplerate": sampleRate = value ?? 0; break
        case "audio-params/hr-channels": channels = value ?? ""; break
        }
    }
    onPlaybackFailed: failed = true
    onScreenshotDone: path => message(path !== "" ? "Saved " + path : "The screenshot could not be saved")

    // Sent to mpv now and whenever the setting changes.
    MpvOption { video: root; name: "hwdec"; value: Settings.hardwareDecoding }
    MpvOption { video: root; name: "volume"; value: Settings.volume }
    MpvOption { video: root; name: "mute"; value: Settings.muted }
    MpvOption { video: root; name: "loop-file"; value: Settings.repeat === "one" ? "inf" : "no" }
    MpvOption { video: root; name: "alang"; value: Settings.audioLanguage }
    MpvOption { video: root; name: "slang"; value: Settings.subtitleLanguage }
    MpvOption { video: root; name: "sub-auto"; value: "fuzzy" }
    MpvOption { video: root; name: "sub-file-paths"; value: Settings.subtitleFolders }
    MpvOption { video: root; name: "sub-font"; value: Settings.subtitleFont }
    MpvOption { video: root; name: "sub-font-size"; value: Settings.subtitleSize }
    MpvOption { video: root; name: "sub-color"; value: Settings.subtitleColor }
    MpvOption { video: root; name: "sub-outline-color"; value: Settings.subtitleBorderColor }
    MpvOption { video: root; name: "sub-outline-size"; value: Settings.subtitleBorderSize }
    MpvOption { video: root; name: "screenshot-format"; value: Settings.screenshotFormat }
    MpvOption { video: root; name: "screenshot-template"; value: "%F-%04n" }
    MpvOption {
        video: root
        name: "screenshot-dir"
        value: Settings.screenshotFolder !== "" ? Settings.screenshotFolder
               : decodeURIComponent(Core.StandardPaths.writableLocation(Core.StandardPaths.PicturesLocation).toString().replace("file://", ""))
    }

    property bool replaying: false
    onAtEndChanged: {
        if (!atEnd && replaying) {
            replaying = false
            setProperty("pause", false)
        }
    }

    // Pause while the window is hidden, and carry on when it is back.
    property bool pausedByHiding: false
    onWindowHiddenChanged: {
        if (windowHidden && playing && Settings.pauseWhenHidden) {
            pausedByHiding = true
            setProperty("pause", true)
        } else if (!windowHidden && pausedByHiding) {
            pausedByHiding = false
            setProperty("pause", false)
        }
    }

    // In case the app is stopped by force.
    Timer {
        interval: 10000
        repeat: true
        running: root.playing
        onTriggered: root.rememberPosition()
    }

    // Playlists.play and Playlists.open lead here.
    function openFile(newPath: string) : void {
        rememberPosition()
        failed = false
        replaying = false
        path = newPath
        const start = Settings.resumePosition ? History.position(newPath) : 0
        // "pause=no" has to be sent along with the file. Sent on its own at the end
        // of the last file, mpv may pause again before it gets to this one.
        const options = "pause=no,start=" + start + ",sid=" + (Settings.showSubtitles ? "auto" : "no")
        command(["loadfile", newPath, "replace", "-1", options])
        History.opened(newPath)
        if (start > 0) {
            message("Continuing where you stopped")
        }
    }

    // The open file has a new name. It keeps playing.
    function fileRenamed(oldPath: string, newPath: string) : void {
        if (path === oldPath) {
            path = newPath
        }
    }

    // So the file can continue here next time.
    function rememberPosition() : void {
        if (hasFile && path !== "" && duration > 0) {
            History.setPosition(path, position, duration)
        }
    }

    function playPause() : void {
        if (!hasFile) {
            return
        }
        if (atEnd) {
            // Play again from the start. At the end mpv keeps itself paused, so
            // carry on only once it has left the end.
            replaying = true
            seekTo(0)
        } else {
            setProperty("pause", !paused)
        }
    }

    function stop() : void {
        rememberPosition()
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

    // mpv follows the setting, so the volume is also remembered.
    function changeVolume(value: real) : void {
        Settings.volume = Math.round(Math.max(0, Math.min(100, value)))
        message("Volume " + Settings.volume + "%")
    }

    function toggleMute() : void {
        Settings.muted = !Settings.muted
        message(Settings.muted ? "Muted" : "Volume " + Settings.volume + "%")
    }

    function changeSpeed(value: real) : void {
        // Two decimals, so that 0.1 ten times is exactly 1.
        const speed = Math.round(Math.max(0.1, Math.min(4, value)) * 100) / 100
        setProperty("speed", speed)
        message("Speed " + speed.toFixed(2) + "×")
    }

    function stepFrame(forward: bool) : void {
        if (hasFile) {
            command([forward ? "frame-step" : "frame-back-step"])
        }
    }

    function screenshot() : void {
        if (hasFile) {
            takeScreenshot()
        }
    }
}
