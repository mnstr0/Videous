// SPDX-License-Identifier: GPL-3.0-or-later

#include "portalfiledialog.h"

#include <QCoreApplication>
#include <QDBusArgument>
#include <QDBusConnection>
#include <QDBusMessage>
#include <QDBusMetaType>
#include <QDBusPendingCallWatcher>
#include <QDBusPendingReply>
#include <QUrl>

using namespace Qt::StringLiterals;

static const QString SERVICE = u"org.freedesktop.portal.Desktop"_s;
static const QString REQUEST = u"org.freedesktop.portal.Request"_s;

// One pattern, and one named group of patterns, as the portal expects them.
struct FilterPattern {
    uint kind{0}; // 0 means "file name pattern"
    QString pattern;
};
struct Filter {
    QString name;
    QList<FilterPattern> patterns;
};
Q_DECLARE_METATYPE(FilterPattern)
Q_DECLARE_METATYPE(Filter)

QDBusArgument &operator<<(QDBusArgument &arg, const FilterPattern &p)
{
    arg.beginStructure();
    arg << p.kind << p.pattern;
    arg.endStructure();
    return arg;
}
const QDBusArgument &operator>>(const QDBusArgument &arg, FilterPattern &p)
{
    arg.beginStructure();
    arg >> p.kind >> p.pattern;
    arg.endStructure();
    return arg;
}
QDBusArgument &operator<<(QDBusArgument &arg, const Filter &f)
{
    arg.beginStructure();
    arg << f.name << f.patterns;
    arg.endStructure();
    return arg;
}
const QDBusArgument &operator>>(const QDBusArgument &arg, Filter &f)
{
    arg.beginStructure();
    arg >> f.name >> f.patterns;
    arg.endStructure();
    return arg;
}

bool PortalFileDialog::isOpen() const
{
    return !m_requestPath.isEmpty();
}

void PortalFileDialog::show(const QString &title, const QString &filterName, const QStringList &patterns)
{
    qDBusRegisterMetaType<FilterPattern>();
    qDBusRegisterMetaType<QList<FilterPattern>>();
    qDBusRegisterMetaType<Filter>();
    qDBusRegisterMetaType<QList<Filter>>();

    Filter files{filterName, {}};
    for (const QString &pattern : patterns) {
        files.patterns.append({0, pattern});
    }
    const QList<Filter> filters{files, {u"All files"_s, {{0, u"*"_s}}}};
    ask(u"OpenFile"_s, title, {{u"filters"_s, QVariant::fromValue(filters)}, {u"multiple"_s, true}});
}

void PortalFileDialog::showFolders(const QString &title)
{
    ask(u"OpenFile"_s, title, {{u"directory"_s, true}});
}

void PortalFileDialog::showSave(const QString &title, const QString &fileName)
{
    ask(u"SaveFile"_s, title, {{u"current_name"_s, fileName}});
}

void PortalFileDialog::ask(const QString &method, const QString &title, QVariantMap options)
{
    if (isOpen()) {
        return;
    }
    // The answer arrives later as a signal from a "request" object. Its path
    // is known in advance, so we can listen before asking and miss nothing.
    auto bus = QDBusConnection::sessionBus();
    const QString token = u"videous%1_%2"_s.arg(QCoreApplication::applicationPid()).arg(++m_requestCount);
    const QString sender = bus.baseService().mid(1).replace(u'.', u'_');
    m_requestPath = u"/org/freedesktop/portal/desktop/request/%1/%2"_s.arg(sender, token);
    Q_EMIT openChanged();
    bus.connect(SERVICE, m_requestPath, REQUEST, u"Response"_s, this, SLOT(onResponse(uint, QVariantMap)));

    options.insert(u"handle_token"_s, token);
    auto call = QDBusMessage::createMethodCall(SERVICE,
                                               u"/org/freedesktop/portal/desktop"_s,
                                               u"org.freedesktop.portal.FileChooser"_s,
                                               method);
    call << QString() << title << options;

    auto *watcher = new QDBusPendingCallWatcher(bus.asyncCall(call), this);
    connect(watcher, &QDBusPendingCallWatcher::finished, this, [this, watcher]() {
        const QDBusPendingReply<QDBusObjectPath> reply = *watcher;
        watcher->deleteLater();
        if (reply.isError()) {
            finish();
            Q_EMIT failed(reply.error().message());
        }
    });
}

void PortalFileDialog::onResponse(uint response, const QVariantMap &results)
{
    finish();
    // 0 means the user chose something; anything else is Cancel or closed.
    if (response != 0) {
        return;
    }
    QStringList paths;
    for (const QString &uri : results.value(u"uris"_s).toStringList()) {
        const QUrl url(uri);
        if (url.isLocalFile()) {
            paths << url.toLocalFile();
        }
    }
    if (!paths.isEmpty()) {
        Q_EMIT accepted(paths);
    }
}

void PortalFileDialog::finish()
{
    QDBusConnection::sessionBus().disconnect(SERVICE, m_requestPath, REQUEST, u"Response"_s, this, SLOT(onResponse(uint, QVariantMap)));
    m_requestPath.clear();
    Q_EMIT openChanged();
}
