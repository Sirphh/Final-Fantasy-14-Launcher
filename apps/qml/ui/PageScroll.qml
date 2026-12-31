import QtQuick
import QtQuick.Controls
import QtQuick.Templates as T

// The template has no scroll bars. Qt 6.4 keeps those of its style beside the one here,
// and they show near the edge.
T.ScrollView {
    id: scroll
    /// How far the scroll bar stands outside, for pages with free room beside them.
    property real outside: 0
    readonly property Flickable view: contentItem as Flickable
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
            opacity: moved.running || bar.pressed || bar.hovered ? 0.7 : 0
            Behavior on opacity { NumberAnimation { duration: 250 } }
        }
    }
    Component.onCompleted: {
        // Clipping this item would hide a scroll bar that stands outside.
        view.clip = true
        view.boundsBehavior = Flickable.StopAtBounds
    }

    /// Go to this height at once, or as near as the page allows.
    function show(y) {
        glide.stop()
        view.contentY = reach(y)
    }
    function reach(y) {
        return Math.max(0, Math.min(App.frame.whole(y), view.contentHeight - view.height))
    }
    // Each step of a mouse wheel goes equally far. Qt makes quick steps longer, in every
    // version by another amount. It follows touchpads well, whose turns have phases.
    // This is no child of the page: the first child creates the view, and a scroll bar
    // that comes later doesn't follow it.
    readonly property MouseArea wheel: MouseArea {
        parent: scroll
        anchors.fill: parent
        anchors.rightMargin: -scroll.outside
        acceptedButtons: Qt.NoButton
        onWheel: event => {
            const steps = event.angleDelta.y / 120
            event.accepted = steps !== 0 && event.phase === Qt.NoScrollPhase
            if (!event.accepted) return
            glide.to = scroll.reach((glide.running ? glide.to : scroll.view.contentY) - steps * 24 * Application.styleHints.wheelScrollLines)
            glide.restart()
        }
        NumberAnimation {
            id: glide
            target: scroll.view
            property: "contentY"
            duration: 140
            easing.type: Easing.OutQuad
        }
        Timer { id: moved; interval: 600 }
        Connections {
            target: scroll.view
            function onContentYChanged() { moved.restart() }
        }
    }
}
