// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import QtQuick.Controls.Basic
import videous

// About → About Videous…, or a click on the app's name in the title bar.
TextPopup {
    id: root

    required property var backend

    title: "About Videous"
    width: Math.min(parent.width, 560)
    // The second half of a double-click on the app's name should not close it.
    closePolicy: openTimer.running ? Popup.CloseOnEscape : Popup.CloseOnEscape | Popup.CloseOnPressOutside
    onAboutToShow: openTimer.restart()

    Timer {
        id: openTimer

        interval: Qt.styleHints.mouseDoubleClickInterval
    }

    AboutText {
        backend: root.backend
    }
}
