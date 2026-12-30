import QtQuick
import Aethergate.Native 1.0

Main {
    id: win
    property int step: 0
    property int elapsed: 0
    Timer {
        running: true
        repeat: true
        interval: 100
        onTriggered: {
            if (++win.elapsed > 110) {
                console.error("Timed out during sign-in recovery", win.step, App.state.stage)
                Qt.exit(2)
                return
            }
            switch (win.step) {
            case 0:
                App.send("play")
                App.send("play")
                break
            case 1:
                if (!App.state.cancel || App.state.play.prompt !== "account") return
                App.send("cancel")
                break
            case 2:
                if (App.state.play.active || App.blocked || App.state.fallback) return
                App.send("play")
                break
            case 3:
                if (App.state.play.prompt !== "account") return
                Backend.submit("fixture-user", "fixture-password", false, false, false)
                break
            case 4:
                if (!App.error || !App.state.fallback || App.blocked) return
                if (Backend.state.includes("fixture-")) { Qt.exit(3); return }
                App.send("fallback")
                break
            case 5:
                if (!App.state.stage.startsWith("Handed off") || App.cfg.engine !== "Integrated") return
                ++win.step
                return
            case 6:
                if (App.error || App.state.fallback) { Qt.exit(4); return }
                console.info("scenario passed")
                win.close()
                break
            }
            ++win.step
        }
    }
}
