import QtQuick
import QtQuick.Layouts

// What went wrong, and what the player can do about it.
Rectangle {
    objectName: "error"
    Layout.fillWidth: true
    visible: App.error
    implicitHeight: column.implicitHeight + 24
    radius: 8
    color: App.theme.alertFill
    ColumnLayout {
        id: column
        x: 12
        y: 12
        width: parent.width - 24
        spacing: 8
        SetupText { text: App.message; color: App.theme.alert }
        ActionButton {
            visible: App.state.fallback && !App.blocked
            Layout.fillWidth: true
            implicitHeight: 42
            size: 15
            text: "Open external launcher"
            onClicked: App.send("fallback")
        }
        ReportButton { Layout.fillWidth: true }
    }
}
