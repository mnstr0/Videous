// SPDX-License-Identifier: GPL-3.0-or-later

#pragma once

#include <QObject>
#include <QStringList>
#include <QVariantMap>

// The desktop's own dialogs for opening and saving files.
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

    // Asks for one or more files. `patterns` are names such as "*.mkv".
    Q_INVOKABLE void show(const QString &title, const QString &filterName, const QStringList &patterns);
    // Asks for a folder instead of a file.
    Q_INVOKABLE void showFolders(const QString &title);
    // Asks where to save a file. The desktop warns before replacing one.
    Q_INVOKABLE void showSave(const QString &title, const QString &fileName);

Q_SIGNALS:
    void openChanged();
    // Full paths of the chosen files, of the folder, or of the file to save.
    void accepted(const QStringList &paths);
    void failed(const QString &message);

private Q_SLOTS:
    void onResponse(uint response, const QVariantMap &results);

private:
    void ask(const QString &method, const QString &title, QVariantMap options);
    void finish();

    QString m_requestPath;
    int m_requestCount{0};
};
