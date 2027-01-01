pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Window

// Aethergate draws its own title bar on Linux.
Row {
    id: buttons
    property real cell: 34
    property real size: 18
    property string minimize: "M4 12h16"
    property color color: App.theme.ink
    property color focusEdge: App.accent
    property real density: App.zoom
    readonly property var actions: [["Minimize", minimize], ["Maximize or restore", "M5 5h14v14H5z"], ["Close", "M5 5l14 14M19 5L5 19"]]
    visible: App.linux && Window.visibility !== Window.FullScreen
    Repeater {
        model: 3
        PressButton {
            id: button
            required property int index
            objectName: ["minimize", "maximize", "close"][index]
            width: whole(buttons.cell)
            height: width
            padding: 0
            density: buttons.density
            text: buttons.actions[index][0]
            hint: text
            hoverFill: index === 2 ? "#b23643" : Qt.alpha(buttons.color, 0.14)
            focusEdge: buttons.focusEdge
            contentItem: Item {
                Glyph {
                    x: button.whole((parent.width - width) / 2)
                    y: x
                    path: buttons.actions[button.index][1]
                    size: buttons.size
                    color: buttons.color
                    density: buttons.density
                }
            }
            onClicked: {
                const window = Window.window
                if (index === 0) window.showMinimized()
                else if (index === 2) window.close()
                else if (window.visibility === Window.Maximized) window.showNormal()
                else window.showMaximized()
            }
        }
    }
}
