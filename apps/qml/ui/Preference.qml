import QtQuick
import QtQuick.Layouts

// A setting that is on or off. The whole row flips the switch.
PressButton {
    id: toggle
    required property string key
    required property string label
    readonly property bool on: key === "content.showOnHome" ? App.content.showOnHome : App.cfg[key]
    text: label
    Accessible.role: Accessible.CheckBox
    Accessible.checkable: true
    Accessible.checked: on
    Layout.fillWidth: true
    implicitHeight: Math.max(36, words.implicitHeight)
    implicitWidth: 200
    padding: 0
    // Room for the hover fill, without moving the text.
    leftInset: -8
    rightInset: -8
    enabled: App.canEdit
    hoverFill: App.theme.hover
    contentItem: Item {
        LabelText {
            id: words
            anchors.verticalCenter: parent.verticalCenter
            width: parent.width - 50
            text: toggle.label
            wrapMode: Text.Wrap
        }
        Rectangle {
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            width: 38
            height: 22
            radius: 11
            color: toggle.on ? App.theme.play : App.theme.raised
            border.color: toggle.on ? App.theme.playEdge : App.theme.rule
            border.width: App.hair
            border.pixelAligned: false
            Dot {
                size: 14
                x: toggle.on ? 20 : 4
                anchors.verticalCenter: parent.verticalCenter
                color: toggle.on ? App.theme.primaryInk : App.theme.muted
                Behavior on x { NumberAnimation { duration: 130; easing.type: Easing.OutCubic } }
            }
        }
    }
    onClicked: App.send(key, !on)
}
