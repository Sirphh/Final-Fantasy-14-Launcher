pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Window

// The window's edges. They keep their size when the interface shrinks.
Item {
    id: grips
    visible: App.linux && Window.visibility === Window.Windowed
    Repeater {
        model: [
            Qt.TopEdge, Qt.BottomEdge, Qt.LeftEdge, Qt.RightEdge,
            Qt.TopEdge | Qt.LeftEdge, Qt.TopEdge | Qt.RightEdge,
            Qt.BottomEdge | Qt.LeftEdge, Qt.BottomEdge | Qt.RightEdge
        ]
        MouseArea {
            required property int modelData
            readonly property bool atTop: modelData & Qt.TopEdge
            readonly property bool atLeft: modelData & Qt.LeftEdge
            readonly property bool level: modelData & (Qt.TopEdge | Qt.BottomEdge)
            readonly property bool upright: modelData & (Qt.LeftEdge | Qt.RightEdge)
            readonly property bool corner: level && upright
            width: corner ? 10 : upright ? 5 : grips.width
            height: corner ? 10 : level ? 5 : grips.height
            x: atLeft || !upright ? 0 : grips.width - width
            y: atTop || !level ? 0 : grips.height - height
            cursorShape: !corner ? (level ? Qt.SizeVerCursor : Qt.SizeHorCursor)
                : atTop === atLeft ? Qt.SizeFDiagCursor : Qt.SizeBDiagCursor
            onPressed: grips.Window.window.startSystemResize(modelData)
        }
    }
}
