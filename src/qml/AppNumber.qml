// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import QtQuick.Layouts
import videous

// A number with − and + buttons. A/D and the arrow keys change it too.
FocusScope {
    id: root

    required property real value
    property real from: 0
    property real to: 100
    property real step: 1
    // Written after the number, such as " s".
    property string unit: ""

    signal picked(real value)

    // The settings popup calls this for the keys: 1 for more, -1 for less.
    function change(direction: int) : void {
        const next = Math.max(from, Math.min(to, value + direction * step))
        if (next !== value) {
            picked(next)
        }
    }

    implicitWidth: row.implicitWidth
    implicitHeight: row.implicitHeight
    activeFocusOnTab: true

    RowLayout {
        id: row

        spacing: 4

        AppButton {
            text: "−"
            focusPolicy: Qt.NoFocus
            autoRepeat: true
            enabled: root.value > root.from
            onClicked: root.change(-1)
        }
        AppText {
            Layout.minimumWidth: 56
            horizontalAlignment: Text.AlignHCenter
            text: root.value + root.unit
            font.family: Theme.monoFontFamily
            font.pixelSize: 13
        }
        AppButton {
            text: "+"
            focusPolicy: Qt.NoFocus
            autoRepeat: true
            enabled: root.value < root.to
            onClicked: root.change(1)
        }
    }
}
