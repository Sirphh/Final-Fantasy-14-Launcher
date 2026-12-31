import QtQuick
import QtQuick.Controls

// The interface size. Resizing moves the bar out from under the pointer, so a
// drag only shows the new size and letting go applies it.
Control {
    id: bar
    readonly property int smallest: App.cfg.smallestSize
    readonly property int standard: App.cfg.fullSize
    /// A size that is still being saved. The bar would jump back meanwhile.
    property int pending: 0
    property real drag: -1
    readonly property int chosen: pending || App.cfg.interfaceSize
    readonly property int size: drag < 0 ? chosen : Math.round(smallest + drag * (standard - smallest))
    readonly property real at: drag < 0 ? (chosen - smallest) / (standard - smallest) : drag

    function choose(percent) {
        const size = App.frame.clamp(percent, smallest, standard)
        drag = -1
        if (size === chosen)
            return
        pending = size
        App.send("interfaceSize", size)
    }
    Connections {
        target: App
        function onStateChanged() { if (!App.state.saving) bar.pending = 0 }
    }

    implicitHeight: 32
    leftPadding: 9
    rightPadding: 9
    // At both ends the knob lines up with the text above.
    enabled: App.canEdit
    opacity: enabled ? 1 : 0.55
    focusPolicy: Qt.StrongFocus
    Accessible.role: Accessible.Slider
    Accessible.name: "Interface size, " + size + "%"
    background: Rectangle {
        x: -4
        width: bar.width + 8
        radius: 6
        color: "transparent"
        border.width: App.hair
        border.pixelAligned: false
        border.color: bar.visualFocus ? App.theme.focus : "transparent"
    }
    contentItem: Item {
        Rectangle {
            id: track
            anchors.verticalCenter: parent.verticalCenter
            width: parent.width
            height: 6
            radius: 3
            color: App.theme.rule
            Rectangle {
                width: parent.width * bar.at
                height: parent.height
                radius: 3
                color: App.theme.play
            }
            Rectangle {
                objectName: "knob"
                x: parent.width * bar.at - 9
                y: -6
                width: 18
                height: 18
                radius: 9
                color: App.theme.play
                border.color: App.theme.playEdge
                border.width: 2
                border.pixelAligned: false
            }
        }
        MouseArea {
            function under(x) {
                return App.frame.clamp((x - 9) / track.width, 0, 1)
            }
            x: -9
            width: parent.width + 18
            height: parent.height
            cursorShape: Qt.PointingHandCursor
            preventStealing: true
            onPressed: mouse => {
                bar.forceActiveFocus(Qt.MouseFocusReason)
                bar.drag = under(mouse.x)
            }
            onPositionChanged: mouse => { if (bar.drag >= 0) bar.drag = under(mouse.x) }
            onReleased: if (bar.drag >= 0) bar.choose(bar.size)
            onCanceled: bar.drag = -1
        }
    }
    Keys.onShortcutOverride: event => { event.accepted = event.key === Qt.Key_Escape && drag >= 0 }
    Keys.onPressed: event => {
        switch (event.key) {
        case Qt.Key_Left: case Qt.Key_Down: choose(chosen - 5); break
        case Qt.Key_Right: case Qt.Key_Up: choose(chosen + 5); break
        case Qt.Key_Home: choose(smallest); break
        case Qt.Key_End: choose(standard); break
        case Qt.Key_Escape: drag = -1; break
        default: return
        }
        event.accepted = true
    }
}
