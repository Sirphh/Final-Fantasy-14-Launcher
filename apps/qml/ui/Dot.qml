import QtQuick

Rectangle {
    id: dot
    property real size: 7
    /// A line around the edge.
    property color rim: "transparent"
    property real rimWidth: App.hair
    implicitWidth: size
    implicitHeight: size
    radius: size / 2
    Rectangle {
        anchors.fill: parent
        visible: dot.rim.a > 0
        radius: dot.radius
        color: "transparent"
        border.width: dot.rimWidth
        border.color: dot.rim
        border.pixelAligned: false
    }
}
