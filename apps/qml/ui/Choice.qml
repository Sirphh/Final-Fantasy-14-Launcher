import QtQuick
import QtQuick.Layouts

// One of the options for a setting, or something that is on or off.
PressButton {
    id: choice
    property bool selected: false
    property color swatch: "transparent"
    Layout.fillWidth: true
    Layout.preferredWidth: 1
    Accessible.role: Accessible.RadioButton
    Accessible.checked: selected
    implicitHeight: 34
    // The label may come closer to the edges before it is cut short.
    horizontalPadding: 4
    fill: selected ? App.selected : App.theme.raised
    hoverFill: App.theme.hover
    edge: selected ? App.accent : App.theme.rule
    contentItem: Item {
        implicitWidth: label.implicitWidth + (dot.visible ? 19 : 0) + 10
        implicitHeight: label.implicitHeight
        Row {
            anchors.centerIn: parent
            spacing: 8
            LabelText {
                id: label
                width: Math.min(implicitWidth, choice.availableWidth - (dot.visible ? 19 : 0))
                text: choice.text
                size: 13
                color: choice.selected ? App.theme.ink : App.theme.muted
                elide: Text.ElideRight
            }
            Dot {
                id: dot
                anchors.verticalCenter: parent.verticalCenter
                visible: choice.swatch.a > 0
                size: 11
                color: choice.swatch
                rim: App.theme.muted
            }
        }
    }
}
