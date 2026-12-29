// SPDX-License-Identifier: GPL-3.0-or-later

#pragma once

#include <QObject>

// Asks PipeWire to let go of a sound card, so that mpv can open it directly.
//
// Programs agree on who may open a card through names on the desktop's message
// bus (D-Bus): whoever has "org.freedesktop.ReserveDevice1.Audio2" has card 2.
// The bus takes the name back when a program ends, also after a crash.
class CardReservation : public QObject
{
    Q_OBJECT
    // What other programs see when they ask about a card we have.
    Q_CLASSINFO("D-Bus Interface", "org.freedesktop.ReserveDevice1")
    Q_PROPERTY(int Priority READ priority CONSTANT SCRIPTABLE true)
    Q_PROPERTY(QString ApplicationName READ applicationName CONSTANT SCRIPTABLE true)
    Q_PROPERTY(QString ApplicationDeviceName READ deviceName CONSTANT SCRIPTABLE true)

public:
    using QObject::QObject;
    ~CardReservation() override;

    // Returns what went wrong, or nothing. The other program may need a moment
    // to close the card after this. `name` is only for messages.
    Q_INVOKABLE QString take(int card, const QString &name);
    Q_INVOKABLE void giveBack();

    int priority() const;
    QString applicationName() const;
    QString deviceName() const;

public Q_SLOTS:
    // Another program wants the card. The answer is no: it goes back when the
    // file is closed.
    Q_SCRIPTABLE bool RequestRelease(int priority);

private:
    // Empty while there is no reservation.
    QString m_service;
    QString m_path;
    QString m_deviceName;
};
