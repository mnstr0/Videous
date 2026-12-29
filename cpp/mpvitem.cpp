// SPDX-License-Identifier: GPL-3.0-or-later

#include "mpvitem.h"

#include <MpvController>

#include <QEvent>
#include <QLocale>
#include <QQuickWindow>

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
    u"audio-params/samplerate"_s,
    u"audio-params/hr-channels"_s,
    u"audio-params/channel-count"_s,
    u"audio-params/format"_s,
    u"audio-out-params"_s,
    u"current-ao"_s,
    u"track-list"_s,
    u"sub-delay"_s,
    u"video-params/aspect"_s,
    u"speed"_s,
    u"vo-configured"_s,
};

// These mark mpv's answers to our commands.
static constexpr int SCREENSHOT_ID = 1;
static constexpr int SUBTITLE_ID = 2;
static constexpr int DECODER_ID = 3;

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

    connect(mpvController(), &MpvController::asyncReply, this, [this](const QVariant &data, const mpv_event &event) {
        if (event.reply_userdata == SCREENSHOT_ID) {
            const bool worked = event.error >= 0;
            Q_EMIT screenshotDone(worked ? data.toMap().value(u"filename"_s).toString() : QString());
        } else if (event.reply_userdata == SUBTITLE_ID) {
            Q_EMIT subtitleAdded(event.error >= 0);
        } else if (event.reply_userdata == DECODER_ID && event.error >= 0) {
            Q_EMIT mpvPropertyChanged(u"hwdec-current"_s, data);
        }
    });

    // Look at the window's events too (see eventFilter).
    connect(this, &QQuickItem::windowChanged, this, [this](QQuickWindow *window) {
        if (window) {
            window->installEventFilter(this);
        }
    });

    for (const QString &name : OBSERVED) {
        observeProperty(name, MPV_FORMAT_NODE);
    }

    // "libmpv" makes mpv draw inside our window instead of opening its own.
    setProperty(u"vo"_s, u"libmpv"_s);
    // Stay on the last frame at the end instead of closing the file.
    setProperty(u"keep-open"_s, u"always"_s);
    setProperty(u"audio-client-name"_s, u"videous"_s);
    // Without this, a file with only sound ends when its sound card is in use.
    setProperty(u"audio-fallback-to-null"_s, true);
}

bool MpvItem::isWindowHidden() const
{
    return m_windowHidden;
}

bool MpvItem::eventFilter(QObject *object, QEvent *event)
{
    if (event->type() == QEvent::Expose && object == window()) {
        const bool hidden = !window()->isExposed();
        if (hidden != m_windowHidden) {
            m_windowHidden = hidden;
            Q_EMIT windowHiddenChanged();
        }
    }
    return MpvAbstractItem::eventFilter(object, event);
}

void MpvItem::takeScreenshot()
{
    commandAsync({u"screenshot"_s}, SCREENSHOT_ID);
}

void MpvItem::addSubtitle(const QString &path)
{
    commandAsync({u"sub-add"_s, path, u"select"_s}, SUBTITLE_ID);
}

void MpvItem::askForDecoder()
{
    getPropertyAsync(u"hwdec-current"_s, DECODER_ID);
}

QString MpvItem::languageName(const QString &code) const
{
    // Files use codes such as "en", "eng" or "en-US".
    const auto language = QLocale::codeToLanguage(code.section(u'-', 0, 0));
    return language == QLocale::AnyLanguage ? code : QLocale::languageToString(language);
}
