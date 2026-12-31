import QtQuick
import Aethergate.Native 1.0

// Close the window while the companion still removes the account.
Main {
    id: win
    property int elapsed: 0
    property int step: 0
    Connections {
        target: Backend
        function onEffect(action, value) {
            if (action !== "close") return
            if (win.step !== 4 || App.state.play.signingOut || App.error || App.cfg.askForAccount) Qt.exit(3)
            else console.info("scenario passed")
        }
    }
    Timer {
        interval: 50
        running: true
        repeat: true
        onTriggered: {
            if (++win.elapsed > 200) {
                console.error("Timed out while signing out", win.step, App.message)
                Qt.exit(2)
                return
            }
            switch (win.step) {
            case 0:
            case 2:
                if (!App.state.ready || App.blocked) return
                App.send("signOut")
                break
            case 1:
            case 3:
                if (!App.state.play.signingOut) return
                win.close()
                if (win.step === 3) break
                win.step = 10
                return
            case 10:
                // This companion can't do it. The player has to know, so the window stays.
                if (App.state.play.signingOut || App.state.saving) return
                if (!App.error || !App.message.includes("still has it") || !App.cfg.askForAccount) { Qt.exit(4); return }
                win.step = 2
                return
            default:
                return
            }
            ++win.step
        }
    }
}
