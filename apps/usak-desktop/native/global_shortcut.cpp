// Global dinleme kısayolu: önce XDG Desktop Portal `GlobalShortcuts`,
// desteklenmiyorsa KDE KGlobalAccel. Amaç: her masaüstünde dinlemeyi aç/kapat.
#include "global_shortcut.h"

#include <QAction>
#include <QCoreApplication>
#include <QDBusArgument>
#include <QDBusConnection>
#include <QDBusInterface>
#include <QDBusMetaType>
#include <QDBusObjectPath>
#include <QDBusPendingCallWatcher>
#include <QDBusPendingReply>
#include <QDebug>
#include <QKeySequence>
#include <QList>
#include <QMetaObject>
#include <QObject>
#include <QPair>
#include <QString>
#include <QVariantMap>

#if USAK_HAVE_KGLOBALACCEL
#include <KGlobalAccel>
#endif

using Shortcut = QPair<QString, QVariantMap>;
Q_DECLARE_METATYPE(Shortcut)
Q_DECLARE_METATYPE(QList<Shortcut>)

static QDBusArgument &operator<<(QDBusArgument &argument, const Shortcut &shortcut)
{
    argument.beginStructure();
    argument << shortcut.first << shortcut.second;
    argument.endStructure();
    return argument;
}

static const QDBusArgument &operator>>(const QDBusArgument &argument, Shortcut &shortcut)
{
    argument.beginStructure();
    argument >> shortcut.first >> shortcut.second;
    argument.endStructure();
    return argument;
}

static QDBusArgument &operator<<(QDBusArgument &argument, const QList<Shortcut> &shortcuts)
{
    argument.beginArray(qMetaTypeId<Shortcut>());
    for (const Shortcut &shortcut : shortcuts) {
        argument << shortcut;
    }
    argument.endArray();
    return argument;
}

static const QDBusArgument &operator>>(const QDBusArgument &argument, QList<Shortcut> &shortcuts)
{
    argument.beginArray();
    while (!argument.atEnd()) {
        Shortcut shortcut;
        argument >> shortcut;
        shortcuts.append(shortcut);
    }
    argument.endArray();
    return argument;
}

UsakPortalSession::UsakPortalSession(QObject *parent)
    : QObject(parent)
{
}

void UsakPortalSession::handleActivated(
    const QDBusObjectPath &sessionHandle,
    const QString &shortcutId,
    qulonglong timestamp,
    const QVariantMap &options)
{
    Q_UNUSED(sessionHandle)
    Q_UNUSED(shortcutId)
    Q_UNUSED(timestamp)
    Q_UNUSED(options)
    if (onActivated) {
        onActivated();
    }
}

UsakPortalRequest::UsakPortalRequest(QObject *parent)
    : QObject(parent)
{
}

void UsakPortalRequest::handleResponse(uint response, const QVariantMap &results)
{
    if (onResponse) {
        onResponse(response, results);
    }
}

static void register_kglobalaccel(void (*callback)())
{
#if USAK_HAVE_KGLOBALACCEL
    static bool registered = false;
    if (registered || !QCoreApplication::instance()) {
        return;
    }
    registered = true;

    auto *action = new QAction(QCoreApplication::instance());
    action->setObjectName(QStringLiteral("usak_toggle_listen"));
    action->setText(QStringLiteral("USAK: Dinlemeyi Başlat/Durdur"));

    QObject::connect(action, &QAction::triggered, [callback]() {
        if (callback) {
            callback();
        }
    });

    KGlobalAccel *accel = KGlobalAccel::self();
    const QList<QKeySequence> shortcuts = {QKeySequence(QStringLiteral("Ctrl+Alt+U"))};
    accel->setDefaultShortcut(action, shortcuts);
    accel->setShortcut(action, shortcuts, KGlobalAccel::Autoloading);
#else
    Q_UNUSED(callback)
    qWarning("USAK: global kısayol için ne XDG portal ne KGlobalAccel kullanılabilir; "
             "kısayolu masaüstü ayarlarından `usak-desktop --toggle-listen` komutuna bağlayın.");
#endif
}

static QString unique_token(const QString &prefix)
{
    // handle_token / session_handle_token geçerli bir D-Bus nesne yolu
    // öğesi olmalı: yalnızca harf, rakam ve alt çizgi.
    static quint64 counter = 0;
    ++counter;
    return QStringLiteral("%1_%2_%3")
        .arg(prefix)
        .arg(QCoreApplication::applicationPid())
        .arg(counter);
}

static QString predicted_request_path(const QString &token)
{
    QString sender = QDBusConnection::sessionBus().baseService();
    if (sender.startsWith(QLatin1Char(':'))) {
        sender.remove(0, 1);
    }
    sender.replace(QLatin1Char('.'), QLatin1Char('_'));
    return QStringLiteral("/org/freedesktop/portal/desktop/request/%1/%2")
        .arg(sender, token);
}

static bool subscribe_request(
    QDBusConnection bus,
    const QString &path,
    UsakPortalRequest *request)
{
    return bus.connect(
        QStringLiteral("org.freedesktop.portal.Desktop"),
        path,
        QStringLiteral("org.freedesktop.portal.Request"),
        QStringLiteral("Response"),
        request,
        SLOT(handleResponse(uint,QVariantMap)));
}

static void bind_portal_shortcuts(
    QDBusInterface *portal,
    const QString &sessionHandle,
    void (*callback)())
{
    qDBusRegisterMetaType<Shortcut>();
    qDBusRegisterMetaType<QList<Shortcut>>();

    const QString token = unique_token(QStringLiteral("usak_bind"));
    auto *request = new UsakPortalRequest(QCoreApplication::instance());
    request->onResponse = [callback, request](uint response, const QVariantMap &) {
        request->deleteLater();
        if (response != 0) {
            register_kglobalaccel(callback);
            return;
        }
        auto *session = new UsakPortalSession(QCoreApplication::instance());
        session->onActivated = [callback]() {
            if (callback) {
                callback();
            }
        };
        const bool connected = QDBusConnection::sessionBus().connect(
            QStringLiteral("org.freedesktop.portal.Desktop"),
            QStringLiteral("/org/freedesktop/portal/desktop"),
            QStringLiteral("org.freedesktop.portal.GlobalShortcuts"),
            QStringLiteral("Activated"),
            session,
            SLOT(handleActivated(QDBusObjectPath,QString,qulonglong,QVariantMap)));
        if (!connected) {
            qWarning("USAK: portal Activated sinyaline abone olunamadı");
            session->deleteLater();
            register_kglobalaccel(callback);
        }
    };
    if (!subscribe_request(QDBusConnection::sessionBus(), predicted_request_path(token), request)) {
        request->deleteLater();
        register_kglobalaccel(callback);
        return;
    }

    const QList<Shortcut> shortcuts = {
        {QStringLiteral("toggle_listen"),
         QVariantMap{
             {QStringLiteral("description"),
              QStringLiteral("USAK: Dinlemeyi Başlat/Durdur")},
             {QStringLiteral("preferred_trigger"), QStringLiteral("CTRL+ALT+u")},
         }},
    };
    QVariantMap options{
        {QStringLiteral("handle_token"), token},
    };
    portal->asyncCall(
        QStringLiteral("BindShortcuts"),
        QVariant::fromValue(QDBusObjectPath(sessionHandle)),
        QVariant::fromValue(shortcuts),
        QString(),
        options);
}

static void try_portal(void (*callback)())
{
    QDBusConnection bus = QDBusConnection::sessionBus();
    if (!bus.isConnected()) {
        register_kglobalaccel(callback);
        return;
    }
    auto *portal = new QDBusInterface(
        QStringLiteral("org.freedesktop.portal.Desktop"),
        QStringLiteral("/org/freedesktop/portal/desktop"),
        QStringLiteral("org.freedesktop.portal.GlobalShortcuts"),
        bus,
        QCoreApplication::instance());
    if (!portal->isValid()) {
        portal->deleteLater();
        register_kglobalaccel(callback);
        return;
    }

    const QString token = unique_token(QStringLiteral("usak_session"));
    auto *request = new UsakPortalRequest(QCoreApplication::instance());
    request->onResponse = [portal, callback, request](uint response, const QVariantMap &results) {
        request->deleteLater();
        if (response != 0) {
            register_kglobalaccel(callback);
            return;
        }
        const QString sessionHandle = results.value(QStringLiteral("session_handle")).toString();
        if (sessionHandle.isEmpty()) {
            register_kglobalaccel(callback);
            return;
        }
        bind_portal_shortcuts(portal, sessionHandle, callback);
    };
    if (!subscribe_request(bus, predicted_request_path(token), request)) {
        request->deleteLater();
        register_kglobalaccel(callback);
        return;
    }

    const QString sessionToken = unique_token(QStringLiteral("usak"));
    QVariantMap options{
        {QStringLiteral("handle_token"), token},
        {QStringLiteral("session_handle_token"), sessionToken},
    };
    portal->asyncCall(QStringLiteral("CreateSession"), options);
}

extern "C" void usak_global_shortcut_register(void (*callback)())
{
    if (!callback) {
        return;
    }
    try_portal(callback);
}
