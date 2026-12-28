// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick

// What each named action does. The names, texts and keys are in
// src/actions.rs, which checks that every action has a "case" here.
Item {
    id: root

    required property var backend
    required property MpvVideo video
    // False while a menu or dialog is open, so keys meant for it do nothing here.
    property bool shortcutsEnabled: true

    signal openFileRequested()
    signal toggleFullscreenRequested()
    signal exitFullscreenRequested()

    readonly property int smallStep: 5
    readonly property int mediumStep: 15
    readonly property int bigStep: 30
    readonly property int volumeStep: 5

    function trigger(name: string) : void {
        switch (name) {
        case "openFile": openFileRequested(); break
        case "quit": Qt.quit(); break
        case "playPause": video.playPause(); break
        case "stop": video.stop(); break
        case "seekForwardSmall": video.seekBy(smallStep); break
        case "seekBackwardSmall": video.seekBy(-smallStep); break
        case "seekForwardMedium": video.seekBy(mediumStep); break
        case "seekBackwardMedium": video.seekBy(-mediumStep); break
        case "seekForwardBig": video.seekBy(bigStep); break
        case "seekBackwardBig": video.seekBy(-bigStep); break
        case "volumeUp": video.changeVolume(video.volume + volumeStep); break
        case "volumeDown": video.changeVolume(video.volume - volumeStep); break
        case "mute": video.toggleMute(); break
        case "toggleFullscreen": toggleFullscreenRequested(); break
        case "exitFullscreen": exitFullscreenRequested(); break
        }
    }

    // The first key of an action, as shown in menus.
    function shortcutText(name: string) : string {
        const keys = backend.actionKeys(name)
        return keys.length > 0 ? keys[0] : ""
    }

    // "Mute (V)"
    function tooltip(name: string) : string {
        return backend.actionText(name) + " (" + shortcutText(name) + ")"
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
