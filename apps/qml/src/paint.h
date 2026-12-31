#pragma once
#include <QImage>
#include <QQuickPaintedItem>
#include <QUrl>

/// The picture in the format that Qt draws. It would keep a converted copy of any other.
QImage drawable(QImage image);
/// Another handle to the same pixels.
QImage share(const QImage &image);

/// A picture that covers its item and has round corners. Qt Quick only rounds
/// pictures with shaders, which need another module and a graphics card.
class Picture : public QQuickPaintedItem {
    Q_OBJECT
    Q_PROPERTY(QUrl source READ source WRITE setSource NOTIFY sourceChanged)
    Q_PROPERTY(bool ready READ ready NOTIFY readyChanged)
    /// The part to keep where the picture is cropped, from 0 at its left or top
    /// edge to 1 at the opposite one.
    Q_PROPERTY(QPointF keep MEMBER m_keep WRITE setKeep NOTIFY keepChanged)
    /// How much of its own height the item covers. More than 1 leaves out the
    /// picture's lower part.
    Q_PROPERTY(qreal reach MEMBER m_reach WRITE setReach NOTIFY reachChanged)
    Q_PROPERTY(qreal radius MEMBER m_radius WRITE setRadius NOTIFY radiusChanged)
    Q_PROPERTY(bool roundBottom MEMBER m_roundBottom WRITE setRoundBottom NOTIFY roundBottomChanged)
    /// Window pixels for each of the item's own, where a parent is scaled.
    Q_PROPERTY(qreal density MEMBER m_density WRITE setDensity NOTIFY densityChanged)

public:
    explicit Picture(QQuickItem *parent = nullptr);
    void paint(QPainter *painter) override;

    QUrl source() const { return m_source; }
    void setSource(const QUrl &source);
    bool ready() const { return !m_image.isNull(); }
    void setKeep(const QPointF &keep);
    void setReach(qreal reach);
    void setRadius(qreal radius);
    void setRoundBottom(bool round);
    void setDensity(qreal density);

Q_SIGNALS:
    void sourceChanged();
    void readyChanged();
    void keepChanged();
    void reachChanged();
    void radiusChanged();
    void roundBottomChanged();
    void densityChanged();

protected:
    void geometryChange(const QRectF &now, const QRectF &before) override;
    void itemChange(ItemChange change, const ItemChangeData &data) override;

private:
    void show(const QImage &image);
    void refit();

    QUrl m_source;
    QImage m_image;
    /// The picture at the size it has on screen.
    QImage m_fitted;
    QPointF m_keep{0.5, 0.5};
    qreal m_reach = 1;
    qreal m_radius = 0;
    qreal m_density = 1;
    bool m_roundBottom = true;
};
