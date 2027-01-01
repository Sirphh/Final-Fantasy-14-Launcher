import QtQuick
import Aethergate.Native 1.0

// A picture of the patch notes.
Item {
    id: place
    required property bool missing
    /// Empty while it loads. Most of the Lodestone's pictures have the size that keeps its place.
    required property var art
    readonly property var size: art ?? { source: "", width: 530, height: 298 }
    readonly property real wide: Math.max(1, Math.min(size.width, 530, width))
    implicitHeight: missing ? none.height : 8 + Math.round(size.height * wide / size.width)
    LabelText { id: none; visible: place.missing; text: "This picture is unavailable."; size: 12; muted: true }
    Rectangle {
        visible: !place.missing && !picture.ready
        anchors.fill: picture
        radius: 6
        color: App.theme.raised
    }
    Picture {
        id: picture
        visible: !place.missing
        y: 4
        width: place.wide
        height: place.height - 8
        radius: 6
        source: place.size.source
        density: App.zoom
    }
}
