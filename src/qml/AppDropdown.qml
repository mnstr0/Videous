// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import QtQuick.Controls.Basic
import videous

// A button that opens a list to choose one entry from.
AppButton {
    id: root

    // Each option is { id, label }.
    property var options: []
    property string value: ""

    signal picked(string id)

    readonly property int current: options.findIndex(option => option.id === value)

    text: current >= 0 ? options[current].label : value
    trailingIcon: "chevron-down"
    onClicked: list.open()

    Popup {
        id: list

        function choose(index: int) : void {
            close()
            root.picked(root.options[index].id)
        }

        y: root.height + 2
        x: root.width - width
        width: Math.max(root.width, 200)
        height: Math.min(300, view.contentHeight + topPadding + bottomPadding)
        margins: 8
        padding: 5
        focus: true
        onOpened: {
            view.currentIndex = Math.max(0, root.current)
            view.positionViewAtIndex(view.currentIndex, ListView.Center)
            view.forceActiveFocus()
        }
        onClosed: root.forceActiveFocus()

        background: Rectangle {
            radius: Theme.radius
            color: Theme.popover
            border.color: Theme.border
        }

        contentItem: ListView {
            id: view

            clip: true
            model: list.visible ? root.options : []
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: AppScrollBar {}

            Keys.onPressed: event => {
                switch (event.key) {
                case Qt.Key_W: decrementCurrentIndex(); break
                case Qt.Key_S: incrementCurrentIndex(); break
                case Qt.Key_F:
                case Qt.Key_Space:
                case Qt.Key_Return:
                case Qt.Key_Enter: list.choose(currentIndex); break
                default: return
                }
                event.accepted = true
            }

            delegate: Rectangle {
                id: row

                required property int index
                required property var modelData

                width: ListView.view.width
                height: 26
                radius: Theme.smallRadius
                color: ListView.isCurrentItem ? Theme.pressed : area.containsMouse ? Theme.hover : "transparent"

                AppText {
                    anchors {
                        left: parent.left
                        right: mark.left
                        leftMargin: 8
                        verticalCenter: parent.verticalCenter
                    }
                    elide: Text.ElideRight
                    text: row.modelData.label
                    font.pixelSize: 13
                }
                AppIcon {
                    id: mark

                    anchors {
                        right: parent.right
                        rightMargin: 8
                        verticalCenter: parent.verticalCenter
                    }
                    visible: row.index === root.current
                    icon: "check"
                }
                MouseArea {
                    id: area

                    anchors.fill: parent
                    hoverEnabled: true
                    onClicked: list.choose(row.index)
                }
            }
        }
    }
}
