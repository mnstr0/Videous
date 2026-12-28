// SPDX-FileCopyrightText: 2025 Muhammet Sadık Uğursoy <sadikugursoy@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later
// Follows Haruna (src/Playlist/PlaylistAdvancedSortWindow.qml).

import QtQuick
import QtQuick.Controls.Basic
import videous

// Sorting by several things, and grouping. Changes apply at once.
AppPopup {
    id: root

    title: "Sort and Group"
    width: Math.min(parent.width, 460)
    height: Math.min(parent.height, 520)

    // A list of rules, the most important first, and a button to add another.
    component RuleList: Column {
        id: rules

        required property string title
        required property string description
        required property bool forGroups
        required property var names

        signal picked(var names)

        readonly property var unused: Playlists.fieldNames(forGroups)
            .filter(name => !names.includes(name) && !names.includes("-" + name))

        // Calls `edit` with a copy of the list, then uses that.
        function change(edit: var) : void {
            const copy = Array.from(names)
            edit(copy)
            picked(copy)
        }

        width: parent.width
        spacing: 6

        AppText {
            text: rules.title
            font.weight: Font.DemiBold
        }
        AppText {
            width: parent.width
            wrapMode: Text.Wrap
            text: rules.description
            color: Theme.mutedText
            font.pixelSize: 12
        }
        Repeater {
            model: rules.names

            Rectangle {
                id: rule

                required property int index
                required property string modelData

                readonly property bool descending: modelData.startsWith("-")

                width: rules.width
                height: 32
                color: "transparent"
                border.color: Theme.border

                AppText {
                    anchors.verticalCenter: parent.verticalCenter
                    x: 10
                    text: rule.index + 1 + ". " + Playlists.fieldLabel(rule.modelData.replace("-", ""))
                }
                Row {
                    anchors {
                        verticalCenter: parent.verticalCenter
                        right: parent.right
                        rightMargin: 2
                    }

                    IconButton {
                        iconName: "chevron-down"
                        rotation: 180
                        enabled: rule.index > 0
                        tooltip: "More Important"
                        onClicked: rules.change(names => names.splice(rule.index - 1, 0, names.splice(rule.index, 1)[0]))
                    }
                    IconButton {
                        iconName: rule.descending ? "sort-descending" : "sort-ascending"
                        tooltip: rule.descending ? "Descending" : "Ascending"
                        onClicked: rules.change(names => {
                            names[rule.index] = rule.descending ? rule.modelData.substring(1) : "-" + rule.modelData
                        })
                    }
                    IconButton {
                        iconName: "close"
                        tooltip: "Remove"
                        onClicked: rules.change(names => names.splice(rule.index, 1))
                    }
                }
            }
        }
        AppDropdown {
            value: "Add…"
            enabled: rules.unused.length > 0
            options: rules.unused.map(name => ({ id: name, label: Playlists.fieldLabel(name) }))
            onPicked: name => rules.change(names => names.push(name))
        }
    }

    Flickable {
        anchors.fill: parent
        contentHeight: column.height
        boundsBehavior: Flickable.StopAtBounds
        clip: true
        ScrollBar.vertical: AppScrollBar {}

        Column {
            id: column

            width: parent.width - 16
            spacing: 24

            RuleList {
                title: "Sort by"
                description: "The first counts most. The next ones decide between files that are equal in it."
                forGroups: false
                names: Playlists.sortRules
                onPicked: names => Playlists.setOrder(names, Playlists.groupRules)
            }
            RuleList {
                title: "Group by"
                description: "Files with the same value stand together under a heading."
                forGroups: true
                names: Playlists.groupRules
                onPicked: names => Playlists.setOrder(Playlists.sortRules, names)
            }
        }
    }
}
