import QtQuick

// Explains its content, or what it covers, after a moment under the pointer.
PressButton {
    property alias title: explained.hint
    property alias lines: explained.hintLine
    id: explained
    padding: 0
    focusPolicy: Qt.NoFocus
    down: false
    cursor: Qt.ArrowCursor
    Accessible.ignored: true
}
