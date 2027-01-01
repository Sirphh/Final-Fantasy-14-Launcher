import QtQuick

// The geometry of Home, and of the header and the artwork on every page, in
// interface pixels. docs/home-design.md explains the values. The wide
// arrangement is measured from the 1280 × 800 mockup, the tall one from
// 960 × 1080.
QtObject {
    id: frame
    required property real width
    required property real height
    /// The interface size setting, 1 at 100%.
    required property real zoom
    required property bool light

    readonly property bool wide: width >= 1000 && width >= height * 1.15
    // 1 at the mockup sizes. Larger windows enlarge the whole composition, and
    // the interface size setting shrinks the result.
    readonly property real scale: clamp(Math.min(width / (wide ? 1280 : 960), height / (wide ? 800 : 1080)) * zoom, 1, 1.5)
    readonly property real header: whole(144 * scale)

    // These are in mockup pixels, which Home scales by `scale`.
    readonly property real body: height / scale - 144 - 32
    readonly property real free: body - 63
    readonly property real tallTile: clamp(free - 187 - news(4), 80, 128)
    readonly property int newsRows: fits(4) ? 4 : fits(3) ? 3 : 2
    // The two tiles together stand 6 px taller than News in the wide arrangement.
    readonly property real panels: news(newsRows) + (wide ? 6 : 16 + tallTile)
    readonly property real tile: wide ? (panels - 14) / 2 : tallTile
    // The expansion title gives way first in a short window.
    readonly property real title: wide ? clamp((body - panels - 16) / 231, 0.6, 1) : clamp((free + 16 - panels) / 231, 0.8, 1)

    // Where the artwork ends on Home, and where it starts to fade. Dark text on
    // a half-faded picture is hard to read, so the Light theme ends it above the
    // panels.
    readonly property real lightEnd: height - (32 + panels + 8) * scale
    readonly property int art: Math.round(light ? lightEnd : height * (wide ? 0.9 : 0.722))
    readonly property int fade: Math.round(light ? lightEnd - (wide ? height * 0.1 : 24 * scale) : height * (wide ? 0.5 : 0.45))
    // The height that the picture covers. Some have a copyright line printed along their
    // bottom edge. The long fade of the dark themes hides it, and Light cuts it off.
    readonly property int picture: light ? Math.round(lightEnd / 0.96) : art

    // The same on the other pages. The Light theme is done with the artwork
    // before the page starts, which is 20 px below the header at least.
    readonly property real pageFade: header * (light ? 1 : 0.2)
    readonly property real pageEnd: light ? header + Math.min(gap, 20) : Math.max(height * 0.5, header * 2.2)

    // Proportions of the other pages come from the window itself, so a smaller
    // interface shrinks them too and the page gets the room that frees up.
    readonly property real padding: whole(clamp(width * zoom * 0.016, 12, 32))
    readonly property real gap: whole(clamp(width * zoom * 0.02, 14, 36))
    readonly property real rail: whole(clamp(width * zoom * 0.23, 254, 420))
    readonly property real content: width - 2 * padding - gap - rail

    function clamp(value, low, high) {
        return Math.min(high, Math.max(low, value))
    }
    /// The nearest length that is whole pixels of the window, for sharp lines. Inside
    /// something scaled, `factor` tells by how much.
    function whole(length, factor = 1) {
        return Math.round(length * zoom * factor) / (zoom * factor)
    }
    function news(rows) {
        return 52 + 39 * rows
    }
    function fits(rows) {
        return wide ? body - news(rows) - 6 >= 155 : free - tallTile - news(rows) >= 187
    }
}
