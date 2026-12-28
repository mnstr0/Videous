// SPDX-License-Identifier: GPL-3.0-or-later

#pragma once

#include <QObject>
#include <QStringList>
#include <QVariantMap>

// The desktop's own "open file" dialog.
//
// Qt Bridge apps can't use Qt's native KDE dialog, so this asks the desktop
// for one through the XDG portal, a D-Bus service that every desktop offers.
class PortalFileDialog : public QObject
{
    Q_OBJECT
    Q_PROPERTY(bool open READ isOpen NOTIFY openChanged)

public:
    using QObject::QObject;

    bool isOpen() const;

    // `patterns` are file name patterns such as "*.mkv".
    Q_INVOKABLE void show(const QString &title, const QString &filterName, const QStringList &patterns);

Q_SIGNALS:
    void openChanged();
    // Full paths of the chosen files.
    void accepted(const QStringList &paths);
    void failed(const QString &message);

private Q_SLOTS:
    void onResponse(uint response, const QVariantMap &results);

private:
    void finish();

    QString m_requestPath;
    int m_requestCount{0};
};
