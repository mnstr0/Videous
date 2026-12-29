// SPDX-License-Identifier: GPL-3.0-or-later

#include "cardreservation.h"
#include "desktop.h"
#include "hdritem.h"
#include "mpvitem.h"
#include "portalfiledialog.h"

#include <QQuickWindow>
#include <QtQml>

// Called once from Rust, after the Qt app starts and before any window exists.
extern "C" void videous_register_types()
{
    // mpv can only draw into a Qt Quick window that uses OpenGL.
    QQuickWindow::setGraphicsApi(QSGRendererInterface::OpenGL);
    // HDR video is drawn below the window and has to shine through it.
    if (ColorManager::instance()) {
        QQuickWindow::setDefaultAlphaBuffer(true);
    }
    qmlRegisterType<CardReservation>("videous.native", 1, 0, "CardReservation");
    qmlRegisterType<Desktop>("videous.native", 1, 0, "Desktop");
    qmlRegisterType<HdrItem>("videous.native", 1, 0, "HdrItem");
    qmlRegisterType<MpvItem>("videous.native", 1, 0, "MpvItem");
    qmlRegisterType<PortalFileDialog>("videous.native", 1, 0, "PortalFileDialog");
}
