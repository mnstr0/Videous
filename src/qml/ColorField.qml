// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import videous

// Common colors, and a box for any other one.
Row {
    id: root

    required property string value

    signal picked(string value)

    spacing: 8

    Swatches {
        anchors.verticalCenter: parent.verticalCenter
        colors: ["#ffffff", "#c0c0c0", "#ffff00", "#00ffff", "#00ff00", "#000000"]
        value: root.value
        onPicked: color => root.picked(color)
    }
    AppTextField {
        width: 84
        value: root.value
        font.family: Theme.monoFontFamily
        validator: RegularExpressionValidator { regularExpression: /#[0-9a-fA-F]{6}/ }
        onPicked: color => root.picked(color.toLowerCase())
    }
}
