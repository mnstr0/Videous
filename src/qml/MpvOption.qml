// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import videous.native

// Keeps one of mpv's options equal to a setting, also while a video plays.
QtObject {
    required property MpvItem video
    required property string name
    required property var value

    property bool ready: false

    onValueChanged: {
        if (ready) {
            video.setProperty(name, value)
        }
    }
    Component.onCompleted: {
        ready = true
        video.setProperty(name, value)
    }
}
