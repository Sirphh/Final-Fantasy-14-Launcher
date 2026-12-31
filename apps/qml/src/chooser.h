#pragma once
#include <QDBusMessage>
#include <QHash>
#include <QObject>
#include <QStringList>
#include <QUrl>

/// Asks for a file or folder in the desktop's own chooser, like the standard interface.
/// The desktop portal opens it in a window of its own.
class Chooser final : public QObject {
    Q_OBJECT

public:
    explicit Chooser(QObject *parent = nullptr);
    /// Filters look like "Pictures (*.png *.jpg)". Without any, it asks for a folder.
    Q_INVOKABLE void open(const QString &action, const QString &title, const QStringList &filters);

Q_SIGNALS:
    void chosen(const QString &action, const QUrl &url);
    /// There is no portal, or it has no chooser.
    void unavailable(const QString &action);

private Q_SLOTS:
    void answer(const QDBusMessage &message);

private:
    struct Request {
        QString action;
        /// Another window has taken the focus since. It was probably the chooser.
        bool shown = false;
    };
    bool listen(const QString &path, const Request &request);
    Request take(const QString &path);

    /// The open choosers by the path of their request.
    QHash<QString, Request> m_requests;
};
