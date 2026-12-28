// SPDX-License-Identifier: GPL-3.0-or-later

import videous

SettingsPage {
    id: root

    required property var backend

    title: "About"

    AboutText {
        backend: root.backend
    }
}
