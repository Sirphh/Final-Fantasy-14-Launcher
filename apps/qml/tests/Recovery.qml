import QtQuick
import QtTest
import Aethergate.Native 1.0

Main {
    id: win
    property int step: 0
    property int elapsed: 0
    TestCase { id: player; when: false }
@TOOLS@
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
            if (win.pressing) return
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
            case 8:
                if (App.state.play.prompt !== "account") return
                Backend.submit("fixture-user", "fixture-password", false, false, false)
                break
            case 4:
                if (!App.state.cancelUpdate) return
                // Escape closes prompts. A long download must not end with them.
                win.press(Qt.Key_Escape)
                break
            case 5:
                if (!App.state.cancelUpdate) { console.error("Escape stopped the update"); Qt.exit(5); return }
                win.find("cancelSignIn").clicked()
                break
            case 6:
                // A patch is still being installed, so the launch goes on for a moment.
                if (!App.state.play.active) { console.error("The update ended at once"); Qt.exit(5); return }
                if (App.state.cancel || !win.shows("Stopping the update")) return
                break
            case 7:
                if (App.state.play.active || App.blocked || App.error || App.state.fallback) return
                if (App.state.stage !== "Launch cancelled") { console.error(App.state.stage); Qt.exit(6); return }
                App.send("play")
                break
            case 9:
                if (!App.error || !App.state.fallback || App.blocked) return
                if (Backend.state.includes("fixture-")) { Qt.exit(3); return }
                App.send("fallback")
                break
            case 10:
                if (!App.state.stage.startsWith("Handed off") || App.cfg.engine !== "Integrated") return
                ++win.step
                return
            case 11:
                if (App.error || App.state.fallback) { Qt.exit(4); return }
                console.info("scenario passed")
                win.close()
                break
            }
            ++win.step
        }
    }
}
