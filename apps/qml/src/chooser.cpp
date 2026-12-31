#include "aethergate-qml/src/chooser.h"
#include <QDBusConnection>
#include <QDBusMetaType>
#include <QDBusObjectPath>
#include <QDBusPendingCallWatcher>
#include <QDBusPendingReply>
#include <QGuiApplication>
#include <QUuid>
#include <QWindow>

namespace {
constexpr auto PORTAL = "org.freedesktop.portal.Desktop";
constexpr auto REQUEST = "org.freedesktop.portal.Request";

/// 0 says that the text is a pattern and not a media type.
using Pattern = std::pair<uint, QString>;
/// A name for the player and what it stands for.
using Filter = std::pair<QString, QList<Pattern>>;

QList<Filter> parse(const QStringList &filters) {
    QList<Filter> all;
    for (const auto &filter : filters) {
        const auto start = filter.indexOf('(');
        QList<Pattern> patterns;
        for (const auto &pattern : filter.mid(start + 1).chopped(1).split(' '))
            patterns.append({0, pattern});
        all.append({filter.left(start).trimmed(), patterns});
    }
    return all;
}

/// Lets X11 keep the chooser above the launcher. Wayland has no public name for a window.
QString owner() {
    const auto *window = QGuiApplication::focusWindow();
    return window && QGuiApplication::platformName() == "xcb" ? "x11:" + QString::number(window->winId(), 16) : "";
}
}

Chooser::Chooser(QObject *parent) : QObject(parent) {
    connect(qGuiApp, &QGuiApplication::applicationStateChanged, this, [this](Qt::ApplicationState state) {
        if (state != Qt::ApplicationActive)
            for (auto &request : m_requests)
                request.shown = true;
    });
}

void Chooser::open(const QString &action, const QString &title, const QStringList &filters) {
    qDBusRegisterMetaType<Pattern>();
    qDBusRegisterMetaType<QList<Pattern>>();
    qDBusRegisterMetaType<Filter>();
    qDBusRegisterMetaType<QList<Filter>>();
    auto bus = QDBusConnection::sessionBus();
    // Listening before the call misses no answer. Nobody else can guess the name.
    const auto token = "aethergate" + QUuid::createUuid().toString(QUuid::Id128);
    const auto path = "/org/freedesktop/portal/desktop/request/" + bus.baseService().mid(1).replace('.', '_') + '/' + token;
    if (!bus.isConnected() || !listen(path, {action})) {
        Q_EMIT unavailable(action);
        return;
    }
    QVariantMap options{{"handle_token", token}, {"directory", filters.isEmpty()}};
    if (!filters.isEmpty())
        options["filters"] = QVariant::fromValue(parse(filters));
    auto message = QDBusMessage::createMethodCall(PORTAL, "/org/freedesktop/portal/desktop", "org.freedesktop.portal.FileChooser",
                                                  "OpenFile");
    message << owner() << title << options;
    auto *call = new QDBusPendingCallWatcher(bus.asyncCall(message), this);
    connect(call, &QDBusPendingCallWatcher::finished, this, [this, path, call] {
        call->deleteLater();
        const QDBusPendingReply<QDBusObjectPath> reply = *call;
        const auto actual = reply.isError() ? QString() : reply.value().path();
        if (actual == path || !m_requests.contains(path))
            return;
        // Portals before 0.9 choose the path themselves.
        const auto request = take(path);
        if (actual.isEmpty() || !listen(actual, request))
            Q_EMIT unavailable(request.action);
    });
}

/// Every program on the bus can send this signal, so only accept it from the portal.
bool Chooser::listen(const QString &path, const Request &request) {
    if (!QDBusConnection::sessionBus().connect(PORTAL, path, REQUEST, "Response", this, SLOT(answer(QDBusMessage))))
        return false;
    m_requests[path] = request;
    return true;
}

Chooser::Request Chooser::take(const QString &path) {
    QDBusConnection::sessionBus().disconnect(PORTAL, path, REQUEST, "Response", this, SLOT(answer(QDBusMessage)));
    return m_requests.take(path);
}

void Chooser::answer(const QDBusMessage &message) {
    const auto request = take(message.path());
    const auto results = message.arguments();
    if (request.action.isEmpty() || results.size() < 2)
        return;
    const auto response = results[0].toUInt();
    const auto places = qdbus_cast<QVariantMap>(results[1]).value("uris").toStringList();
    if (response == 0 && !places.isEmpty())
        Q_EMIT chosen(request.action, QUrl(places.first()));
    // 1 says that the player closed the chooser. 2 is a failure, but GTK's portal up to 1.14
    // also sends it for a chooser that was closed with the button of its window.
    else if (response > 1 && !request.shown)
        Q_EMIT unavailable(request.action);
}
