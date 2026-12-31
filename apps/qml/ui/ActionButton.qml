import QtQuick

PressButton {
    id: button
    property bool primary: false
    property int size: primary ? 15 : 13
    property color ink: primary ? App.theme.primaryInk : App.theme.ink
    implicitHeight: Math.max(primary ? 44 : 32, implicitContentHeight)
    horizontalPadding: 13
    fill: App.theme.raised
    hoverFill: primary ? App.theme.primaryTop : App.theme.hover
    edge: primary ? App.theme.primaryTop : App.theme.rule
    focusEdge: primary ? App.theme.primaryInk : App.theme.focus
    contentItem: LabelText {
        text: button.text
        size: button.size
        font.weight: button.primary ? App.strong : Font.Normal
        color: button.ink
        elide: Text.ElideRight
        horizontalAlignment: Text.AlignHCenter
        verticalAlignment: Text.AlignVCenter
    }
    Rectangle {
        parent: button.background
        anchors.fill: parent
        anchors.margins: App.hair
        visible: button.primary && !button.hovered
        radius: button.radius - 1
        gradient: Gradient {
            GradientStop { position: 0; color: App.theme.primaryTop }
            GradientStop { position: 1; color: App.theme.primaryBottom }
        }
    }
}
