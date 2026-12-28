// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import videous

// The menu of the video itself, opened with the right mouse button.
AppMenu {
    id: root

    required property Actions actions
    required property MpvVideo video

    // A click that closes the menu should not also pause the video.
    modal: true
    dim: false

    ActionItem { actions: root.actions; actionName: "playPause" }
    ActionItem { actions: root.actions; actionName: "stop" }
    ActionItem { actions: root.actions; actionName: "next" }
    ActionItem { actions: root.actions; actionName: "previous" }
    AppMenuSeparator {}
    TrackMenu {
        title: "Audio"
        video: root.video
        tracks: root.video.audioTracks
        onPicked: id => root.video.setAudioTrack(id)
    }
    TrackMenu {
        title: "Subtitles"
        video: root.video
        tracks: root.video.subtitleTracks
        onPicked: id => root.video.setSubtitleTrack(id)

        AppMenuSeparator {}
        ActionItem {
            actions: root.actions
            actionName: "addSubtitle"
            enabled: root.video.hasFile
        }
    }
    ActionItem { actions: root.actions; actionName: "screenshot" }
    AppMenuSeparator {}
    ActionItem { actions: root.actions; actionName: "playlist" }
    ActionItem { actions: root.actions; actionName: "nowPlaying" }
    ActionItem { actions: root.actions; actionName: "toggleFullscreen" }
    AppMenuSeparator {}
    ActionItem { actions: root.actions; actionName: "openFile" }
    ActionItem { actions: root.actions; actionName: "settings" }
}
