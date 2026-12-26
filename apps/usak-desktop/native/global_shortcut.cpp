// KDE KGlobalAccel ile sistem geneli kısayol kaydı (Ctrl+Alt+U).
// Amaç: kullanıcı hangi pencerede olursa olsun dinlemeyi başlat/durdur.
#include <QAction>
#include <QCoreApplication>
#include <QGuiApplication>
#include <QKeySequence>
#include <QList>
#include <QObject>
#include <KGlobalAccel>

extern "C" void usak_global_shortcut_register(void (*callback)())
{
    if (!QCoreApplication::instance()) {
        return;
    }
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
}
