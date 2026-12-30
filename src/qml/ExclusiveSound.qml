// SPDX-License-Identifier: GPL-3.0-or-later

import QtQuick
import videous
import videous.native

// Exclusive output: mpv plays straight to a sound card while a file is open,
// and PipeWire gets the card back afterwards.
//
// A card can only be open once. So before it changes hands, mpv has to be off
// the old output, and "current-ao" says when it is. In between, mpv plays to its
// "null" output, which is silent, so that nothing comes out of other speakers.
Item {
    id: root

    // The MpvVideo this belongs to. Not named as its type, because the two files
    // would then need each other, which Qt 6.10 refuses to load.
    required property Item video

    // mpv's "current-ao": "alsa", "pipewire", "null", or empty for none.
    property string output: ""
    // Counts mpv's changes of the format, to look at the card again.
    property int formatChanges: 0

    // A file is about to be opened.
    property bool opening: false
    // The card didn't work, so this file plays through PipeWire.
    property bool refused: false
    // The mpv device last asked for.
    property string device: "auto"
    // The card we have, or empty.
    property string held: ""

    readonly property string choice: Settings.exclusive ? Settings.soundCard || SoundCards.suggested() : ""
    readonly property string wanted: !refused && (video.hasFile || opening) ? choice : ""

    // Whether the volume bar moves the card's own volume control.
    property bool ownsVolume: false
    property real level: 100
    // What mpv adds to that.
    property real softwareLevel: 100
    // The last level of each card, until the app is closed.
    property var levels: ({})

    readonly property bool active: held !== "" && output === "alsa"
    // How the sound reaches the card (see `quality` in src/sound_card.rs).
    readonly property var quality: {
        formatChanges
        return active ? SoundCards.quality(held, video.audioCodec, video.sampleFormat, video.channelCount,
                                           video.sampleRate, ownsVolume ? softwareLevel : video.volume, video.speed) : []
    }

    // These wait until QML is done with the change, because they cause others.
    onChoiceChanged: Qt.callLater(choose)
    onWantedChanged: Qt.callLater(step)
    onOutputChanged: Qt.callLater(step)

    Connections {
        target: root.video

        function onHasFileChanged() : void {
            root.opening = false
        }
        function onPlaybackFailed() : void {
            root.opening = false
        }
    }

    function choose() : void {
        refused = false
        if (choice !== "") {
            // Remember it. Otherwise the sound could move to other speakers when
            // this card is unplugged.
            Settings.soundCard = choice
        }
    }

    // Call this right before mpv gets a new file, so that it starts on the card.
    function prepare() : void {
        refused = false
        opening = !video.hasFile
        step()
    }

    // Does what is next on the way to the wanted card.
    function step() : void {
        if (held === wanted) {
            if (held !== "") {
                setDevice(SoundCards.mpvDevice(held))
            } else if (device !== "auto") {
                returnTimer.restart()
            }
            return
        }
        const problem = wanted !== "" ? SoundCards.problem(wanted) : ""
        if (problem !== "") {
            refuse(problem)
        } else if (output !== "" && output !== "null") {
            // Goes on once "current-ao" has changed.
            setDevice("null")
        } else {
            letGo()
            if (wanted !== "") {
                take(wanted)
            } else {
                returnTimer.restart()
            }
        }
    }

    function setDevice(name: string) : void {
        if (device !== name) {
            device = name
            video.setProperty("audio-device", name)
        }
    }

    function take(card: string) : void {
        const problem = reservation.take(SoundCards.index(card), SoundCards.name(card)) || SoundCards.waitUntilClosed(card)
        if (problem !== "") {
            reservation.giveBack()
            refuse(problem)
            return
        }
        returnTimer.stop()
        held = card
        if (SoundCards.openVolume(card)) {
            // Start as loud as it was, because a card's full volume can be very loud.
            setLevel(levels[card] ?? Math.floor(SoundCards.volume() * Settings.volume / 100))
            ownsVolume = true
        }
        setDevice(SoundCards.mpvDevice(card))
    }

    function letGo() : void {
        if (held !== "") {
            ownsVolume = false
            SoundCards.closeVolume()
            reservation.giveBack()
            held = ""
        }
    }

    // Plays this file through PipeWire instead.
    function refuse(problem: string) : void {
        video.message(problem + ". Playing without exclusive output.")
        refused = true
    }

    function setLevel(percent: real) : void {
        level = percent
        levels[held] = percent
        softwareLevel = SoundCards.setVolume(percent)
    }

    // The card's old volume may be louder, so it must be silent before that.
    function close() : void {
        if (held !== "") {
            video.commandBlocking(["stop"])
            SoundCards.waitUntilClosed(held)
            letGo()
        }
    }

    CardReservation {
        id: reservation
    }

    // PipeWire needs a moment to find the card again. Without waiting for it, the
    // sound would come out of other speakers first.
    Timer {
        id: returnTimer

        interval: 500
        onTriggered: root.setDevice("auto")
    }

    // The card may refuse the sound, or be unplugged. mpv is silent then.
    Timer {
        interval: 1500
        running: root.held !== "" && root.held === root.wanted && root.output !== "alsa"
                 && root.video.hasFile && root.video.audioTrack > 0 && !root.video.atEnd
        onTriggered: root.refuse(SoundCards.name(root.held) + " could not be used")
    }
}
