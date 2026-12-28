// SPDX-License-Identifier: GPL-3.0-or-later

#include "desktop.h"
#include "mpvitem.h"
#include "portalfiledialog.h"

#include <QQuickWindow>
#include <QtQml>

// Called once from Rust, after the Qt app starts and before any window exists.
extern "C" void videous_register_types()
{
    // mpv can only draw into a Qt Quick window that uses OpenGL.
    QQuickWindow::setGraphicsApi(QSGRendererInterface::OpenGL);
    qmlRegisterType<Desktop>("videous.native", 1, 0, "Desktop");
    qmlRegisterType<MpvItem>("videous.native", 1, 0, "MpvItem");
    qmlRegisterType<PortalFileDialog>("videous.native", 1, 0, "PortalFileDialog");
}
