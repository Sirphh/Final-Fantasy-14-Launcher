import QtQuick
import QtQuick.Window

// Moves the window, like the title bar that Aethergate goes without on Linux.
MouseArea {
    property point start
    // Each press moves the window once. X11 still reports how far the pointer went
    // when the button is released, and a move that starts then never ends.
    property bool moved: false
    enabled: App.linux
    onPressed: mouse => {
        start = Qt.point(mouse.x, mouse.y)
        moved = false
    }
    onPositionChanged: mouse => {
        if (moved || Math.hypot(mouse.x - start.x, mouse.y - start.y) < 4)
            return
        moved = true
        Window.window.startSystemMove()
    }
    onDoubleClicked: {
        const window = Window.window
        if (window.visibility === Window.Maximized) window.showNormal()
        else window.showMaximized()
    }
}
