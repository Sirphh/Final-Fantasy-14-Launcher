#include "aethergate-qml/src/chooser.h"
#include <QDBusConnection>
#include <QDBusMetaType>
#include <QDBusObjectPath>
#include <QDBusPendingCallWatcher>
#include <QDBusPendingReply>
#include <QGuiApplication>
#include <QWindow>

namespace {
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

void Chooser::open(const QString &action, const QString &title, const QStringList &filters) {
    qDBusRegisterMetaType<Pattern>();
    qDBusRegisterMetaType<QList<Pattern>>();
    qDBusRegisterMetaType<Filter>();
    qDBusRegisterMetaType<QList<Filter>>();
    auto bus = QDBusConnection::sessionBus();
    if (!bus.isConnected()) {
        Q_EMIT unavailable(action);
        return;
    }
    QVariantMap options{{"directory", filters.isEmpty()}};
    if (!filters.isEmpty())
        options["filters"] = QVariant::fromValue(parse(filters));
    auto message = QDBusMessage::createMethodCall("org.freedesktop.portal.Desktop", "/org/freedesktop/portal/desktop",
                                                  "org.freedesktop.portal.FileChooser", "OpenFile");
    message << owner() << title << options;
    auto *call = new QDBusPendingCallWatcher(bus.asyncCall(message), this);
    connect(call, &QDBusPendingCallWatcher::finished, this, [this, action, call, bus]() mutable {
        call->deleteLater();
        const QDBusPendingReply<QDBusObjectPath> request = *call;
        const auto path = request.isError() ? QString() : request.value().path();
        if (path.isEmpty() || !bus.connect({}, path, "org.freedesktop.portal.Request", "Response", this, SLOT(answer(QDBusMessage))))
            Q_EMIT unavailable(action);
        else
            m_requests[path] = action;
    });
}

void Chooser::answer(const QDBusMessage &message) {
    QDBusConnection::sessionBus().disconnect({}, message.path(), "org.freedesktop.portal.Request", "Response", this,
                                             SLOT(answer(QDBusMessage)));
    const auto action = m_requests.take(message.path());
    const auto results = message.arguments();
    // Anything but 0 means that the player closed the chooser.
    if (action.isEmpty() || results.size() < 2 || results[0].toUInt() != 0)
        return;
    const auto places = qdbus_cast<QVariantMap>(results[1]).value("uris").toStringList();
    if (!places.isEmpty())
        Q_EMIT chosen(action, QUrl(places.first()));
}
