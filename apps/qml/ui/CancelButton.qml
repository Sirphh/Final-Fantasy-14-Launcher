import QtQuick
import QtQuick.Layouts

ActionButton {
    objectName: "cancelSignIn"
    Layout.fillWidth: true
    visible: App.state.play.active && App.state.cancel
    text: "Cancel"
    onClicked: App.send("cancel")
}
