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
    using QObject::QObject;
    /// Filters look like "Pictures (*.png *.jpg)". Without any, it asks for a folder.
    Q_INVOKABLE void open(const QString &action, const QString &title, const QStringList &filters);

Q_SIGNALS:
    void chosen(const QString &action, const QUrl &url);
    /// There is no portal, or it has no chooser.
    void unavailable(const QString &action);

private Q_SLOTS:
    void answer(const QDBusMessage &message);

private:
    /// The action behind each open chooser, by the path of its request.
    QHash<QString, QString> m_requests;
};
