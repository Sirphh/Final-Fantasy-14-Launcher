import QtQuick
import QtQuick.Layouts

ActionButton {
    id: toggle
    required property string key
    required property string label
    readonly property bool current: key === "content.showOnHome" ? App.content.showOnHome : App.cfg[key]
    text: label + (current ? " · On" : " · Off")
    Layout.fillWidth: true
    quiet: true
    enabled: App.canEdit
    Accessible.checkable: true
    Accessible.checked: current
    onClicked: App.send(key, !current)
    contentItem: RowLayout {
        spacing: 14
        SetupText { muted: false; text: toggle.label }
        Rectangle {
            implicitWidth: 38
            implicitHeight: 21
            radius: 11
            color: toggle.current ? App.theme.accent : App.theme.rule
            Rectangle {
                x: toggle.current ? 20 : 3
                y: 3; width: 15; height: 15; radius: 8
                color: toggle.current ? App.theme.canvas : App.theme.muted
                Behavior on x { NumberAnimation { duration: 130; easing.type: Easing.OutCubic } }
            }
        }
    }
}
