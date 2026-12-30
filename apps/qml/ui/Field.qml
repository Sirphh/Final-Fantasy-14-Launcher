import QtQuick
import QtQuick.Controls

TextField {
    id: field
    color: App.theme.ink
    placeholderTextColor: App.theme.muted
    selectionColor: App.theme.selected
    selectedTextColor: App.theme.ink
    font.pixelSize: 15
    selectByMouse: true
    padding: 11
    background: Rectangle {
        radius: 7
        color: App.theme.canvas
        border.color: field.activeFocus ? App.theme.focus : App.theme.rule
        border.width: field.activeFocus ? 2 : 1
    }
}
