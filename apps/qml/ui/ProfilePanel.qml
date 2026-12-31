import QtQuick
import QtQuick.Layouts

// A see-through card on a character's profile.
Rectangle {
    id: panel
    default property alias items: stack.data
    property real inset: 16
    property real side: inset
    property alias spacing: stack.spacing
    implicitHeight: stack.implicitHeight + 2 * inset
    radius: 8
    color: Qt.alpha(App.theme.surface, Qt.color(App.theme.surface).hslLightness === 0 ? 1 : 0.68)
    border.color: Qt.alpha(App.theme.muted, 0.24)
    border.width: App.hair
    border.pixelAligned: false
    ColumnLayout {
        id: stack
        x: panel.side
        y: panel.inset
        width: parent.width - 2 * x
        height: parent.height - 2 * y
        spacing: 8
    }
}
