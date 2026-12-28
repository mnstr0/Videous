// SPDX-License-Identifier: GPL-3.0-or-later

#include "desktop.h"

#include <QClipboard>
#include <QDBusConnection>
#include <QDBusMessage>
#include <QDBusPendingCall>
#include <QFile>
#include <QGuiApplication>
#include <QKeySequence>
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

QString Desktop::keyText(int key, int modifiers) const
{
    switch (key) {
    case 0:
    case Qt::Key_unknown:
    case Qt::Key_Shift:
    case Qt::Key_Control:
    case Qt::Key_Alt:
    case Qt::Key_AltGr:
    case Qt::Key_Meta:
    case Qt::Key_Super_L:
    case Qt::Key_Super_R:
    case Qt::Key_Hyper_L:
    case Qt::Key_Hyper_R:
    case Qt::Key_CapsLock:
    case Qt::Key_NumLock:
    case Qt::Key_ScrollLock:
        return {};
    case Qt::Key_Backtab:
        // What Qt calls Tab while Shift is held.
        key = Qt::Key_Tab;
        break;
    default:
        break;
    }
    auto held = Qt::KeyboardModifiers(modifiers)
        & (Qt::ShiftModifier | Qt::ControlModifier | Qt::AltModifier | Qt::MetaModifier);
    // Shift is already part of a sign such as "#". Keys above Key_Escape have
    // no sign of their own.
    if (key > Qt::Key_Space && key < Qt::Key_Escape && !QChar::isLetter(char32_t(key))) {
        held &= ~Qt::ShiftModifier;
    }
    return QKeySequence(QKeyCombination(held, Qt::Key(key))).toString(QKeySequence::PortableText);
}
