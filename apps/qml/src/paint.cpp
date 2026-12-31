#include "aethergate-qml/src/bridge.cxxqt.h"
#include "aethergate-qml/src/paint.h"
#include <QCache>
#include <QCoreApplication>
#include <QImageReader>
#include <QPainter>
#include <QPainterPath>
#include <QPointer>
#include <QQuickWindow>
#include <QThreadPool>

namespace {
/// Wider than any of these pictures gets, also on a dense screen.
constexpr int WIDEST = 1800;

QImage decode(const QUrl &source) {
    QImageReader reader(QLatin1Char(':') + source.path());
    QImage image = reader.read();
    if (image.width() > WIDEST)
        image = image.scaledToWidth(WIDEST, Qt::SmoothTransformation);
    return drawable(std::move(image));
}

/// Pages are built again on every visit, so keep the bundled pictures they showed last.
/// Used by the interface thread only and measured in KiB.
QCache<QUrl, QImage> &recent() {
    static QCache<QUrl, QImage> cache(48 * 1024);
    return cache;
}
}

QImage drawable(QImage image) {
    return std::move(image).convertToFormat(QImage::Format_ARGB32_Premultiplied);
}

QImage share(const QImage &image) {
    return image;
}

Picture::Picture(QQuickItem *parent) : QQuickPaintedItem(parent) {}

void Picture::setSource(const QUrl &source) {
    if (m_source == source)
        return;
    m_source = source;
    Q_EMIT sourceChanged();
    // The launcher keeps its own pictures decoded.
    if (source.scheme() == QLatin1String("image")) {
        show(pixels(source.path().mid(1).toULongLong()));
        return;
    }
    if (const auto *image = recent().object(source)) {
        show(*image);
        return;
    }
    show({});
    if (source.isEmpty())
        return;
    QThreadPool::globalInstance()->start([source, item = QPointer(this)] {
        const auto image = decode(source);
        QMetaObject::invokeMethod(QCoreApplication::instance(), [source, image, item] {
            if (!image.isNull())
                recent().insert(source, new QImage(image), qMax<qsizetype>(1, image.sizeInBytes() / 1024));
            if (item && item->source() == source)
                item->show(image);
        }, Qt::QueuedConnection);
    });
}

void Picture::show(const QImage &image) {
    const bool before = ready();
    m_image = image;
    m_fitted = {};
    if (ready() != before)
        Q_EMIT readyChanged();
    update();
}

void Picture::refit() {
    setTextureSize((size() * m_density).toSize());
    update();
}

void Picture::setKeep(const QPointF &keep) {
    if (m_keep == keep)
        return;
    m_keep = keep;
    Q_EMIT keepChanged();
    update();
}

void Picture::setReach(qreal reach) {
    if (reach <= 0 || qFuzzyCompare(m_reach, reach))
        return;
    m_reach = reach;
    Q_EMIT reachChanged();
    update();
}

void Picture::setRadius(qreal radius) {
    if (qFuzzyCompare(1 + m_radius, 1 + radius))
        return;
    m_radius = radius;
    Q_EMIT radiusChanged();
    update();
}

void Picture::setRoundBottom(bool round) {
    if (m_roundBottom == round)
        return;
    m_roundBottom = round;
    Q_EMIT roundBottomChanged();
    update();
}

void Picture::setDensity(qreal density) {
    if (density <= 0 || qFuzzyCompare(m_density, density))
        return;
    m_density = density;
    Q_EMIT densityChanged();
    refit();
}

void Picture::geometryChange(const QRectF &now, const QRectF &before) {
    QQuickPaintedItem::geometryChange(now, before);
    if (now.size() != before.size())
        refit();
}

void Picture::itemChange(ItemChange change, const ItemChangeData &data) {
    QQuickPaintedItem::itemChange(change, data);
    if (change == ItemDevicePixelRatioHasChanged)
        update();
}

void Picture::paint(QPainter *painter) {
    if (m_image.isNull() || width() <= 0 || height() <= 0)
        return;
    // Scale once, to the pixels of the screen. Painting a large picture into a
    // small item directly would fray it.
    const qreal unit = m_density * (window() ? window()->effectiveDevicePixelRatio() : 1);
    const QSizeF room = QSizeF(width(), height() * m_reach) * unit;
    const QSize fitted = QSizeF(m_image.size()).scaled(room, Qt::KeepAspectRatioByExpanding).toSize();
    if (m_fitted.size() != fitted)
        m_fitted = m_image.scaled(fitted, Qt::IgnoreAspectRatio, Qt::SmoothTransformation);
    const QPointF spare((room.width() - fitted.width()) * m_keep.x(),
                        (room.height() - fitted.height()) * m_keep.y());
    QBrush picture(m_fitted);
    picture.setTransform(QTransform::fromScale(1 / unit, 1 / unit).translate(spare.x(), spare.y()));

    QPainterPath outline;
    if (m_roundBottom) {
        outline.addRoundedRect(boundingRect(), m_radius, m_radius);
    } else {
        // Leave the lower corners outside the item.
        outline.addRoundedRect(boundingRect().adjusted(0, 0, 0, m_radius), m_radius, m_radius);
        QPainterPath box;
        box.addRect(boundingRect());
        outline &= box;
    }
    painter->setRenderHints(QPainter::Antialiasing | QPainter::SmoothPixmapTransform);
    painter->fillPath(outline, picture);
}
