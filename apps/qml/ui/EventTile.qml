import QtQuick
import Aethergate.Native 1.0

// A seasonal event, or a permanent feature of the game, in mockup pixels.
PressButton {
    id: tile
    /// The event, if there is one for this tile.
    property var feature: null
    property string label: feature ? "Event" : ""
    property string url: feature?.url ?? ""
    property string art: feature?.image ?? ""
    readonly property color ground: "#0a0f19"
    readonly property real hair: 1 / density
    density: App.zoom * App.frame.scale
    text: feature?.title ?? ""
    hint: text
    padding: 0
    radius: 8
    fill: ground
    Accessible.role: Accessible.Link
    contentItem: Item {
        Picture {
            anchors.fill: parent
            anchors.margins: tile.hair
            source: tile.art
            keep: Qt.point(0.5, 0.2)
            radius: tile.radius - 1
            density: tile.density
        }
        Rectangle {
            anchors.fill: parent
            radius: tile.radius
            gradient: Gradient {
                orientation: Gradient.Horizontal
                GradientStop { position: 0; color: Qt.alpha(tile.ground, 0.96) }
                GradientStop { position: 1; color: Qt.alpha(tile.ground, 0.25) }
            }
            border.width: tile.hair
            border.pixelAligned: false
            border.color: tile.visualFocus ? App.theme.focus : tile.hovered ? App.theme.link : Qt.alpha(App.theme.rule, 0.5)
        }
        Column {
            x: 19
            // Two lines of text sit a little above the middle.
            y: Math.min(22, Math.max(10, (parent.height - 60) / 2)) + 1
            width: parent.width - 38
            LabelText {
                text: tile.label
                size: 13
                line: 16
                color: "#f3f5fb"
            }
            LabelText {
                width: parent.width
                text: tile.text
                font.family: App.homeSerif
                font.weight: Font.Bold
                size: 18
                line: 20
                color: "#f3f5fb"
                wrapMode: Text.Wrap
                maximumLineCount: 2
                elide: Text.ElideRight
            }
        }
    }
    onClicked: App.open(url)
}
