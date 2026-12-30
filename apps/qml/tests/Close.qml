import QtQuick
import Aethergate.Native 1.0

Main {
    id: win
    width: 980
    height: 680
    property int elapsed: 0
    property bool launched: false
    Connections {
        target: Backend
        function onEffect(action, value) {
            if (action === "close" && App.state.running && win.launched)
                console.info("scenario passed")
        }
    }
    Component.onCompleted: App.go("Character")
    Timer {
        interval: 120
        running: true
        repeat: true
        onTriggered: {
            if (++win.elapsed > 100) {
                console.error("Timed out waiting for automatic close")
                Qt.exit(2)
                return
            }
            if (!win.launched && App.content.character.profile?.details && App.content.primary && win.elapsed > 5) {
                App.send("play")
                win.launched = true
            } else if (App.state.play.prompt === "account") {
                Backend.submit("fixture-user","fixture-password",true,false,false)
            } else if (App.state.play.prompt === "otp") {
                Backend.submit("","123456",false,false,false)
            }
        }
    }
}
