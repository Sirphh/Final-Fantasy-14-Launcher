import QtQuick
import QtQuick.Layouts

// How far a character has come: [reached, needed].
Rectangle {
    property var counts: null
    visible: !!counts
    Layout.fillWidth: true
    implicitHeight: 6
    radius: 3
    color: App.theme.raised
    Rectangle {
        width: parent.width * App.frame.clamp((parent.counts?.[0] ?? 0) / Math.max(1, parent.counts?.[1] ?? 1), 0, 1)
        height: parent.height
        radius: 3
        color: App.theme.accent
    }
}
