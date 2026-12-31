import QtQuick
import QtQuick.Controls

// Text in the middle of lines that are 1.618 times its size, unless `line` says
// otherwise. Whole pixels keep the letters sharp.
Label {
    id: label
    property int size: 14
    property real line: size * 1.618
    property bool muted: false
    readonly property int pitch: Math.round(line)
    // Qt leaves all the extra room of a line below its text, except where it
    // centers the text itself. Letters taller than their line add to the height.
    readonly property bool raised: verticalAlignment === Text.AlignTop
    readonly property int drop: raised ? Math.round((pitch - metrics.height) / 2) : 0
    textFormat: Text.PlainText
    font.pixelSize: size
    color: muted ? App.theme.muted : App.theme.ink
    lineHeight: pitch
    lineHeightMode: Text.FixedHeight
    topPadding: drop
    bottomPadding: raised ? Math.min(0, pitch - Math.ceil(metrics.height)) - drop : 0
    FontMetrics { id: metrics; font: label.font }
}
