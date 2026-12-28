// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import videous

// A menu that starts with the tracks of one kind in the open file.
AppMenu {
    id: root

    required property MpvVideo video
    required property var tracks

    signal picked(int id)

    AppMenuItem {
        text: "No Tracks"
        enabled: false
        visible: root.tracks.length === 0
        height: visible ? implicitHeight : 0
    }
    Instantiator {
        model: root.tracks
        delegate: AppMenuItem {
            required property var modelData

            text: root.video.trackLabel(modelData)
            ticked: modelData.selected
            onTriggered: root.picked(modelData.id)
        }
        onObjectAdded: (index, object) => root.insertItem(index, object)
        onObjectRemoved: (index, object) => root.removeItem(object)
    }
}
