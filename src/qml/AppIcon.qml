// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Controls.impl
import videous

// One of our icons, drawn in the text color.
IconImage {
    property string icon: ""
    property int size: 14

    width: size
    height: size
    sourceSize: Qt.size(size, size)
    source: icon === "" ? "" : Theme.iconFolder + icon + ".svg"
    color: Theme.text
}
