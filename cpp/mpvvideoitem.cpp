// SPDX-License-Identifier: GPL-3.0-or-later

#include "mpvvideoitem.h"

#include <MpvController>

#include <QQuickWindow>
#include <QtQml>

using namespace Qt::StringLiterals;

MpvVideoItem::MpvVideoItem(QQuickItem *parent)
    : MpvAbstractItem(parent)
{
    connect(mpvController(), &MpvController::propertyChanged, this, [this](const QString &name, const QVariant &value) {
        if (name != "hwdec-current"_L1) {
            return;
        }
        const QString current = value.toString();
        if (current != m_hwdecCurrent) {
            m_hwdecCurrent = current;
            Q_EMIT hwdecCurrentChanged();
        }
    });
    connect(mpvController(), &MpvController::endFile, this, [this](const QString &reason) {
        if (reason == "error"_L1) {
            Q_EMIT playbackFailed();
        }
    });

    observeProperty(u"hwdec-current"_s, MPV_FORMAT_STRING);

    // "libmpv" makes mpv draw inside our window instead of opening its own.
    setProperty(u"vo"_s, u"libmpv"_s);
    setProperty(u"hwdec"_s, u"nvdec"_s);
}

QString MpvVideoItem::hwdecCurrent() const
{
    return m_hwdecCurrent;
}

// Called once from Rust, after the Qt app starts and before any window exists.
extern "C" void videous_register_video_item()
{
    // mpv can only draw into a Qt Quick window that uses OpenGL.
    QQuickWindow::setGraphicsApi(QSGRendererInterface::OpenGL);
    qmlRegisterType<MpvVideoItem>("videous.mpv", 1, 0, "MpvVideo");
}
