// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import videous

// A box in the middle of the window, with a title and a close button.
Popup {
    id: root

    property string title: ""
    default property alias content: body.data

    parent: Overlay.overlay
    anchors.centerIn: parent
    padding: 16
    topPadding: 10
    modal: true
    focus: true

    Overlay.modal: Rectangle {
        color: "#80000000"
    }
    background: Rectangle {
        radius: Theme.radius
        color: Theme.popover
        border.color: Theme.border
    }

    contentItem: ColumnLayout {
        spacing: 10

        RowLayout {
            Layout.fillWidth: true
            spacing: 12

            AppText {
                text: root.title
                font.pixelSize: 16
                font.weight: Font.DemiBold
            }
            // Slanted lines, only in the retro look.
            Item {
                Layout.fillWidth: true
                Layout.preferredHeight: 8
                clip: true

                Repeater {
                    model: Theme.retro ? Math.ceil(parent.width / 6) : 0

                    Rectangle {
                        required property int index

                        x: index * 6 + 2
                        y: -2
                        width: 1.5
                        height: 12
                        rotation: 45
                        antialiasing: true
                        color: Theme.hatch
                    }
                }
            }
            IconButton {
                iconName: "close"
                tooltip: "Close (Esc)"
                onClicked: root.close()
            }
        }
        Item {
            id: body

            Layout.fillWidth: true
            Layout.fillHeight: true
        }
    }
}
