import QtQuick
import QtQuick.Controls

TextField {
    id: field
    color: App.theme.ink
    placeholderTextColor: App.theme.muted
    selectionColor: App.accent
    selectedTextColor: App.accentInk
    font.pixelSize: 14
    selectByMouse: true
    implicitHeight: 36
    padding: 0
    leftPadding: 13
    rightPadding: 13
    verticalAlignment: TextInput.AlignVCenter
    background: Rectangle {
        radius: 2
        color: App.theme.canvas
        border.color: field.activeFocus ? App.accent : App.theme.rule
        border.width: App.hair
        border.pixelAligned: false
    }
}
