// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import videous

// Small colored squares to pick one color from.
FocusScope {
    id: root

    required property var colors
    // What a square stands for. By default the color itself.
    property var names: colors
    property string value: ""

    signal picked(string name)

    // Called for the keys, as in AppNumber.
    function change(direction: int) : void {
        const count = names.length
        const current = names.indexOf(value)
        picked(names[current < 0 ? 0 : (current + direction + count) % count])
    }

    implicitWidth: row.implicitWidth
    implicitHeight: row.implicitHeight
    activeFocusOnTab: true

    Row {
        id: row

        spacing: 2

        Repeater {
            model: root.colors

            Rectangle {
                id: ring

                required property int index
                required property string modelData
                readonly property string name: root.names[index]

                width: 26
                height: 26
                radius: Theme.smallRadius
                color: "transparent"
                border.width: 2
                border.color: name === root.value ? Theme.text : "transparent"

                Rectangle {
                    anchors.fill: parent
                    anchors.margins: 4
                    radius: Theme.smallRadius
                    color: ring.modelData
                    border.color: Theme.border
                }
                MouseArea {
                    id: area

                    anchors.fill: parent
                    hoverEnabled: true
                    onClicked: root.picked(ring.name)
                }
                AppToolTip {
                    text: ring.name
                    visible: area.containsMouse
                }
            }
        }
    }
}
