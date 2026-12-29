// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import videous

SettingsPage {
    id: root

    required property Actions actions
    required property MpvVideo video

    title: "Playback"

    SettingsGroup {
        title: "Decoding"

        SettingsRow {
            title: "Hardware decoding"
            description: "Lets the graphics card do the work. The status bar shows what is in use. "
                         + "Try \"Compatible\" if the picture looks wrong."

            AppDropdown {
                options: [
                    { id: "auto-safe", label: "Automatic" },
                    { id: "auto-copy", label: "Compatible" },
                    { id: "vaapi", label: "AMD, Intel (VA-API)" },
                    { id: "nvdec", label: "NVIDIA (NVDEC)" },
                    { id: "vdpau", label: "Older NVIDIA (VDPAU)" },
                    { id: "no", label: "Off (processor)" }
                ]
                value: Settings.hardwareDecoding
                onPicked: id => Settings.hardwareDecoding = id
            }
        }
    }

    SettingsGroup {
        title: "Picture"

        SettingsRow {
            title: "HDR"
            description: "Shows HDR videos with their full brightness and colors. "
                         + (root.video.hdrScreen ? "Otherwise they are converted to normal colors."
                            : "This screen is not in HDR mode, so they are converted to normal colors.")

            AppSwitch {
                on: Settings.hdr
                onFlipped: on => Settings.hdr = on
            }
        }
    }

    SettingsGroup {
        title: "Jumping"

        SettingsRow {
            title: "Small step"
            description: root.actions.shortcutPair("seekBackwardSmall", "seekForwardSmall")

            AppNumber {
                value: Settings.smallStep
                from: 1
                to: 600
                unit: " s"
                onPicked: value => Settings.smallStep = value
            }
        }
        SettingsRow {
            title: "Medium step"
            description: root.actions.shortcutPair("seekBackwardMedium", "seekForwardMedium")

            AppNumber {
                value: Settings.mediumStep
                from: 1
                to: 600
                unit: " s"
                onPicked: value => Settings.mediumStep = value
            }
        }
        SettingsRow {
            title: "Big step"
            description: root.actions.shortcutPair("seekBackwardBig", "seekForwardBig")

            AppNumber {
                value: Settings.bigStep
                from: 1
                to: 600
                step: 5
                unit: " s"
                onPicked: value => Settings.bigStep = value
            }
        }
    }

    SettingsGroup {
        title: "Seek bar"

        SettingsRow {
            title: "Preview pictures"
            description: "Shows what the video looks like at the time under the mouse."

            AppSwitch {
                on: Settings.showPreview
                onFlipped: on => Settings.showPreview = on
            }
        }
        SettingsRow {
            title: "Picture width"

            AppNumber {
                value: Settings.previewWidth
                from: 100
                to: 600
                step: 20
                unit: " px"
                onPicked: value => Settings.previewWidth = value
            }
        }
    }

    SettingsGroup {
        title: "Files"

        SettingsRow {
            title: "Continue where you stopped"
            description: "Opens a file at the time you left it."

            AppSwitch {
                on: Settings.resumePosition
                onFlipped: on => Settings.resumePosition = on
            }
        }
        SettingsRow {
            title: "Pause while the window is hidden"
            description: "Such as when it is minimized."

            AppSwitch {
                on: Settings.pauseWhenHidden
                onFlipped: on => Settings.pauseWhenHidden = on
            }
        }
    }
}
