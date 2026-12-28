// SPDX-License-Identifier: GPL-3.0-or-later

import videous

// A menu entry that runs a named action and shows its key.
AppMenuItem {
    required property Actions actions
    required property string actionName

    text: actions.text(actionName)
    keys: actions.shortcutText(actionName)
    onTriggered: actions.trigger(actionName)
}
