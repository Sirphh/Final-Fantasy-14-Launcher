import QtQuick

PressButton {
    id: button
    property bool primary: false
    property int size: primary ? 15 : 13
    property color ink: primary ? App.accentInk : App.theme.ink
    implicitHeight: Math.max(primary ? 44 : 32, implicitContentHeight)
    horizontalPadding: 13
    fill: primary ? App.accent : App.theme.raised
    hoverFill: primary ? App.accentHover : App.theme.hover
    edge: primary ? "transparent" : App.theme.rule
    focusEdge: primary ? "transparent" : App.accent
    contentItem: LabelText {
        text: button.text
        size: button.size
        font.weight: button.primary ? App.strong : Font.Normal
        color: button.ink
        elide: Text.ElideRight
        horizontalAlignment: Text.AlignHCenter
        verticalAlignment: Text.AlignVCenter
    }
    Ring { around: button; visible: button.primary && button.visualFocus }
}
