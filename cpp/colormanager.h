// SPDX-License-Identifier: GPL-3.0-or-later

#pragma once

#include <QObject>

#include <memory>

struct wl_compositor;
struct wl_subcompositor;
struct wl_surface;
struct wp_color_management_surface_feedback_v1;
struct wp_color_manager_v1;
struct wp_image_description_info_v1;
struct wp_image_description_v1;
struct wp_viewporter;

// What a Wayland desktop offers for showing HDR next to normal windows.
struct ColorManager {
    wl_compositor *compositor{nullptr};
    wl_subcompositor *subcompositor{nullptr};
    wp_viewporter *viewporter{nullptr};
    wp_color_manager_v1 *manager{nullptr};
    // Whether the desktop understands our kind of HDR picture (see HdrFormat).
    bool parametric{false};
    bool pq{false};
    bool bt2020{false};
    bool mastering{false};

    // Null if this desktop can't show HDR, for example on X11.
    static const ColorManager *instance();
};

// Tells the desktop what the numbers in our picture mean: BT.2020 colors with
// the PQ curve, as in HDR10, and no brighter than `peak`.
class HdrFormat : public QObject
{
    Q_OBJECT

public:
    explicit HdrFormat(int peak);
    ~HdrFormat() override;

    int peak() const;
    // Only valid after ready().
    wp_image_description_v1 *description() const;

Q_SIGNALS:
    void ready();
    void failed();

private:
    int m_peak;
    wp_image_description_v1 *m_description{nullptr};
};

// How bright the screen under a window can get.
class ScreenBrightness : public QObject
{
    Q_OBJECT

public:
    explicit ScreenBrightness(wl_surface *surface);
    ~ScreenBrightness() override;

    // The brightest light the screen can show, in nits as HDR video counts
    // them: 203 is the white of normal windows. Is 0 when the screen has nothing
    // brighter than that, so when it is not in HDR mode.
    int peak() const;

Q_SIGNALS:
    void peakChanged();

private:
    friend struct ScreenBrightnessEvents;

    void ask();
    void forget();

    wp_color_management_surface_feedback_v1 *m_feedback{nullptr};
    wp_image_description_v1 *m_description{nullptr};
    wp_image_description_info_v1 *m_info{nullptr};
    // The answer that is still coming in.
    uint32_t m_white{0};
    uint32_t m_brightest{0};
    int m_peak{0};
};
