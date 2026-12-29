// SPDX-FileCopyrightText: 2023 George Florea Bănuș <georgefb899@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later
// Adapted from Haruna (src/mpv/mpvpreview.cpp).

import QtQuick
import videous
import videous.native

// A small, silent picture of the video at another time. It is a second player
// that opens the same file and stays paused.
MpvItem {
    id: root

    required property string path
    // In seconds.
    required property real time

    property bool usable: false

    function load() : void {
        if (usable && path !== "") {
            command(["loadfile", path, "replace", "-1", "start=" + time])
        }
    }

    // Quick while the mouse moves: goes to the closest complete picture in the
    // file, which can be a few seconds off. Exact once the mouse rests.
    onTimeChanged: {
        if (!moveTimer.running) {
            moveTimer.start()
        }
        restTimer.restart()
    }
    onPathChanged: load()
    // The file just opened. The mouse may have moved on in the meantime.
    onMpvPropertyChanged: (name, value) => {
        if (name === "duration" && value > 0) {
            restTimer.restart()
        }
    }
    onReady: {
        const options = {
            "pause": true, "mute": true, "aid": "no", "sid": "no", "audio-file-auto": "no", "sub-auto": "no",
            "audio-display": "no", "osd-level": 0, "hwdec": Settings.hwdec(Settings.hardwareDecoding)
        }
        for (const name in options) {
            setProperty(name, options[name])
        }
        usable = true
        load()
    }

    Timer {
        id: moveTimer

        interval: 50
        onTriggered: root.command(["seek", root.time.toString(), "absolute+keyframes"])
    }
    Timer {
        id: restTimer

        interval: 200
        onTriggered: root.command(["seek", root.time.toString(), "absolute+exact"])
    }
}
