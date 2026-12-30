pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

Rectangle {
    id: header
    implicitHeight: width >= 920 ? 70 : 56
    color: "#0b111f"
    readonly property bool small: width < 840
    Image {
        anchors.fill: parent
        fillMode: Image.PreserveAspectCrop
        clip: true
        source: "qrc:/art/crystarium.jpg"
        opacity: 0.4
        asynchronous: true
    }
    Rectangle {
        anchors.fill: parent
        gradient: Gradient {
            orientation: Gradient.Horizontal
            GradientStop { position: 0; color: "#ff0b111e" }
            GradientStop { position: 0.57; color: "#bc101a29" }
            GradientStop { position: 1; color: "#56161d2e" }
        }
    }
    RowLayout {
        anchors.fill: parent
        anchors.leftMargin: header.small ? 10 : 24
        anchors.rightMargin: header.small ? 10 : 24
        spacing: header.small ? 2 : 10
        Image {
            Layout.preferredWidth: 34
            Layout.preferredHeight: 38
            fillMode: Image.PreserveAspectFit
            source: "qrc:/art/crystal.png"
        }
        LabelText {
            text: "Aethergate"
            font.family: "serif"
            size: 23
            color: "white"
            visible: !header.small || App.wizard
            Layout.rightMargin: 20
        }
        Repeater {
            model: App.wizard ? [] : [["Home","Home"],["News","News"],["Patches","Patch Notes"],["Worlds","Worlds"],["Character","Character"],["Settings","Settings"]]
            PressButton {
                id: tab
                required property var modelData
                property bool chosen: App.page === modelData[0] || (modelData[0] === "Settings" && ["Manage","GameSettings","Activity"].includes(App.page))
                objectName: "nav" + modelData[0]
                enabled: !(App.state.play.active && modelData[0] === "Character")
                Layout.fillHeight: true
                Layout.preferredWidth: label.implicitWidth + (header.small ? 17 : 24)
                hoverEnabled: true
                text: modelData[1]
                onClicked: App.go(modelData[0])
                contentItem: LabelText {
                    id: label
                    text: tab.text
                    font.weight: tab.chosen ? Font.DemiBold : Font.Medium
                    size: header.small ? 13 : 15
                    horizontalAlignment: Text.AlignHCenter
                    verticalAlignment: Text.AlignVCenter
                    color: tab.chosen ? "white" : "#d5dfec"
                    opacity: tab.enabled ? 1 : 0.45
                }
                background: Rectangle {
                    color: tab.hovered || tab.visualFocus ? "#22ffffff" : "transparent"
                    border.width: tab.visualFocus ? 1 : 0
                    border.color: "#aaceff"
                    Rectangle {
                        anchors.bottom: parent.bottom
                        anchors.horizontalCenter: parent.horizontalCenter
                        height: 3
                        color: App.cfg.theme === "Light" ? "#ffe5aa" : App.theme.accent
                        width: tab.chosen ? parent.width : 0
                        Behavior on width { NumberAnimation { duration: 145; easing.type: Easing.OutCubic } }
                    }
                    Rectangle {
                        visible: tab.modelData[0] === "Settings" && !!App.updates.release && App.updates.state !== "installed"
                        anchors.right: parent.right
                        anchors.verticalCenter: parent.verticalCenter
                        anchors.verticalCenterOffset: -10
                        color: "#fec887"
                        radius: 4; width: 7; height: 7
                    }
                }
            }
        }
        Item { Layout.fillWidth: true }
        ActionButton {
            visible: !App.wizard && header.width > 1010
            text: App.cfg.edition === "Steam" ? "Steam   ▾" : "Square Enix   ▾"
            enabled: App.canEdit
            onClicked: account.open()
            Menu {
                id: account
                y: parent.height
                MenuItem { text: "Steam"; onTriggered: App.send("edition", "Steam") }
                MenuItem { text: "Square Enix Windows"; onTriggered: App.send("edition", "Windows") }
                MenuItem {
                    visible: App.cfg.engine === "Integrated"
                    enabled: !App.state.busy
                    height: visible ? implicitHeight : 0
                    text: "Sign out…"
                    onTriggered: App.signOut()
                }
            }
        }
    }
}
