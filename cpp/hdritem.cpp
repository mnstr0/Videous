// SPDX-FileCopyrightText: 2023 George Florea Bănuș <georgefb899@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later
// HdrRenderer is adapted from MpvQt (src/mpvrenderer.cpp, LGPL-2.1-only OR
// LGPL-3.0-only), which can only draw with 8 bits per color.

#include "hdritem.h"

#include <MpvController>

#include <QGuiApplication>
#include <QLoggingCategory>
#include <QOpenGLContext>
#include <QOpenGLExtraFunctions>
#include <QOpenGLFramebufferObject>
#include <QQuickWindow>
#include <qpa/qplatformwindow_p.h>

#include <mpv/render_gl.h>
#include <wayland-client.h>

#include <algorithm>
#include <cmath>
#include <utility>

using namespace Qt::StringLiterals;

// Draws mpv's picture, on Qt's render thread. Normal video goes into the
// window, and HDR video to the HdrSurface below it.
class HdrRenderer final : public QQuickFramebufferObject::Renderer
{
public:
    ~HdrRenderer() override
    {
        if (m_mpv) {
            mpv_render_context_set_update_callback(m_mpv, nullptr, nullptr);
            mpv_render_context_free(m_mpv);
        }
        m_picture.reset();
        if (m_surface) {
            m_surface->releaseGraphics();
        }
    }

protected:
    QOpenGLFramebufferObject *createFramebufferObject(const QSize &size) override
    {
        if (!m_mpv) {
            createMpvContext();
        }
        return QQuickFramebufferObject::Renderer::createFramebufferObject(size);
    }

    // The only time when the main thread waits, so both can share values.
    void synchronize(QQuickFramebufferObject *framebufferItem) override
    {
        auto *item = static_cast<HdrItem *>(framebufferItem);
        m_item = item;
        m_handle = item->mpvController()->mpv();
        if (m_surface != item->m_surface) {
            if (m_surface) {
                m_surface->releaseGraphics();
            }
            m_surface = item->m_surface;
        }
        m_hdr = item->m_active;
        m_format = item->m_format;
        m_place = item->place();
        item->m_drawnPlace = m_place;
        if (m_mpv && !m_readySent) {
            m_readySent = true;
            Q_EMIT item->ready();
        }
    }

    void render() override
    {
        if (!m_mpv || !m_item) {
            return;
        }
        if (m_item->m_switching) {
            // Keep the last picture until mpv has the right colors. mpv still
            // has to hear that its picture was taken, or it would wait.
            int skip = 1;
            mpv_render_param params[]{{MPV_RENDER_PARAM_SKIP_RENDERING, &skip}, {MPV_RENDER_PARAM_INVALID, nullptr}};
            mpv_render_context_render(m_mpv, params);
            return;
        }
        if (m_hdr) {
            renderHdr();
            return;
        }
        if (m_surface) {
            m_surface->hide();
        }
        m_picture.reset();
        renderMpv(framebufferObject(), false, 0);
    }

private:
    void renderHdr()
    {
        auto *gl = QOpenGLContext::currentContext()->extraFunctions();
        if (!m_place.area.isEmpty()) {
            if (!m_picture || m_picture->size() != m_place.area.size()) {
                m_picture = std::make_unique<QOpenGLFramebufferObject>(m_place.area.size(), QOpenGLFramebufferObject::NoAttachment, GL_TEXTURE_2D, GL_RGB10_A2);
            }
            renderMpv(m_picture.get(), true, 10);
            const bool shown = m_surface->show({
                .texture = m_picture->texture(),
                .area = m_place.area,
                .pixelSize = m_place.pixelSize,
                .windowSize = m_place.windowSize,
                .format = m_format,
            });
            if (!shown) {
                QMetaObject::invokeMethod(m_item.data(), &HdrItem::giveUp, Qt::QueuedConnection);
            }
        }
        // Leave a hole in the window, for the picture below it.
        framebufferObject()->bind();
        gl->glDisable(GL_SCISSOR_TEST);
        gl->glColorMask(GL_TRUE, GL_TRUE, GL_TRUE, GL_TRUE);
        gl->glClearColor(0, 0, 0, 0);
        gl->glClear(GL_COLOR_BUFFER_BIT);
    }

    void renderMpv(QOpenGLFramebufferObject *target, bool upright, int depth)
    {
        mpv_opengl_fbo framebuffer{
            .fbo = static_cast<int>(target->handle()),
            .w = target->width(),
            .h = target->height(),
            .internal_format = static_cast<int>(target->format().internalTextureFormat()),
        };
        int flip = upright;
        // The bits per color that mpv smooths steps for. 0 means unknown.
        mpv_render_param params[]{
            {MPV_RENDER_PARAM_OPENGL_FBO, &framebuffer},
            {MPV_RENDER_PARAM_FLIP_Y, &flip},
            {MPV_RENDER_PARAM_DEPTH, &depth},
            {MPV_RENDER_PARAM_INVALID, nullptr},
        };
        const int result = mpv_render_context_render(m_mpv, params);
        if (result < 0) {
            qWarning() << "mpv could not draw:" << mpv_error_string(result);
        }
    }

    void createMpvContext()
    {
        mpv_opengl_init_params opengl{
            [](void *, const char *name) {
                return reinterpret_cast<void *>(QOpenGLContext::currentContext()->getProcAddress(name));
            },
            nullptr,
        };
        // Hardware decoding needs the connection to the desktop.
        mpv_render_param display{MPV_RENDER_PARAM_INVALID, nullptr};
        if (auto *x11 = qGuiApp->nativeInterface<QNativeInterface::QX11Application>()) {
            display = {MPV_RENDER_PARAM_X11_DISPLAY, x11->display()};
        } else if (auto *wayland = qGuiApp->nativeInterface<QNativeInterface::QWaylandApplication>()) {
            display = {MPV_RENDER_PARAM_WL_DISPLAY, wayland->display()};
        }
        mpv_render_param params[]{
            {MPV_RENDER_PARAM_API_TYPE, const_cast<char *>(MPV_RENDER_API_TYPE_OPENGL)},
            {MPV_RENDER_PARAM_OPENGL_INIT_PARAMS, &opengl},
            display,
            {MPV_RENDER_PARAM_INVALID, nullptr},
        };
        const int result = mpv_render_context_create(&m_mpv, m_handle, params);
        if (result < 0) {
            qCritical() << "mpv could not start drawing:" << mpv_error_string(result);
            m_mpv = nullptr;
            return;
        }
        // Called on one of mpv's threads when there is a new picture.
        mpv_render_context_set_update_callback(
            m_mpv,
            [](void *self) {
                if (HdrItem *item = static_cast<HdrRenderer *>(self)->m_item) {
                    QMetaObject::invokeMethod(item, &HdrItem::requestUpdateFromRenderer, Qt::QueuedConnection);
                }
            },
            this);
    }

    QPointer<HdrItem> m_item;
    mpv_handle *m_handle{nullptr};
    mpv_render_context *m_mpv{nullptr};
    bool m_readySent{false};

    bool m_hdr{false};
    HdrItem::Place m_place;
    std::shared_ptr<HdrFormat> m_format;
    std::shared_ptr<HdrSurface> m_surface;
    // What mpv draws HDR video into, with 10 bits per color.
    std::unique_ptr<QOpenGLFramebufferObject> m_picture;
};

// Marks mpv's answer to setTarget. MpvItem uses the numbers below it.
static constexpr int TARGET_ID = 100;

HdrItem::HdrItem(QQuickItem *parent)
    : MpvItem(parent)
{
    observeProperty(u"video-params"_s, MPV_FORMAT_NODE);
    connect(this, &MpvItem::mpvPropertyChanged, this, [this](const QString &name, const QVariant &value) {
        if (name == "video-params"_L1) {
            readVideo(value.toMap());
        } else if (name == "idle-active"_L1 && value.toBool()) {
            m_videoPeak = 0;
            decide();
        }
    });
    connect(mpvController(), &MpvController::asyncReply, this, [this](const QVariant &, const mpv_event &event) {
        if (event.reply_userdata == TARGET_ID) {
            finishTarget();
        }
    });
    connect(this, &QQuickItem::windowChanged, this, [this](QQuickWindow *window) {
        if (!window) {
            return;
        }
        // The item can move without being drawn again, for example when a
        // panel opens. The picture below the window then has to follow.
        connect(window, &QQuickWindow::afterAnimating, this, [this] {
            if (m_active && place() != m_drawnPlace) {
                update();
            }
            updateOpaqueRegion();
        });
    });
}

HdrItem::~HdrItem() = default;

QQuickFramebufferObject::Renderer *HdrItem::createRenderer() const
{
    return new HdrRenderer;
}

bool HdrItem::eventFilter(QObject *object, QEvent *event)
{
    // The first moment when the window surely exists for the desktop.
    if (event->type() == QEvent::Expose && object == window() && window()->isExposed()) {
        connectWindow();
    }
    return MpvItem::eventFilter(object, event);
}

void HdrItem::connectWindow()
{
    if (m_screen || !ColorManager::instance()) {
        return;
    }
    auto *native = window()->nativeInterface<QNativeInterface::Private::QWaylandWindow>();
    if (!native || !native->surface()) {
        return;
    }
    connect(native, &QNativeInterface::Private::QWaylandWindow::surfaceDestroyed, this, &HdrItem::disconnectWindow, Qt::UniqueConnection);
    m_screen = std::make_unique<ScreenBrightness>(native->surface());
    connect(m_screen.get(), &ScreenBrightness::peakChanged, this, [this] {
        Q_EMIT hdrScreenChanged();
        decide();
    });
}

void HdrItem::disconnectWindow()
{
    m_screen.reset();
    m_format.reset();
    m_surface.reset();
    m_opaqueSize = {};
    if (m_active) {
        m_active = false;
        Q_EMIT hdrActiveChanged();
    }
    Q_EMIT hdrScreenChanged();
    decide();
}

void HdrItem::readVideo(const QVariantMap &video)
{
    const QString curve = video.value(u"gamma"_s).toString();
    // Nothing is known for a moment between two files. Keep things as they are,
    // in case the next one is HDR too.
    if (curve.isEmpty()) {
        return;
    }
    if (curve == "pq"_L1 || curve == "hlg"_L1) {
        const double peak = video.value(u"max-luma"_s).toDouble();
        m_videoPeak = peak >= 1 ? int(std::ceil(peak)) : 10000;
    } else {
        m_videoPeak = 0;
    }
    decide();
}

void HdrItem::setHdrWanted(bool wanted)
{
    if (wanted != m_wanted) {
        m_wanted = wanted;
        m_broken = false;
        Q_EMIT hdrWantedChanged();
        decide();
    }
}

bool HdrItem::hasHdrScreen() const
{
    return m_screen && m_screen->peak() > 0;
}

bool HdrItem::isHdrActive() const
{
    return m_active;
}

void HdrItem::decide()
{
    if (!m_wanted || m_broken || m_videoPeak == 0 || !hasHdrScreen()) {
        m_nextFormat.reset();
        if (m_target) {
            setTarget(nullptr);
        }
        return;
    }
    // mpv darkens what is too bright for the screen. The desktop could do that
    // as well, but mpv looks at the actual picture and does it better.
    const int peak = std::min(m_videoPeak, m_screen->peak());
    const auto &current = m_nextFormat ? m_nextFormat : m_target;
    if (current && current->peak() == peak) {
        return;
    }
    m_nextFormat = std::shared_ptr<HdrFormat>(new HdrFormat(peak), [](HdrFormat *format) {
        format->deleteLater();
    });
    connect(m_nextFormat.get(), &HdrFormat::ready, this, [this, format = m_nextFormat.get()] {
        if (format == m_nextFormat.get()) {
            setTarget(std::exchange(m_nextFormat, nullptr));
        }
    });
    connect(m_nextFormat.get(), &HdrFormat::failed, this, &HdrItem::giveUp);
}

void HdrItem::setTarget(const std::shared_ptr<HdrFormat> &format)
{
    m_target = format;
    m_switching = true;
    ++m_awaitedAnswers;
    // Waiting here for mpv would hold up the video, as mpv waits for us to draw.
    const QString automatic = u"auto"_s;
    setPropertyAsync(u"target-trc"_s, format ? u"pq"_s : automatic);
    setPropertyAsync(u"target-prim"_s, format ? u"bt.2020"_s : automatic);
    setPropertyAsync(u"target-peak"_s, format ? QVariant(format->peak()) : automatic, TARGET_ID);
}

void HdrItem::finishTarget()
{
    if (--m_awaitedAnswers > 0) {
        return;
    }
    m_format = m_target;
    if (m_format && !m_surface) {
        auto *native = window()->nativeInterface<QNativeInterface::Private::QWaylandWindow>();
        m_surface = std::make_shared<HdrSurface>(native->surface());
    }
    m_switching = false;
    if (m_active != bool(m_format)) {
        m_active = bool(m_format);
        Q_EMIT hdrActiveChanged();
    }
    update();
}

void HdrItem::giveUp()
{
    qWarning() << "HDR does not work here. Showing normal colors.";
    m_broken = true;
    decide();
}

HdrItem::Place HdrItem::place() const
{
    if (!window()) {
        return {};
    }
    const qreal scale = window()->effectiveDevicePixelRatio();
    const QRectF rect = mapRectToScene(boundingRect());
    const QPoint topLeft(qRound(rect.left() * scale), qRound(rect.top() * scale));
    const QPoint end(qRound(rect.right() * scale), qRound(rect.bottom() * scale));
    return {
        .area = QRect(topLeft, QSize(end.x() - topLeft.x(), end.y() - topLeft.y())),
        .pixelSize = window()->size() * scale,
        .windowSize = window()->size(),
    };
}

// The window can be see-through (see register.cpp), but only is while it shows
// HDR. Telling the desktop so saves it from drawing what is behind the window.
void HdrItem::updateOpaqueRegion()
{
    if (!m_screen) {
        return;
    }
    const QSize size = m_active ? QSize(0, 0) : window()->size();
    if (size == m_opaqueSize) {
        return;
    }
    m_opaqueSize = size;
    auto *native = window()->nativeInterface<QNativeInterface::Private::QWaylandWindow>();
    wl_region *region = wl_compositor_create_region(ColorManager::instance()->compositor);
    wl_region_add(region, 0, 0, size.width(), size.height());
    wl_surface_set_opaque_region(native->surface(), region);
    wl_region_destroy(region);
}
