import QtQuick

// Marks the keyboard focus of a button that the accent fills, where a border in the
// same color would not show.
Rectangle {
    required property PressButton around
    parent: around.background
    z: -1
    anchors.fill: parent
    anchors.margins: -4
    radius: around.radius + 4
    color: App.theme.surface
    border.width: 2
    border.pixelAligned: false
    border.color: App.accent
}
