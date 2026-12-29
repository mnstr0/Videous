// SPDX-License-Identifier: GPL-3.0-or-later
// Adapted from Audious (crates/audious-core/src/exclusive.rs),
// Copyright (c) 2026 mnstr0, Apache-2.0.

#include "cardreservation.h"

#include <QDBusConnection>
#include <QDBusConnectionInterface>
#include <QDBusMessage>
#include <QDBusReply>
#include <QDBusVariant>

#include <limits>

using namespace Qt::StringLiterals;

static const QString INTERFACE = u"org.freedesktop.ReserveDevice1"_s;

// The window waits for the answers, so don't give a stuck program too long.
static constexpr int TIMEOUT_MS = 1000;

// The program that has the card gives it to anyone with a higher number than
// its own. PipeWire's is -20, and music players use the highest, as we do.
static constexpr int PRIORITY = std::numeric_limits<int>::max();

CardReservation::~CardReservation()
{
    giveBack();
}

QString CardReservation::take(int card, const QString &name)
{
    giveBack();

    auto bus = QDBusConnection::sessionBus();
    if (!bus.isConnected()) {
        // Then nobody else can have reserved it either.
        return {};
    }
    const QString service = INTERFACE + u".Audio%1"_s.arg(card);
    const QString path = u"/org/freedesktop/ReserveDevice1/Audio%1"_s.arg(card);
    m_deviceName = name;

    const auto reserve = [&](QDBusConnectionInterface::ServiceQueueOptions option) {
        const auto reply = bus.interface()->registerService(service, option, QDBusConnectionInterface::DontAllowReplacement);
        return reply.isValid() && reply.value() == QDBusConnectionInterface::ServiceRegistered;
    };
    if (!reserve(QDBusConnectionInterface::DontQueueService)) {
        auto request = QDBusMessage::createMethodCall(service, path, INTERFACE, u"RequestRelease"_s);
        request << PRIORITY;
        const QDBusReply<bool> released = bus.call(request, QDBus::Block, TIMEOUT_MS);
        if (!released.isValid() || !released.value()) {
            auto question = QDBusMessage::createMethodCall(service, path, u"org.freedesktop.DBus.Properties"_s, u"Get"_s);
            question << INTERFACE << u"ApplicationName"_s;
            const QDBusReply<QDBusVariant> answer = bus.call(question, QDBus::Block, TIMEOUT_MS);
            const QString owner = answer.isValid() ? answer.value().variant().toString() : QString();
            return u"%1 is in use by %2"_s.arg(name, owner.isEmpty() ? u"another program"_s : owner);
        }
        if (!reserve(QDBusConnectionInterface::ReplaceExistingService)) {
            return u"%1 could not be reserved"_s.arg(name);
        }
    }
    m_service = service;
    m_path = path;
    bus.registerObject(path, this, QDBusConnection::ExportScriptableContents);
    return {};
}

void CardReservation::giveBack()
{
    if (m_service.isEmpty()) {
        return;
    }
    auto bus = QDBusConnection::sessionBus();
    bus.unregisterObject(m_path);
    bus.unregisterService(m_service);
    m_service.clear();
}

int CardReservation::priority() const
{
    return PRIORITY;
}

QString CardReservation::applicationName() const
{
    return u"Videous"_s;
}

QString CardReservation::deviceName() const
{
    return m_deviceName;
}

bool CardReservation::RequestRelease(int)
{
    return false;
}
