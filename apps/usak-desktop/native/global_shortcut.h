#pragma once

#include <QDBusObjectPath>
#include <QObject>
#include <QVariantMap>
#include <functional>

// XDG GlobalShortcuts portalının `Activated` sinyalini Qt slot'u ile alır.
class UsakPortalSession : public QObject
{
    Q_OBJECT

public:
    explicit UsakPortalSession(QObject *parent = nullptr);

    std::function<void()> onActivated;

public slots:
    void handleActivated(
        const QDBusObjectPath &sessionHandle,
        const QString &shortcutId,
        qulonglong timestamp,
        const QVariantMap &options);
};

// Portal Request nesnesinin `Response` sinyalini dinler.
class UsakPortalRequest : public QObject
{
    Q_OBJECT

public:
    explicit UsakPortalRequest(QObject *parent = nullptr);

    std::function<void(uint, const QVariantMap &)> onResponse;

public slots:
    void handleResponse(uint response, const QVariantMap &results);
};
