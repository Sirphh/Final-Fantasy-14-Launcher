pragma ComponentBehavior: Bound
import QtQuick

// Switches between the arrangements of Home.
Rectangle {
    id: picker
    implicitHeight: 48
    color: App.theme.surface
    Row {
        x: App.frame.padding
        height: parent.height
        spacing: 8
        Cap { anchors.verticalCenter: parent.verticalCenter; text: "LAYOUT DRAFTS"; rightPadding: 8 }
        Repeater {
            model: ["Classic", "Play First", "News Desk", "Compact Console"]
            ActionButton {
                required property string modelData
                required property int index
                readonly property bool chosen: App.draft === index
                objectName: "draft" + index
                anchors.verticalCenter: parent?.verticalCenter
                text: modelData
                fill: chosen ? App.selected : App.theme.raised
                edge: chosen ? App.accent : App.theme.rule
                Accessible.role: Accessible.RadioButton
                Accessible.checked: chosen
                onClicked: {
                    App.draft = index
                    App.go("Home")
                }
            }
        }
    }
    Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: App.hair; color: App.theme.rule }
}
