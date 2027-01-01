#include "aethergate-qml/src/align.h"
#include "aethergate-qml/src/bridge.cxxqt.h"
#include "aethergate-qml/src/chooser.h"
#include "aethergate-qml/src/host.h"
#include "aethergate-qml/src/paint.h"
#include <QClipboard>
#include <QDir>
#include <QFile>
#include <QGuiApplication>
#include <QIcon>
#include <QLibraryInfo>
#include <QQmlApplicationEngine>
#include <QQuickImageProvider>
#include <QQuickStyle>
#include <QQuickWindow>
#include <QStandardPaths>
#include <QTimer>
#include <QVersionNumber>
#ifdef __GLIBC__
#include <malloc.h>
#endif

namespace {
class Artwork final : public QQuickImageProvider {
public:
    Artwork() : QQuickImageProvider(Image, ForceAsynchronousImageLoading) {}
    QImage requestImage(const QString &id, QSize *size, const QSize &) override {
        auto image = pixels(id.toULongLong());
        if (size)
            *size = image.size();
        return image;
    }
};

/// Before version 6.5.3, Qt forgets a change inside a layout that already waits to be
/// arranged, and the layouts in it keep places that no longer fit. New pages and
/// resized ones run into that. Arranging them all once more takes well under 1 ms.
void arrange(QQuickItem *item) {
    if (item->inherits("QQuickLayout"))
        item->ensurePolished();
    const auto children = item->childItems();
    for (auto *child : children) {
        if (child->isVisible())
            arrange(child);
    }
}
}

void copyReport(const QString &text) {
    QGuiApplication::clipboard()->setText(text);
}

int run(bool offline, bool drafts, const QString &root) {
#ifdef __GLIBC__
    // Pictures and pages are read on many short-lived threads. Each of them would leave a
    // memory pool of its own behind.
    if (qEnvironmentVariableIsEmpty("MALLOC_ARENA_MAX"))
        mallopt(M_ARENA_MAX, 2);
#endif
    int argc = 1;
    // Both interfaces share one desktop entry, icon and window class.
    char name[] = "aethergate";
    char *argv[] = {name, nullptr};
    QGuiApplication::setHighDpiScaleFactorRoundingPolicy(Qt::HighDpiScaleFactorRoundingPolicy::PassThrough);
    QGuiApplication app(argc, argv);
    app.setApplicationName(name);
    // Qt runs compiled pages from here. Without this, whoever the umask allows could change them.
    const QString cache = QStandardPaths::writableLocation(QStandardPaths::CacheLocation);
    if (QDir().mkpath(cache))
        QFile::setPermissions(cache, QFile::ReadOwner | QFile::WriteOwner | QFile::ExeOwner);
    app.setDesktopFileName(name);
    app.setWindowIcon(QIcon(":/art/crystal.png"));
    QQuickStyle::setStyle("Basic");
    // Qt Quick tints the edges of letters, which shows as color on some screens. It asks
    // the environment for plain gray ones when the first window is made. The programs
    // that the launcher starts later don't inherit that.
    constexpr auto smoothing = "QSG_DISTANCEFIELD_ANTIALIASING";
    if (qEnvironmentVariableIsEmpty(smoothing)) {
        qputenv(smoothing, "gray");
        QQuickWindow first;
        qunsetenv(smoothing);
    }

    Backend backend;
    qmlRegisterSingletonInstance("Aethergate.Native", 1, 0, "Backend", &backend);
    Chooser chooser;
    qmlRegisterSingletonInstance("Aethergate.Native", 1, 0, "Chooser", &chooser);
    qmlRegisterType<Picture>("Aethergate.Native", 1, 0, "Picture");
    QQmlApplicationEngine engine;
    engine.addImageProvider("artwork", new Artwork);
    QObject::connect(&backend, &Backend::ready, &engine, [&] {
        engine.loadData(root.toUtf8(), QUrl("qrc:/ui/Entry.qml"));
        auto *window = qobject_cast<QQuickWindow *>(engine.rootObjects().value(0));
        if (!window)
            app.exit(1);
        else
            // Qt sends this before each frame, once it has arranged what it knows of.
            QObject::connect(window, &QQuickWindow::afterAnimating, window, [window] {
                if (QLibraryInfo::version() < QVersionNumber(6, 5, 3))
                    arrange(window->contentItem());
                align(window);
            });
    }, Qt::QueuedConnection);
    QTimer timer;
    QObject::connect(&timer, &QTimer::timeout, &backend, [&backend] {
        backend.tick(QGuiApplication::applicationState() == Qt::ApplicationActive);
    });
    timer.start(1000);
    backend.initialize(offline, drafts);
    return app.exec();
}
