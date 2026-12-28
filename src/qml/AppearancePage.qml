// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import QtQuick.Controls.Basic
import videous

SettingsPage {
    id: root

    property string previewedTheme: ""

    function focusThemes() : void {
        themes.forceActiveFocus()
    }

    title: "Appearance"

    SettingsGroup {
        title: "Theme"
        description: "Point at a theme, or move to it with W/S or the arrow keys, to try it. Click it or press F to use it."

        ListView {
            id: themes

            // The theme in use. The retro look's own colors use none.
            readonly property string used: Settings.retro && Settings.ink !== "" ? "" : Settings.theme

            function choose(name: string) : void {
                Settings.theme = name
                Settings.ink = ""
                root.previewedTheme = ""
            }

            width: parent?.width ?? 0
            height: 210
            topMargin: 4
            bottomMargin: 4
            leftMargin: 4
            clip: true
            activeFocusOnTab: true
            boundsBehavior: Flickable.StopAtBounds
            model: Theme.names()
            currentIndex: -1
            ScrollBar.vertical: AppScrollBar {}

            Component.onCompleted: positionViewAtIndex(model.indexOf(Settings.theme), ListView.Center)
            onActiveFocusChanged: {
                if (activeFocus) {
                    currentIndex = Math.max(0, model.indexOf(Settings.theme))
                    positionViewAtIndex(currentIndex, ListView.Contain)
                } else {
                    currentIndex = -1
                    root.previewedTheme = ""
                }
            }

            // At either end of the list, the keys go on to the next setting.
            function moveBy(step: int) : bool {
                const next = currentIndex + step
                if (next < 0 || next >= count) {
                    return false
                }
                currentIndex = next
                root.previewedTheme = model[next]
                return true
            }

            Keys.onPressed: event => {
                switch (event.key) {
                case Qt.Key_W:
                case Qt.Key_Up: event.accepted = moveBy(-1); break
                case Qt.Key_S:
                case Qt.Key_Down: event.accepted = moveBy(1); break
                case Qt.Key_F:
                case Qt.Key_Space:
                case Qt.Key_Return:
                case Qt.Key_Enter:
                    choose(model[currentIndex])
                    event.accepted = true
                    break
                default: event.accepted = false
                }
            }

            HoverHandler {
                onHoveredChanged: {
                    if (!hovered) {
                        root.previewedTheme = ""
                    }
                }
            }

            delegate: Rectangle {
                id: row

                required property int index
                required property string modelData

                width: ListView.view.width - 16
                height: 26
                radius: Theme.smallRadius
                color: modelData === themes.used ? Theme.pressed
                       : ListView.isCurrentItem || area.containsMouse ? Theme.hover : "transparent"
                border.width: ListView.isCurrentItem ? 1 : 0
                border.color: Theme.text

                AppText {
                    x: 8
                    anchors.verticalCenter: parent.verticalCenter
                    text: row.modelData
                    font.pixelSize: 13
                }
                AppText {
                    anchors {
                        right: parent.right
                        rightMargin: 8
                        verticalCenter: parent.verticalCenter
                    }
                    text: Theme.appearance(row.modelData)
                    color: Theme.mutedText
                    font.pixelSize: 12
                }
                MouseArea {
                    id: area

                    anchors.fill: parent
                    hoverEnabled: true
                    onEntered: root.previewedTheme = row.modelData
                    onClicked: themes.choose(row.modelData)
                }
            }
        }
    }

    SettingsGroup {
        title: "Retro"

        SettingsRow {
            title: "Retro interface"
            description: "Square corners, pixel icons and fixed-width text, like an old screen."

            AppSwitch {
                on: Settings.retro
                onFlipped: on => Settings.retro = on
            }
        }
        SettingsRow {
            visible: Settings.retro
            title: "Color"
            description: "One color on black. To use a theme's colors instead, choose a theme above."

            Swatches {
                colors: Theme.inkColors()
                names: Theme.inkNames()
                value: Settings.ink
                onPicked: name => Settings.ink = name
            }
        }
    }
}
