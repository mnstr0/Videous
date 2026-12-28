// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import videous

// "Open Recent": the files played lately, newest first.
AppMenu {
    id: root

    required property MpvVideo video
    property var files: []

    function reload() : void {
        files = History.recent(Settings.recentFiles)
    }

    title: "Open Recent"
    enabled: files.length > 0
    Component.onCompleted: reload()
    onAboutToShow: reload()

    Connections {
        target: History

        function onChanged() : void {
            root.reload()
        }
    }
    Connections {
        target: Settings

        function onChanged() : void {
            if (root.files.length !== Settings.recentFiles) {
                root.reload()
            }
        }
    }
    Instantiator {
        model: root.files
        delegate: AppMenuItem {
            required property string modelData

            text: modelData.substring(modelData.lastIndexOf("/") + 1)
            onTriggered: root.video.openFile(modelData)
        }
        onObjectAdded: (index, object) => root.insertItem(index, object)
        onObjectRemoved: (index, object) => root.removeItem(object)
    }
}
