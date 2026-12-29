// SPDX-License-Identifier: GPL-3.0-or-later

#include "colormanager.h"

#include "color-management-v1.h"
#include "viewporter.h"

#include <QGuiApplication>

#include <wayland-client.h>

#include <algorithm>
#include <cmath>
#include <cstring>
#include <unistd.h>

// The brightness of white in normal windows, on the scale of HDR video (ITU-R
// BT.2408). mpv and the Wayland protocol use the same number.
static constexpr double REFERENCE_WHITE = 203;
static constexpr double PQ_MAXIMUM = 10000;

// Wayland answers through tables of functions. Those we have no use for:
template<typename... Arguments>
static void ignore(Arguments...)
{
}

static const wp_color_manager_v1_listener MANAGER_EVENTS{
    .supported_intent = ignore,
    .supported_feature =
        [](void *data, wp_color_manager_v1 *, uint32_t feature) {
            auto *manager = static_cast<ColorManager *>(data);
            manager->parametric |= feature == WP_COLOR_MANAGER_V1_FEATURE_PARAMETRIC;
            manager->mastering |= feature == WP_COLOR_MANAGER_V1_FEATURE_SET_MASTERING_DISPLAY_PRIMARIES;
        },
    .supported_tf_named =
        [](void *data, wp_color_manager_v1 *, uint32_t curve) {
            static_cast<ColorManager *>(data)->pq |= curve == WP_COLOR_MANAGER_V1_TRANSFER_FUNCTION_ST2084_PQ;
        },
    .supported_primaries_named =
        [](void *data, wp_color_manager_v1 *, uint32_t primaries) {
            static_cast<ColorManager *>(data)->bt2020 |= primaries == WP_COLOR_MANAGER_V1_PRIMARIES_BT2020;
        },
    .done = ignore,
};

template<typename T>
static void bind(wl_registry *registry, uint32_t id, const char *name, const wl_interface &wanted, T *&target, uint32_t version)
{
    if (!target && std::strcmp(name, wanted.name) == 0) {
        target = static_cast<T *>(wl_registry_bind(registry, id, &wanted, version));
    }
}

static const wl_registry_listener REGISTRY_EVENTS{
    .global =
        [](void *data, wl_registry *registry, uint32_t id, const char *name, uint32_t) {
            auto *manager = static_cast<ColorManager *>(data);
            bind(registry, id, name, wl_compositor_interface, manager->compositor, 1);
            bind(registry, id, name, wl_subcompositor_interface, manager->subcompositor, 1);
            bind(registry, id, name, wp_viewporter_interface, manager->viewporter, 1);
            const bool known = manager->manager;
            bind(registry, id, name, wp_color_manager_v1_interface, manager->manager, 1);
            if (!known && manager->manager) {
                wp_color_manager_v1_add_listener(manager->manager, &MANAGER_EVENTS, manager);
            }
        },
    .global_remove = ignore,
};

// Asks the desktop what it offers, and waits for the answer.
static ColorManager findColorManager()
{
    ColorManager found;
    auto *app = qGuiApp->nativeInterface<QNativeInterface::QWaylandApplication>();
    if (!app) {
        return found;
    }
    // With a queue of its own, waiting here doesn't run any of Qt's events.
    wl_display *display = app->display();
    wl_event_queue *queue = wl_display_create_queue(display);
    auto *wrapper = static_cast<wl_display *>(wl_proxy_create_wrapper(display));
    wl_proxy_set_queue(reinterpret_cast<wl_proxy *>(wrapper), queue);
    wl_registry *registry = wl_display_get_registry(wrapper);
    wl_proxy_wrapper_destroy(wrapper);
    wl_registry_add_listener(registry, &REGISTRY_EVENTS, &found);
    // The first answer names the parts, the second describes the color manager.
    wl_display_roundtrip_queue(display, queue);
    wl_display_roundtrip_queue(display, queue);
    wl_registry_destroy(registry);

    // From here on, answers arrive on the main thread like Qt's own.
    for (void *part : {static_cast<void *>(found.compositor), static_cast<void *>(found.subcompositor), static_cast<void *>(found.viewporter),
                       static_cast<void *>(found.manager)}) {
        if (part) {
            wl_proxy_set_queue(static_cast<wl_proxy *>(part), nullptr);
        }
    }
    wl_event_queue_destroy(queue);
    return found;
}

const ColorManager *ColorManager::instance()
{
    static const ColorManager found = findColorManager();
    const bool complete = found.compositor && found.subcompositor && found.viewporter && found.manager && found.parametric && found.pq && found.bt2020;
    return complete ? &found : nullptr;
}

static const wp_image_description_v1_listener FORMAT_EVENTS{
    .failed =
        [](void *data, wp_image_description_v1 *, uint32_t, const char *) {
            Q_EMIT static_cast<HdrFormat *>(data)->failed();
        },
    .ready =
        [](void *data, wp_image_description_v1 *, uint32_t) {
            Q_EMIT static_cast<HdrFormat *>(data)->ready();
        },
};

HdrFormat::HdrFormat(int peak)
    : m_peak(peak)
{
    const ColorManager *colors = ColorManager::instance();
    auto *creator = wp_color_manager_v1_create_parametric_creator(colors->manager);
    wp_image_description_creator_params_v1_set_tf_named(creator, WP_COLOR_MANAGER_V1_TRANSFER_FUNCTION_ST2084_PQ);
    wp_image_description_creator_params_v1_set_primaries_named(creator, WP_COLOR_MANAGER_V1_PRIMARIES_BT2020);
    if (colors->mastering) {
        // Without this the desktop would expect up to 10000 nits, and darken
        // the picture to make room for them.
        wp_image_description_creator_params_v1_set_mastering_luminance(creator, 0, peak);
    }
    m_description = wp_image_description_creator_params_v1_create(creator);
    wp_image_description_v1_add_listener(m_description, &FORMAT_EVENTS, this);
}

HdrFormat::~HdrFormat()
{
    wp_image_description_v1_destroy(m_description);
}

int HdrFormat::peak() const
{
    return m_peak;
}

wp_image_description_v1 *HdrFormat::description() const
{
    return m_description;
}

struct ScreenBrightnessEvents {
    static ScreenBrightness *self(void *data)
    {
        return static_cast<ScreenBrightness *>(data);
    }

    static void changed(void *data, wp_color_management_surface_feedback_v1 *, uint32_t)
    {
        self(data)->ask();
    }

    static void ready(void *data, wp_image_description_v1 *description, uint32_t)
    {
        self(data)->m_info = wp_image_description_v1_get_information(description);
        wp_image_description_info_v1_add_listener(self(data)->m_info, &INFO, data);
    }

    static void profile(void *, wp_image_description_info_v1 *, int32_t file, uint32_t)
    {
        close(file);
    }

    static void luminances(void *data, wp_image_description_info_v1 *, uint32_t, uint32_t, uint32_t white)
    {
        self(data)->m_white = white;
    }

    static void target(void *data, wp_image_description_info_v1 *, uint32_t, uint32_t brightest)
    {
        self(data)->m_brightest = brightest;
    }

    static void done(void *data, wp_image_description_info_v1 *info)
    {
        ScreenBrightness *screen = self(data);
        wp_image_description_info_v1_destroy(info);
        screen->m_info = nullptr;
        int peak = 0;
        if (screen->m_white > 0 && screen->m_brightest > screen->m_white) {
            peak = int(std::lround(std::min(PQ_MAXIMUM, REFERENCE_WHITE * screen->m_brightest / screen->m_white)));
        }
        screen->forget();
        if (peak != screen->m_peak) {
            screen->m_peak = peak;
            Q_EMIT screen->peakChanged();
        }
    }

    static const wp_color_management_surface_feedback_v1_listener FEEDBACK;
    static const wp_image_description_v1_listener DESCRIPTION;
    static const wp_image_description_info_v1_listener INFO;
};

const wp_color_management_surface_feedback_v1_listener ScreenBrightnessEvents::FEEDBACK{
    .preferred_changed = changed,
};
const wp_image_description_v1_listener ScreenBrightnessEvents::DESCRIPTION{
    .failed = ignore,
    .ready = ready,
};
const wp_image_description_info_v1_listener ScreenBrightnessEvents::INFO{
    .done = done,
    .icc_file = profile,
    .primaries = ignore,
    .primaries_named = ignore,
    .tf_power = ignore,
    .tf_named = ignore,
    .luminances = luminances,
    .target_primaries = ignore,
    .target_luminance = target,
    .target_max_cll = ignore,
    .target_max_fall = ignore,
};

ScreenBrightness::ScreenBrightness(wl_surface *surface)
    : m_feedback(wp_color_manager_v1_get_surface_feedback(ColorManager::instance()->manager, surface))
{
    wp_color_management_surface_feedback_v1_add_listener(m_feedback, &ScreenBrightnessEvents::FEEDBACK, this);
    ask();
}

ScreenBrightness::~ScreenBrightness()
{
    forget();
    wp_color_management_surface_feedback_v1_destroy(m_feedback);
}

int ScreenBrightness::peak() const
{
    return m_peak;
}

void ScreenBrightness::ask()
{
    forget();
    m_white = 0;
    m_brightest = 0;
    m_description = wp_color_management_surface_feedback_v1_get_preferred_parametric(m_feedback);
    wp_image_description_v1_add_listener(m_description, &ScreenBrightnessEvents::DESCRIPTION, this);
}

void ScreenBrightness::forget()
{
    if (m_info) {
        wp_image_description_info_v1_destroy(m_info);
        m_info = nullptr;
    }
    if (m_description) {
        wp_image_description_v1_destroy(m_description);
        m_description = nullptr;
    }
}
