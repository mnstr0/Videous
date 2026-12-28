// SPDX-License-Identifier: GPL-3.0-or-later

#pragma once

#include <QObject>
#include <QStringList>

// Things Qt can do with files and the desktop, but QML can't.
class Desktop : public QObject
{
    Q_OBJECT

public:
    using QObject::QObject;

    Q_INVOKABLE void copyText(const QString &text);
    // Opens the file manager with these files selected.
    Q_INVOKABLE void showInFolder(const QStringList &paths);
    // Returns the files that are now in the trash.
    Q_INVOKABLE QStringList moveToTrash(const QStringList &paths);
    // Never replaces another file. Returns what went wrong, or nothing.
    Q_INVOKABLE QString renameFile(const QString &oldPath, const QString &newPath);
    // The name of a pressed key, such as "Ctrl+S". Empty for Shift and the like
    // on their own.
    Q_INVOKABLE QString keyText(int key, int modifiers) const;
};
