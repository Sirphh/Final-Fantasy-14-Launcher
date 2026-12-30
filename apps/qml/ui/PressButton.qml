import QtQuick
import QtQuick.Controls

// Platform themes may only map Space to buttons. Accept Enter everywhere.
AbstractButton {
    id: control
    hoverEnabled: true
    focusPolicy: Qt.StrongFocus
    Keys.onReturnPressed: event => { if (!event.isAutoRepeat) control.click() }
    Keys.onEnterPressed: event => { if (!event.isAutoRepeat) control.click() }
}
