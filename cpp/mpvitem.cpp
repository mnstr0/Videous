// SPDX-License-Identifier: GPL-3.0-or-later

#include "mpvitem.h"

#include <MpvController>

using namespace Qt::StringLiterals;

// The mpv values QML is told about (see "Properties" in mpv's manual).
static const QStringList OBSERVED{
    u"idle-active"_s,
    u"media-title"_s,
    u"time-pos"_s,
    u"duration"_s,
    u"pause"_s,
    u"eof-reached"_s,
    u"volume"_s,
    u"mute"_s,
    u"hwdec-current"_s,
    u"width"_s,
    u"height"_s,
    u"container-fps"_s,
    u"current-tracks/video/codec"_s,
    u"current-tracks/audio/codec"_s,
    u"vo-configured"_s,
};

MpvItem::MpvItem(QQuickItem *parent)
    : MpvAbstractItem(parent)
{
    connect(mpvController(), &MpvController::propertyChanged, this, [this](const QString &name, const QVariant &value) {
        if (name == "vo-configured"_L1) {
            // Without this redraw the last frame stays on screen after Stop.
            // (Haruna's MpvItem does the same.)
            if (!value.toBool()) {
                update();
            }
            return;
        }
        Q_EMIT mpvPropertyChanged(name, value);
    });
    connect(mpvController(), &MpvController::endFile, this, [this](const QString &reason) {
        if (reason == "error"_L1) {
            Q_EMIT playbackFailed();
        }
    });

    for (const QString &name : OBSERVED) {
        observeProperty(name, MPV_FORMAT_NODE);
    }

    // "libmpv" makes mpv draw inside our window instead of opening its own.
    setProperty(u"vo"_s, u"libmpv"_s);
    setProperty(u"hwdec"_s, u"nvdec"_s);
    // Stay on the last frame at the end instead of closing the file.
    setProperty(u"keep-open"_s, u"always"_s);
    setProperty(u"audio-client-name"_s, u"videous"_s);
}
