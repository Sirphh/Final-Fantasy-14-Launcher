import QtQuick
import QtQuick.Controls
import QtQuick.Templates as T

// The template has no scroll bars. Qt 6.4 keeps those of its style beside the one here,
// and they show near the edge.
T.ScrollView {
    id: scroll
    /// How far the scroll bar stands outside, for pages with free room beside them.
    property real outside: 0
    padding: 0
    contentWidth: availableWidth
    ScrollBar.vertical: ScrollBar {
        id: bar
        parent: scroll
        x: scroll.width - width + scroll.outside
        height: scroll.height
        // Lengths at another interface size may round to a hair more than fits.
        policy: scroll.contentHeight > scroll.height + 1 ? ScrollBar.AsNeeded : ScrollBar.AlwaysOff
        contentItem: Rectangle {
            implicitWidth: 6
            radius: 3
            color: App.theme.muted
            // Shows while the page moves or the pointer is there.
            opacity: bar.active || bar.hovered ? 0.7 : 0
            Behavior on opacity { NumberAnimation { duration: 250 } }
        }
    }
    // Clipping the view itself would hide a scroll bar that stands outside.
    Component.onCompleted: contentItem.clip = true
}
