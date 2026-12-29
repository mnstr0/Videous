// SPDX-License-Identifier: GPL-3.0-or-later

#pragma once

#include "colormanager.h"
#include "hdrsurface.h"
#include "mpvitem.h"

#include <QPointer>
#include <QSize>

#include <atomic>
#include <memory>

// The video area of the main window. It can show HDR video in full brightness
// on a screen that is in HDR mode. In all other cases it draws like MpvItem,
// and mpv converts HDR video to normal colors.
//
// There can be HDR only on Wayland, and only if the desktop knows the
// color-management protocol (see ColorManager).
class HdrItem : public MpvItem
{
    Q_OBJECT
    // Whether the user wants HDR.
    Q_PROPERTY(bool hdrWanted MEMBER m_wanted WRITE setHdrWanted NOTIFY hdrWantedChanged)
    // Whether the window is on a screen that can show it now.
    Q_PROPERTY(bool hdrScreen READ hasHdrScreen NOTIFY hdrScreenChanged)
    // Whether the video is shown in HDR. The window has to be see-through at
    // the video then, which is drawn below it.
    Q_PROPERTY(bool hdrActive READ isHdrActive NOTIFY hdrActiveChanged)

public:
    explicit HdrItem(QQuickItem *parent = nullptr);
    ~HdrItem() override;

    Renderer *createRenderer() const override;
    bool eventFilter(QObject *object, QEvent *event) override;

    void setHdrWanted(bool wanted);
    bool hasHdrScreen() const;
    bool isHdrActive() const;

Q_SIGNALS:
    void hdrWantedChanged();
    void hdrScreenChanged();
    void hdrActiveChanged();

private:
    friend class HdrRenderer;

    // The video's place in the window, in pixels.
    struct Place {
        QRect area;
        QSize pixelSize;
        QSize windowSize;
        bool operator==(const Place &) const = default;
    };
    Place place() const;

    void connectWindow();
    void disconnectWindow();
    void readVideo(const QVariantMap &video);
    // Switches HDR on or off if something it depends on has changed.
    void decide();
    // Tells mpv to draw in this format, or in normal colors if it is null.
    // finishTarget() runs once mpv does.
    void setTarget(const std::shared_ptr<HdrFormat> &format);
    void finishTarget();
    void updateOpaqueRegion();
    void giveUp();

    bool m_wanted{true};
    bool m_active{false};
    // Set after an error, so that it isn't tried again and again.
    bool m_broken{false};
    // The brightest the open video gets, in nits. Is 0 if it isn't HDR.
    int m_videoPeak{0};
    // mpv is changing from normal colors to HDR or back, and a picture drawn
    // now could have the wrong ones.
    std::atomic<bool> m_switching{false};
    int m_awaitedAnswers{0};

    std::unique_ptr<ScreenBrightness> m_screen;
    // The format in use, the one mpv was last told to use, and the one the
    // desktop is still checking.
    std::shared_ptr<HdrFormat> m_format;
    std::shared_ptr<HdrFormat> m_target;
    std::shared_ptr<HdrFormat> m_nextFormat;
    std::shared_ptr<HdrSurface> m_surface;
    Place m_drawnPlace;
    QSize m_opaqueSize;
};
