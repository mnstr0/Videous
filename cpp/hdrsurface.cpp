// SPDX-License-Identifier: GPL-3.0-or-later

#include "hdrsurface.h"

#include "color-management-v1.h"
#include "viewporter.h"

#include <QOpenGLContext>
#include <QOpenGLExtraFunctions>

#include <EGL/eglext.h>
#include <wayland-client.h>
#include <wayland-egl.h>

#include <vector>

HdrSurface::HdrSurface(wl_surface *window)
{
    const ColorManager *desktop = ColorManager::instance();
    m_surface = wl_compositor_create_surface(desktop->compositor);
    m_subsurface = wl_subcompositor_get_subsurface(desktop->subcompositor, m_surface, window);
    wl_subsurface_place_below(m_subsurface, window);
    m_viewport = wp_viewporter_get_viewport(desktop->viewporter, m_surface);
    m_colors = wp_color_manager_v1_get_surface(desktop->manager, m_surface);

    // The mouse belongs to the window above.
    wl_region *nothing = wl_compositor_create_region(desktop->compositor);
    wl_surface_set_input_region(m_surface, nothing);
    wl_region_destroy(nothing);
}

HdrSurface::~HdrSurface()
{
    wp_color_management_surface_v1_destroy(m_colors);
    wp_viewport_destroy(m_viewport);
    wl_subsurface_destroy(m_subsurface);
    wl_surface_destroy(m_surface);
}

namespace
{
// Puts Qt's OpenGL context back in place at the end of a function.
class ContextKeeper
{
public:
    ContextKeeper()
        : m_api(eglQueryAPI())
        , m_display(eglGetCurrentDisplay())
        , m_context(eglGetCurrentContext())
        , m_draw(eglGetCurrentSurface(EGL_DRAW))
        , m_read(eglGetCurrentSurface(EGL_READ))
    {
    }
    ~ContextKeeper()
    {
        eglBindAPI(m_api);
        eglMakeCurrent(m_display, m_draw, m_read, m_context);
    }
    Q_DISABLE_COPY_MOVE(ContextKeeper)

private:
    EGLenum m_api;
    EGLDisplay m_display;
    EGLContext m_context;
    EGLSurface m_draw;
    EGLSurface m_read;
};
}

// Finds a kind of drawing surface with enough steps between dark and bright. The
// usual 8 bits per color would show edges in smooth areas.
static EGLConfig findConfig(EGLDisplay display, bool openGles)
{
    struct Kind {
        EGLint bits;
        EGLint numbers;
    };
    // NVIDIA's driver has no 10 bits on Wayland, but it does have 16.
    for (const Kind kind : {Kind{10, EGL_COLOR_COMPONENT_TYPE_FIXED_EXT}, Kind{16, EGL_COLOR_COMPONENT_TYPE_FLOAT_EXT}}) {
        std::vector<EGLint> wanted{
            EGL_SURFACE_TYPE, EGL_WINDOW_BIT,
            EGL_RENDERABLE_TYPE, openGles ? EGL_OPENGL_ES3_BIT : EGL_OPENGL_BIT,
            EGL_RED_SIZE, kind.bits,
            EGL_GREEN_SIZE, kind.bits,
            EGL_BLUE_SIZE, kind.bits,
        };
        // Older drivers don't know this word, and have no such surfaces.
        if (kind.numbers == EGL_COLOR_COMPONENT_TYPE_FLOAT_EXT) {
            wanted.insert(wanted.end(), {EGL_COLOR_COMPONENT_TYPE_EXT, kind.numbers});
        }
        wanted.push_back(EGL_NONE);

        EGLint count = 0;
        if (!eglChooseConfig(display, wanted.data(), nullptr, 0, &count) || count == 0) {
            continue;
        }
        std::vector<EGLConfig> configs(count);
        eglChooseConfig(display, wanted.data(), configs.data(), count, &count);
        for (EGLConfig config : configs) {
            // EGL also returns surfaces with more bits than asked for.
            EGLint red = 0;
            eglGetConfigAttrib(display, config, EGL_RED_SIZE, &red);
            if (red == kind.bits) {
                return config;
            }
        }
    }
    return nullptr;
}

bool HdrSurface::createGraphics()
{
    if (m_context != EGL_NO_CONTEXT) {
        return true;
    }
    auto *qtContext = QOpenGLContext::currentContext();
    auto *egl = qtContext->nativeInterface<QNativeInterface::QEGLContext>();
    if (!egl) {
        return false;
    }
    m_display = egl->display();

    m_config = findConfig(m_display, qtContext->isOpenGLES());
    if (!m_config) {
        return false;
    }

    // Qt's own context only fits surfaces with the window's 8 bits. This one
    // shares its textures.
    const EGLint version[]{EGL_CONTEXT_MAJOR_VERSION, 3, EGL_NONE};
    const ContextKeeper keeper;
    eglBindAPI(qtContext->isOpenGLES() ? EGL_OPENGL_ES_API : EGL_OPENGL_API);
    m_context = eglCreateContext(m_display, m_config, egl->nativeContext(), version);
    return m_context != EGL_NO_CONTEXT;
}

bool HdrSurface::createEglSurface(const QSize &size)
{
    m_eglWindow = wl_egl_window_create(m_surface, size.width(), size.height());
    m_eglSurface = eglCreateWindowSurface(m_display, m_config, reinterpret_cast<EGLNativeWindowType>(m_eglWindow), nullptr);
    m_pixelSize = size;
    return m_eglSurface != EGL_NO_SURFACE;
}

void HdrSurface::destroyEglSurface()
{
    if (m_eglSurface != EGL_NO_SURFACE) {
        eglDestroySurface(m_display, m_eglSurface);
        m_eglSurface = EGL_NO_SURFACE;
    }
    if (m_eglWindow) {
        wl_egl_window_destroy(m_eglWindow);
        m_eglWindow = nullptr;
    }
}

bool HdrSurface::show(const Frame &frame)
{
    if (!createGraphics()) {
        return false;
    }
    auto *gl = QOpenGLContext::currentContext()->extraFunctions();
    // Lets the other context wait until the texture is complete.
    GLsync drawn = gl->glFenceSync(GL_SYNC_GPU_COMMANDS_COMPLETE, 0);
    gl->glFlush();

    const ContextKeeper keeper;
    if (m_eglSurface == EGL_NO_SURFACE) {
        if (!createEglSurface(frame.pixelSize)) {
            return false;
        }
    } else if (m_pixelSize != frame.pixelSize) {
        wl_egl_window_resize(m_eglWindow, frame.pixelSize.width(), frame.pixelSize.height(), 0, 0);
        m_pixelSize = frame.pixelSize;
    }
    if (!eglMakeCurrent(m_display, m_eglSurface, m_eglSurface, m_context)) {
        return false;
    }
    // Never wait for the screen here. The window's own frame already does.
    eglSwapInterval(m_display, 0);

    // Qt's functions work in this context too, as both share one driver.
    gl->glWaitSync(drawn, 0, GL_TIMEOUT_IGNORED);
    gl->glDeleteSync(drawn);
    gl->glBindFramebuffer(GL_DRAW_FRAMEBUFFER, 0);
    gl->glClearColor(0, 0, 0, 1);
    gl->glClear(GL_COLOR_BUFFER_BIT);
    if (m_framebuffer == 0) {
        gl->glGenFramebuffers(1, &m_framebuffer);
    }
    gl->glBindFramebuffer(GL_READ_FRAMEBUFFER, m_framebuffer);
    gl->glFramebufferTexture2D(GL_READ_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_TEXTURE_2D, frame.texture, 0);
    // OpenGL counts from the bottom.
    const int left = frame.area.x();
    const int bottom = frame.pixelSize.height() - frame.area.y() - frame.area.height();
    gl->glBlitFramebuffer(0, 0, frame.area.width(), frame.area.height(),
                          left, bottom, left + frame.area.width(), bottom + frame.area.height(),
                          GL_COLOR_BUFFER_BIT, GL_NEAREST);
    gl->glFramebufferTexture2D(GL_READ_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_TEXTURE_2D, 0, 0);

    if (m_windowSize != frame.windowSize) {
        m_windowSize = frame.windowSize;
        wp_viewport_set_destination(m_viewport, m_windowSize.width(), m_windowSize.height());
        wl_region *everything = wl_compositor_create_region(ColorManager::instance()->compositor);
        wl_region_add(everything, 0, 0, m_windowSize.width(), m_windowSize.height());
        wl_surface_set_opaque_region(m_surface, everything);
        wl_region_destroy(everything);
    }
    if (m_format != frame.format) {
        m_format = frame.format;
        wp_color_management_surface_v1_set_image_description(m_colors, m_format->description(), WP_COLOR_MANAGER_V1_RENDER_INTENT_PERCEPTUAL);
    }
    return eglSwapBuffers(m_display, m_eglSurface);
}

void HdrSurface::hide()
{
    if (m_eglSurface == EGL_NO_SURFACE) {
        return;
    }
    destroyEglSurface();
    wl_surface_attach(m_surface, nullptr, 0, 0);
    wl_surface_commit(m_surface);
}

void HdrSurface::releaseGraphics()
{
    destroyEglSurface();
    if (m_context != EGL_NO_CONTEXT) {
        // Also deletes the framebuffer, which belongs to this context.
        eglDestroyContext(m_display, m_context);
        m_context = EGL_NO_CONTEXT;
        m_framebuffer = 0;
    }
}
