import QtQuick
import QtQuick.Controls

ScrollView {
    id: scroll
    clip: true
    background: Rectangle { color: App.theme.canvas }
    contentWidth: availableWidth
    ScrollBar.horizontal.policy: ScrollBar.AlwaysOff
    ScrollBar.vertical: ScrollBar {
        id: bar
        policy: ScrollBar.AsNeeded
        contentItem: Rectangle {
            implicitWidth: 7
            radius: 4
            color: App.theme.muted
            opacity: bar.active || bar.hovered ? 0.8 : 0.35
        }
    }
}
