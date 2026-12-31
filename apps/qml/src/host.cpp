#include "aethergate-qml/src/bridge.cxxqt.h"
#include "aethergate-qml/src/host.h"
#include "aethergate-qml/src/paint.h"
#include <QClipboard>
#include <QGuiApplication>
#include <QIcon>
#include <QQmlApplicationEngine>
#include <QQuickImageProvider>
#include <QQuickStyle>
#include <QTimer>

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
}

void copyReport(const QString &text) {
    QGuiApplication::clipboard()->setText(text);
}

int run(bool offline, bool drafts, const QString &root) {
    int argc = 1;
    // Both interfaces share one desktop entry, icon and window class.
    char name[] = "aethergate";
    char *argv[] = {name, nullptr};
    QGuiApplication::setHighDpiScaleFactorRoundingPolicy(Qt::HighDpiScaleFactorRoundingPolicy::PassThrough);
    QGuiApplication app(argc, argv);
    app.setApplicationName(name);
    app.setApplicationDisplayName("Aethergate");
    app.setDesktopFileName(name);
    app.setWindowIcon(QIcon(":/art/crystal.png"));
    QQuickStyle::setStyle("Basic");

    Backend backend;
    qmlRegisterSingletonInstance("Aethergate.Native", 1, 0, "Backend", &backend);
    qmlRegisterType<Picture>("Aethergate.Native", 1, 0, "Picture");
    QQmlApplicationEngine engine;
    engine.addImageProvider("artwork", new Artwork);
    QObject::connect(&backend, &Backend::ready, &engine, [&] {
        engine.loadData(root.toUtf8(), QUrl("qrc:/ui/Entry.qml"));
        if (engine.rootObjects().isEmpty())
            app.exit(1);
    }, Qt::QueuedConnection);
    QTimer timer;
    QObject::connect(&timer, &QTimer::timeout, &backend, &Backend::tick);
    timer.start(1000);
    backend.initialize(offline, drafts);
    return app.exec();
}
