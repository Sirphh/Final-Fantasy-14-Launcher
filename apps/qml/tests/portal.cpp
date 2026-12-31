// Stands in for the desktop portal in a test, and for another program that answers in its
// place. The launcher itself never refers to this file, so the linker leaves it out there.
#include <QCoreApplication>
#include <QDBusConnection>
#include <QDBusMessage>
#include <QDBusMetaType>
#include <QDBusObjectPath>
#include <QDBusVirtualObject>
#include <QTimer>

namespace {
const QString ROOT = "/org/freedesktop/portal/desktop";

void respond(const QDBusConnection &sender, const QString &request, uint response, const QString &url) {
    auto signal = QDBusMessage::createSignal(request, "org.freedesktop.portal.Request", "Response");
    signal << response << QVariantMap{{"uris", QStringList{url}}};
    sender.send(signal);
}

/// The title of the chooser says how it ends.
class Portal final : public QDBusVirtualObject {
public:
    using QDBusVirtualObject::QDBusVirtualObject;
    QString introspect(const QString &) const override { return {}; }
    bool handleMessage(const QDBusMessage &call, const QDBusConnection &bus) override {
        const auto title = call.arguments().value(1).toString();
        const auto token = qdbus_cast<QVariantMap>(call.arguments().value(2)).value("handle_token").toString();
        const auto usual = ROOT + "/request/" + call.service().mid(1).replace('.', '_') + '/' + token;
        const auto request = title == "old" ? ROOT + "/request/old" : usual;
        // The other program even knows the path, which it has to guess in reality.
        const auto forge = [request] { respond(QDBusConnection("other"), request, 0, "file:///forged"); };
        forge();
        if (title == "early")
            respond(bus, request, 0, "file:///early");
        bus.send(title == "error" ? call.createErrorReply(QDBusError::Failed, title)
                                  : call.createReply(QVariant::fromValue(QDBusObjectPath(request))));
        if (title != "early" && title != "error")
            QTimer::singleShot(50, this, [bus, title, request, forge] {
                forge();
                respond(bus, request, title == "closed" ? 1 : title == "failed" ? 2 : 0, "file:///" + title);
            });
        return true;
    }
};
}

extern "C" void aethergate_test_portal() {
    qAddPreRoutine([] {
        QDBusConnection::connectToBus(QDBusConnection::SessionBus, "other");
        auto bus = QDBusConnection::connectToBus(QDBusConnection::SessionBus, "portal");
        bus.registerVirtualObject(ROOT, new Portal(qApp), QDBusConnection::SubPath);
        bus.registerService("org.freedesktop.portal.Desktop");
    });
}
