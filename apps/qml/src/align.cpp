#include "aethergate-qml/src/align.h"
#include "aethergate-qml/src/paint.h"
#include <QHash>
#include <QMatrix4x4>
#include <QQuickItem>
#include <QQuickWindow>
#include <cmath>

namespace {
/// Moves and stretches an item by less than a pixel. Bindings, layouts and neighbors
/// don't notice.
class Nudge final : public QQuickTransform {
public:
    static void set(QQuickItem *item, QPointF shift, QPointF stretch = {1, 1}) {
        auto *nudge = nudges().value(item);
        const QPointF before = nudge ? nudge->m_shift : QPointF();
        const QPointF length = nudge ? nudge->m_stretch : QPointF(1, 1);
        // A wide item magnifies a difference in its stretch.
        if (same(shift, before, 1e-4) && same(stretch, length, 1e-6))
            return;
        if (!nudge)
            nudge = new Nudge(item);
        nudge->m_shift = shift;
        nudge->m_stretch = stretch;
        nudge->update();
    }
    ~Nudge() override { nudges().remove(m_item); }
    void applyTo(QMatrix4x4 *matrix) const override {
        matrix->translate(m_shift.x(), m_shift.y());
        matrix->scale(m_stretch.x(), m_stretch.y());
    }

private:
    explicit Nudge(QQuickItem *item) : QQuickTransform(item), m_item(item) {
        nudges().insert(item, this);
        appendToItem(item);
    }
    static QHash<const QQuickItem *, Nudge *> &nudges() {
        static QHash<const QQuickItem *, Nudge *> all;
        return all;
    }
    static bool same(QPointF a, QPointF b, qreal trace) {
        return std::abs(a.x() - b.x()) < trace && std::abs(a.y() - b.y()) < trace;
    }

    const QQuickItem *m_item;
    QPointF m_shift;
    QPointF m_stretch{1, 1};
};

/// The nearest whole number. Halves go down, also where they are off by a trace, so
/// that things in the same place stay together.
qreal whole(qreal value) {
    return std::floor(value + 0.499);
}

/// How far something moves in one direction, and how much longer it gets.
struct Fit {
    qreal shift;
    qreal stretch;
    Fit(qreal start, qreal length, qreal room) : shift(whole(start) - start), stretch(qMax(1.0, room) / length) {}
};

/// The length of a box. Lines and round things keep theirs. Of others both ends move,
/// so that neighbors still meet.
qreal room(qreal start, qreal length, bool keep) {
    return keep || length < 4 ? whole(length) : whole(start + length) - whole(start);
}

/// `parent` leads from the parent of the item to pixels of the screen, and `density` of
/// them are one of the window.
void place(QQuickItem *item, const QTransform &parent, qreal density) {
    const qreal wide = parent.m11(), high = parent.m22();
    const QPointF corner = parent.map(item->position());
    if (item->inherits("QQuickText") || item->inherits("QQuickTextInput")) {
        const qreal line = corner.y() + item->baselineOffset() * high;
        Nudge::set(item, {0, (whole(line) - line) / high});
        return;
    }
    const qreal width = item->width() * item->scale() * wide, height = item->height() * item->scale() * high;
    if (width <= 0 || height <= 0)
        return;
    const auto fit = [&](qreal wideRoom, qreal highRoom) {
        const Fit x(corner.x(), width, wideRoom), y(corner.y(), height, highRoom);
        Nudge::set(item, {x.shift / wide, y.shift / high}, {x.stretch, y.stretch});
    };
    if (item->inherits("QQuickCanvasItem")) {
        // Qt paints it on a picture of this size.
        fit(qRound(item->width() * density), qRound(item->height() * density));
    } else if (const bool box = item->inherits("QQuickRectangle"); (box || qobject_cast<Picture *>(item)) && item->scale() == 1) {
        const bool round = box && item->property("radius").toReal() * 2 >= qMin(item->width(), item->height()) - 0.01;
        fit(room(corner.x(), width, round), room(corner.y(), height, round));
    }
}

void align(QQuickItem *parent, qreal density) {
    const auto children = parent->childItems();
    if (children.isEmpty())
        return;
    const auto transform = parent->itemTransform(nullptr, nullptr) * QTransform::fromScale(density, density);
    // Nothing that is turned has a place on whole pixels.
    if (transform.type() > QTransform::TxScale)
        return;
    for (auto *child : children) {
        if (!child->isVisible())
            continue;
        place(child, transform, density);
        align(child, density);
    }
}
}

void align(QQuickWindow *window) {
    align(window->contentItem(), window->effectiveDevicePixelRatio());
}
