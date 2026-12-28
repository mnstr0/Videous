// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import videous

// What each named action does. The names, texts and keys are in
// src/actions.rs, which checks that every action has a "case" here.
Item {
    id: root

    required property var backend
    required property MpvVideo video
    // False while a menu or dialog is open, so keys meant for it do nothing here.
    property bool shortcutsEnabled: true

    signal openFileRequested()
    signal openFolderRequested()
    signal addFilesRequested()
    signal addFolderRequested()
    signal savePlaylistRequested()
    signal settingsRequested()
    signal selectThemeRequested()
    signal addSubtitleRequested()
    signal playlistRequested()
    signal toggleFullscreenRequested()
    signal exitFullscreenRequested()

    function jump(seconds: int) : void {
        if (video.hasFile) {
            const target = Math.max(0, Math.min(video.duration, video.position + seconds))
            video.seekBy(seconds)
            video.message(backend.formatTime(target) + " / " + backend.formatTime(video.duration))
        }
    }

    function skip(forward: bool) : void {
        if (!Playlists.step(forward, Settings.shuffle, Settings.repeat === "all")) {
            video.message(forward ? "This is the last file" : "This is the first file")
        }
    }

    // What to do when a file has played to its end. mpv itself repeats a file.
    function finish() : void {
        if (Settings.repeat === "off" || Settings.repeat === "all") {
            Playlists.step(true, Settings.shuffle, Settings.repeat === "all")
        }
    }

    readonly property var repeatModes: [
        { id: "off", label: "Stop after the last file" },
        { id: "all", label: "Repeat the playlist" },
        { id: "one", label: "Repeat the file" },
        { id: "stop", label: "Stop after each file" }
    ]

    function repeatText() : string {
        return repeatModes.find(mode => mode.id === Settings.repeat)?.label ?? ""
    }

    function changeRepeat() : void {
        const now = repeatModes.findIndex(mode => mode.id === Settings.repeat)
        Settings.repeat = repeatModes[(now + 1) % repeatModes.length].id
        video.message(repeatText())
    }

    function toggleShuffle() : void {
        Settings.shuffle = !Settings.shuffle
        Playlists.reshuffle()
        video.message(Settings.shuffle ? "Shuffle on" : "Shuffle off")
    }

    function playPause() : void {
        if (video.hasFile) {
            video.playPause()
        } else {
            Playlists.playLast()
        }
    }

    function trigger(name: string) : void {
        switch (name) {
        case "openFile": openFileRequested(); break
        case "openFolder": openFolderRequested(); break
        case "addFiles": addFilesRequested(); break
        case "addFolder": addFolderRequested(); break
        case "savePlaylist": savePlaylistRequested(); break
        case "settings": settingsRequested(); break
        case "selectTheme": selectThemeRequested(); break
        case "quit": Qt.quit(); break
        case "playPause": playPause(); break
        case "stop": video.stop(); break
        case "next": skip(true); break
        case "previous": skip(false); break
        case "repeat": changeRepeat(); break
        case "shuffle": toggleShuffle(); break
        case "seekForwardSmall": jump(Settings.smallStep); break
        case "seekBackwardSmall": jump(-Settings.smallStep); break
        case "seekForwardMedium": jump(Settings.mediumStep); break
        case "seekBackwardMedium": jump(-Settings.mediumStep); break
        case "seekForwardBig": jump(Settings.bigStep); break
        case "seekBackwardBig": jump(-Settings.bigStep); break
        case "frameForward": video.stepFrame(true); break
        case "frameBackward": video.stepFrame(false); break
        case "speedUp": video.changeSpeed(video.speed + 0.1); break
        case "speedDown": video.changeSpeed(video.speed - 0.1); break
        case "speedReset": video.changeSpeed(1); break
        case "screenshot": video.screenshot(); break
        case "volumeUp": video.changeVolume(video.volume + Settings.volumeStep); break
        case "volumeDown": video.changeVolume(video.volume - Settings.volumeStep); break
        case "mute": video.toggleMute(); break
        case "audioNext": video.changeAudioTrack(true); break
        case "audioPrevious": video.changeAudioTrack(false); break
        case "subtitleToggle": video.toggleSubtitles(); break
        case "subtitleNext": video.changeSubtitleTrack(true); break
        case "subtitlePrevious": video.changeSubtitleTrack(false); break
        case "subtitleLater": video.changeSubtitleDelay(0.1); break
        case "subtitleEarlier": video.changeSubtitleDelay(-0.1); break
        case "addSubtitle": if (video.hasFile) { addSubtitleRequested() } break
        case "playlist": playlistRequested(); break
        case "nowPlaying": Settings.showNowPlaying = !Settings.showNowPlaying; break
        case "toggleFullscreen": toggleFullscreenRequested(); break
        case "exitFullscreen": exitFullscreenRequested(); break
        }
    }

    // The first key of an action, as shown in menus.
    function shortcutText(name: string) : string {
        const keys = backend.actionKeys(name)
        return keys.length > 0 ? keys[0] : ""
    }

    // The name of an action, as shown in menus.
    function text(name: string) : string {
        return backend.actionText(name)
            .replace("{small}", Settings.smallStep)
            .replace("{medium}", Settings.mediumStep)
            .replace("{big}", Settings.bigStep)
    }

    // "Mute (V)"
    function tooltip(name: string) : string {
        const keys = shortcutText(name)
        return keys !== "" ? text(name) + " (" + keys + ")" : text(name)
    }

    Instantiator {
        model: root.backend.actionNames()
        delegate: Shortcut {
            required property string modelData

            sequences: root.backend.actionKeys(modelData)
            enabled: root.shortcutsEnabled
            onActivated: root.trigger(modelData)
        }
    }
}
