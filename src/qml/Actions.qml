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
    signal settingsRequested()
    signal selectThemeRequested()
    signal toggleFullscreenRequested()
    signal exitFullscreenRequested()

    function jump(seconds: int) : void {
        if (video.hasFile) {
            const target = Math.max(0, Math.min(video.duration, video.position + seconds))
            video.seekBy(seconds)
            video.message(backend.formatTime(target) + " / " + backend.formatTime(video.duration))
        }
    }

    function trigger(name: string) : void {
        switch (name) {
        case "openFile": openFileRequested(); break
        case "settings": settingsRequested(); break
        case "selectTheme": selectThemeRequested(); break
        case "quit": Qt.quit(); break
        case "playPause": video.playPause(); break
        case "stop": video.stop(); break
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
        return text(name) + " (" + shortcutText(name) + ")"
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
