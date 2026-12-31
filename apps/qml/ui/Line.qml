import QtQuick
import QtQuick.Layouts

// One pixel of the window at any interface size. A layout would round the
// height up, so the line only stands in the room it takes.
Item {
    Layout.fillWidth: true
    implicitHeight: 1
    Rectangle { width: parent.width; height: App.hair; color: App.theme.rule }
}
