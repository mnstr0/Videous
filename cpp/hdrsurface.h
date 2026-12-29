// SPDX-License-Identifier: GPL-3.0-or-later

#pragma once

#include "colormanager.h"

#include <QRect>
#include <QSize>

#include <EGL/egl.h>

#include <memory>

struct wl_egl_window;
struct wl_subsurface;
struct wp_color_management_surface_v1;
struct wp_viewport;

// A second picture right below the window, for HDR video. The desktop treats it
// as HDR while the window itself keeps its normal colors. The window has to be
// see-through where the video is. (VLC layers its window the same way, see its
// modules/gui/qt/maininterface/compositor_wayland_module.c.)
//
// It always covers the whole window, so that its pixels and those of the window
// line up at any display scale. What it shows changes at the same moment as
// the window's own content, which keeps both together during resizing.
class HdrSurface
{
public:
    // On the main thread, with the window's surface.
    explicit HdrSurface(wl_surface *window);
    ~HdrSurface();
    HdrSurface(const HdrSurface &) = delete;
    HdrSurface &operator=(const HdrSurface &) = delete;

    struct Frame {
        // An OpenGL texture of the current context, upright and as large as `area`.
        unsigned int texture{0};
        // Where the video is, in pixels from the window's top left corner.
        QRect area;
        QSize pixelSize;
        // The window's size in the desktop's units.
        QSize windowSize;
        std::shared_ptr<HdrFormat> format;
    };

    // The rest is for Qt's render thread, with its OpenGL context active.
    // Changes appear together with the window's next frame.

    // Returns whether it worked.
    bool show(const Frame &frame);
    void hide();
    void releaseGraphics();

private:
    bool createGraphics();
    bool createEglSurface(const QSize &size);
    void destroyEglSurface();

    wl_surface *m_surface;
    wl_subsurface *m_subsurface;
    wp_viewport *m_viewport;
    wp_color_management_surface_v1 *m_colors;
    std::shared_ptr<HdrFormat> m_format;
    QSize m_windowSize;

    EGLDisplay m_display{EGL_NO_DISPLAY};
    EGLConfig m_config{nullptr};
    EGLContext m_context{EGL_NO_CONTEXT};
    EGLSurface m_eglSurface{EGL_NO_SURFACE};
    wl_egl_window *m_eglWindow{nullptr};
    QSize m_pixelSize;
    unsigned int m_framebuffer{0};
};
