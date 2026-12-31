import QtQuick
import QtQuick.Window

// Moves the window, like the title bar that Aethergate goes without on Linux.
Item {
    id: area
    enabled: App.linux
    DragHandler {
        target: null
        dragThreshold: 3
        onActiveChanged: if (active) area.Window.window.startSystemMove()
    }
    TapHandler {
        gesturePolicy: TapHandler.DragThreshold
        onDoubleTapped: {
            const window = area.Window.window
            if (window.visibility === Window.Maximized) window.showNormal()
            else window.showMaximized()
        }
    }
}
