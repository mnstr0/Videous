// SPDX-FileCopyrightText: 2020 George Florea Bănuș <georgefb899@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later
// Adapted from Haruna (src/qml/MpvVideo.qml and src/mpv/mpvitem.cpp).

import QtQuick
import QtCore as Core
import videous
import videous.native

// The video, with mpv's values as named properties and the commands the rest
// of the window uses.
HdrItem {
    id: root

    property bool idle: true
    property string mediaTitle: ""
    property real position: 0
    property real duration: 0
    property bool paused: false
    property bool atEnd: false
    // mpv's own volume. The volume bar can also stand for the sound card's.
    property real mpvVolume: 100
    readonly property real volume: exclusive.ownsVolume ? exclusive.level : mpvVolume
    property bool muted: false
    property string decoder: ""
    property int videoWidth: 0
    property int videoHeight: 0
    property real frameRate: 0
    property string videoCodec: ""
    property string audioCodec: ""
    property int sampleRate: 0
    property string channels: ""
    property int channelCount: 0
    property string sampleFormat: ""
    readonly property alias exclusive: exclusive

    // The curve that turns the file's numbers into light, such as "pq".
    property string gamma: ""
    readonly property bool isHdr: gamma === "pq" || gamma === "hlg"
    // "HDR10", "HLG", "Dolby Vision 8", or empty for normal video.
    readonly property string hdrKind: {
        if (!isHdr) {
            return ""
        }
        const profile = tracks.find(track => track.type === "video" && track.selected)?.["dolby-vision-profile"] ?? 0
        return profile > 0 ? "Dolby Vision " + profile : gamma === "hlg" ? "HLG" : "HDR10"
    }

    property real speed: 1
    property real aspectRatio: 0
    property real subtitleDelay: 0

    // Everything in the file, as mpv describes it (see "track-list" in its manual).
    property var tracks: []
    readonly property var audioTracks: tracks.filter(track => track.type === "audio")
    readonly property var subtitleTracks: tracks.filter(track => track.type === "sub")
    // The number of the track in use, or 0 for none.
    readonly property int audioTrack: audioTracks.find(track => track.selected)?.id ?? 0
    readonly property int subtitleTrack: subtitleTracks.find(track => track.selected)?.id ?? 0
    // Not true for music with a cover picture.
    readonly property bool hasMovingPicture: tracks.some(track => track.type === "video" && track.selected
                                                                  && !track.image && !track.albumart)
    // The subtitles that were on before they were turned off in this file.
    property int lastSubtitleTrack: 0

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
        case "volume": mpvVolume = value ?? 100; break
        case "mute": muted = value ?? false; break
        case "hwdec-current": decoder = value ?? ""; break
        case "width": videoWidth = value ?? 0; break
        case "height": videoHeight = value ?? 0; break
        case "container-fps": frameRate = value ?? 0; break
        case "track-list": tracks = value ?? []; break
        case "sub-delay": subtitleDelay = value ?? 0; break
        case "video-params/aspect": aspectRatio = value ?? 0; break
        case "video-params": gamma = value?.gamma ?? ""; break
        case "speed": speed = value ?? 1; break
        case "current-tracks/video/codec": videoCodec = value ?? ""; break
        case "current-tracks/audio/codec": audioCodec = value ?? ""; break
        case "audio-params/samplerate": sampleRate = value ?? 0; break
        case "audio-params/hr-channels": channels = value ?? ""; break
        case "audio-params/channel-count": channelCount = value ?? 0; break
        case "audio-params/format": sampleFormat = value ?? ""; break
        case "audio-out-params": exclusive.formatChanges++; break
        case "current-ao": exclusive.output = value ?? ""; break
        }
    }
    onPlaybackFailed: failed = true
    onSubtitleAdded: worked => message(worked ? "Subtitle file added" : "This subtitle file could not be read")
    onScreenshotDone: path => message(path !== "" ? "Saved " + path : "The screenshot could not be saved")

    hdrWanted: Settings.hdr

    ExclusiveSound {
        id: exclusive

        video: root
    }

    // Sent to mpv now and whenever the setting changes.
    MpvOption { video: root; name: "hwdec"; value: Settings.hwdec(Settings.hardwareDecoding) }
    MpvOption { video: root; name: "volume"; value: exclusive.ownsVolume ? exclusive.softwareLevel : Settings.volume }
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

    // When the decoder changes during a video, mpv doesn't always say so.
    Timer {
        interval: 1000
        repeat: true
        running: root.hasFile && root.videoCodec !== ""
        onTriggered: root.askForDecoder()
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
        // Tracks and timing chosen for the last file say nothing about this one.
        lastSubtitleTrack = 0
        const options = "aid=auto,sub-delay=0,pause=no,start=" + start + ",sid=" + (Settings.showSubtitles ? "auto" : "no")
        exclusive.prepare()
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
        const percent = Math.round(Math.max(0, Math.min(100, value)))
        if (exclusive.ownsVolume) {
            exclusive.setLevel(percent)
        } else {
            Settings.volume = percent
        }
        message("Volume " + percent + "%")
    }

    function toggleMute() : void {
        Settings.muted = !Settings.muted
        message(Settings.muted ? "Muted" : "Volume " + Math.round(volume) + "%")
    }

    function toggleExclusive() : void {
        Settings.exclusive = !Settings.exclusive
        if (!Settings.exclusive) {
            message("Exclusive output off")
        } else if (!exclusive.refused) {
            message("Exclusive output on: " + SoundCards.name(exclusive.choice))
        }
    }

    // "2. English · Commentary · AC-3"
    function trackLabel(track: var) : string {
        const parts = []
        if (track.lang) {
            parts.push(languageName(track.lang))
        }
        if (track.title) {
            parts.push(track.title)
        }
        if (track.codec && track.type === "audio") {
            parts.push(track.codec.toUpperCase())
        }
        return track.id + ". " + (parts.length > 0 ? parts.join(" · ") : "Unnamed")
    }

    function trackName(list: var, id: int) : string {
        const track = list.find(track => track.id === id)
        return track ? trackLabel(track) : "Off"
    }

    function setAudioTrack(id: int) : void {
        setProperty("aid", id > 0 ? id : "no")
        message("Audio: " + trackName(audioTracks, id))
    }

    function setSubtitleTrack(id: int) : void {
        if (id === 0) {
            lastSubtitleTrack = subtitleTrack
        }
        setProperty("sid", id > 0 ? id : "no")
        message("Subtitles: " + trackName(subtitleTracks, id))
    }

    // The next number after `id` in a list of tracks, or the one before.
    function neighbor(ids: var, id: int, forward: bool) : int {
        const place = ids.indexOf(id)
        return ids[(place + (forward ? 1 : -1) + ids.length) % ids.length]
    }

    function changeAudioTrack(forward: bool) : void {
        if (audioTracks.length > 0) {
            setAudioTrack(neighbor(audioTracks.map(track => track.id), audioTrack, forward))
        } else if (hasFile) {
            message("This file has no sound")
        }
    }

    // "Off" is one of the choices.
    function changeSubtitleTrack(forward: bool) : void {
        if (subtitleTracks.length > 0) {
            setSubtitleTrack(neighbor([0, ...subtitleTracks.map(track => track.id)], subtitleTrack, forward))
        } else if (hasFile) {
            message("This file has no subtitles")
        }
    }

    // Also counts for the files after this one.
    function toggleSubtitles() : void {
        const show = hasFile && subtitleTracks.length > 0 ? subtitleTrack === 0 : !Settings.showSubtitles
        Settings.showSubtitles = show
        if (subtitleTracks.length === 0) {
            message(show ? "Subtitles on" : "Subtitles off")
        } else if (show) {
            setSubtitleTrack(lastSubtitleTrack > 0 ? lastSubtitleTrack : subtitleTracks[0].id)
        } else {
            setSubtitleTrack(0)
        }
    }

    function changeSubtitleDelay(seconds: real) : void {
        if (hasFile) {
            // One decimal, so that 0.1 ten times is exactly 1.
            const delay = Math.round((subtitleDelay + seconds) * 10) / 10
            setProperty("sub-delay", delay)
            message("Subtitles " + Math.abs(delay).toFixed(1) + " s " + (delay < 0 ? "earlier" : "later"))
        }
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
