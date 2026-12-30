import QtQuick
import QtQuick.Controls

Button {
    id: control
    property bool primary: false
    property bool selected: false
    property bool quiet: false
    hoverEnabled: true
    focusPolicy: Qt.StrongFocus
    Keys.onReturnPressed: event => { if (!event.isAutoRepeat) control.clicked() }
    Keys.onEnterPressed: event => { if (!event.isAutoRepeat) control.clicked() }
    font.pixelSize: 14
    font.weight: primary || selected ? Font.DemiBold : Font.Medium
    padding: 9
    horizontalPadding: 14
    opacity: enabled ? 1 : 0.52
    scale: down ? 0.98 : 1
    Behavior on scale { NumberAnimation { duration: 80 } }
    contentItem: LabelText {
        text: control.text
        font: control.font
        color: control.primary ? App.theme.primaryInk : control.selected || control.quiet ? App.theme.link : App.theme.ink
        elide: Text.ElideRight
        horizontalAlignment: Text.AlignHCenter
        verticalAlignment: Text.AlignVCenter
    }
    background: Rectangle {
        radius: 7
        color: control.hovered ? App.theme.hover : control.selected ? App.theme.selected : control.quiet ? "transparent" : App.theme.raised
        Behavior on color { ColorAnimation { duration: 120 } }
        gradient: control.primary ? primaryFill : null
        Gradient {
            id: primaryFill
            GradientStop { position: 0; color: control.hovered ? Qt.lighter(App.theme.primaryTop, 1.15) : App.theme.primaryTop }
            GradientStop { position: 1; color: App.theme.primaryBottom }
        }
        border.width: control.visualFocus ? 2 : 1
        border.color: control.visualFocus ? App.theme.focus : control.selected || control.primary ? App.theme.accent : control.quiet ? "transparent" : App.theme.rule
    }
}
