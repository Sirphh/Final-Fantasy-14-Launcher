import QtQuick

// An icon from the path data of a 24 × 24 picture.
Item {
    id: glyph
    property string path: ""
    property color color: App.theme.ink
    property real size: 16
    // Window pixels for each of the item's own. A smaller interface keeps its
    // strokes 1.4 of them wide, as thinner ones all but vanish.
    property real density: App.zoom
    implicitWidth: size
    implicitHeight: size
    Canvas {
        id: canvas
        width: Math.ceil(glyph.size * glyph.density)
        height: width
        scale: glyph.size / width
        transformOrigin: Item.TopLeft
        onPaint: {
            const context = getContext("2d")
            context.reset()
            context.scale(width / 24, width / 24)
            context.lineWidth = Math.min(1.9 / App.zoom, Math.max(1.9, 1.4 * 24 / width))
            context.lineCap = "round"
            context.lineJoin = "round"
            context.strokeStyle = glyph.color
            context.path = glyph.path
            context.stroke()
        }
    }
    onColorChanged: canvas.requestPaint()
    onPathChanged: canvas.requestPaint()
}
