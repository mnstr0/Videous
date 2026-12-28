// SPDX-License-Identifier: GPL-3.0-or-later

#include "desktop.h"

#include <QClipboard>
#include <QDBusConnection>
#include <QDBusMessage>
#include <QDBusPendingCall>
#include <QFile>
#include <QGuiApplication>
#include <QUrl>

using namespace Qt::StringLiterals;

void Desktop::copyText(const QString &text)
{
    QGuiApplication::clipboard()->setText(text);
}

void Desktop::showInFolder(const QStringList &paths)
{
    QStringList urls;
    for (const QString &path : paths) {
        urls << QUrl::fromLocalFile(path).toString(QUrl::FullyEncoded);
    }
    // Dolphin and other file managers all answer to this name.
    auto call = QDBusMessage::createMethodCall(u"org.freedesktop.FileManager1"_s,
                                               u"/org/freedesktop/FileManager1"_s,
                                               u"org.freedesktop.FileManager1"_s,
                                               u"ShowItems"_s);
    call << urls << QString();
    QDBusConnection::sessionBus().asyncCall(call);
}

QStringList Desktop::moveToTrash(const QStringList &paths)
{
    QStringList moved;
    for (const QString &path : paths) {
        if (QFile::moveToTrash(path)) {
            moved << path;
        }
    }
    return moved;
}

QString Desktop::renameFile(const QString &oldPath, const QString &newPath)
{
    QFile file(oldPath);
    return file.rename(newPath) ? QString() : file.errorString();
}
