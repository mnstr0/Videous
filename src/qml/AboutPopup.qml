// SPDX-License-Identifier: GPL-3.0-or-later

import videous

// About → About Videous…
TextPopup {
    id: root

    required property var backend

    title: "About Videous"
    width: Math.min(parent.width, 560)

    AboutText {
        backend: root.backend
    }
}
