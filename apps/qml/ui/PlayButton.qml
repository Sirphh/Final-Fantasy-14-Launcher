import QtQuick
import QtQuick.Layouts

ActionButton {
    objectName: "play"
    Layout.fillWidth: true
    implicitHeight: 54
    primary: true
    font.pixelSize: 21
    text: App.state.retry ? "Retry" : App.state.running ? "Game running" : App.state.waiting ? "Waiting for FFXIV" :
        App.state.play.active ? "Signing in…" : App.state.play.signingOut ? "Signing out…" : App.state.saving ? "Saving…" : "Play"
    enabled: !App.blocked && !App.wizard
    onClicked: App.send("play")
}
