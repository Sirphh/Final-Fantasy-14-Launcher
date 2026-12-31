import QtQuick
import Aethergate.Native 1.0

// Change accounts with a companion that is updated on the way, then switch to the
// standard interface. The test parent checks the exit status and the saved settings.
Main {
    id: win
    width: 1240
    height: 760
    property int step: 0
    property int elapsed: 0
@TOOLS@
    Timer {
        interval: 100
        running: true
        repeat: true
        onTriggered: {
            if (++win.elapsed > 150) {
                console.error("Timed out while changing accounts", win.step, App.message)
                Qt.exit(2)
                return
            }
            if (App.state.saving || win.capturing) return
            switch (win.step) {
            case 0:
                if (!win.find("play")) return
                win.find("account").clicked()
                break
            case 1: {
                const out = win.button("Sign out…")
                if (!out) return
                out.clicked()
                break
            }
            case 2: {
                // Home asks in the place of Play.
                const cancel = win.find("cancelSignOut")
                if (!cancel) return
                if (win.find("play") || !win.find("confirmSignOut") || !cancel.activeFocus) { Qt.exit(3); return }
                cancel.clicked()
                break
            }
            case 3:
                if (App.askSignOut || !win.find("play")) return
                App.go("Settings")
                // The question is about one launch route.
                App.signOut()
                App.send("engine", "External")
                break
            case 4:
                if (App.integrated) return
                if (App.askSignOut) { Qt.exit(13); return }
                App.send("engine", "Integrated")
                break
            case 5: {
                const qt = win.find("interfaceQt")
                if (!qt || !App.integrated) return
                if (!qt.selected || !qt.enabled) { Qt.exit(4); return }
                win.find("signOut").clicked()
                break
            }
            case 6:
                if (!win.find("confirmSignOut")) return
                // Asking alone changes nothing.
                if (App.blocked || App.cfg.askForAccount) { Qt.exit(5); return }
                win.find("confirmSignOut").clicked()
                break
            case 7:
                if (!App.cfg.askForAccount || App.blocked) return
                if (!App.error || !App.message.includes("XIVLauncher.Core still has it")) { Qt.exit(6); return }
                App.send("play")
                break
            case 8:
                if (App.state.play.prompt !== "account") return
                if (App.state.play.canSave || win.find("stay") || App.state.canSwitch) { Qt.exit(7); return }
                win.find("cancelSignIn").clicked()
                break
            case 9:
                if (App.state.play.active || App.blocked) return
                App.send("signOut")
                break
            case 10:
                if (App.blocked || !App.message.startsWith("Signed out.")) return
                // No login is left to skip, and the next form can offer to keep a new one.
                if (App.error || App.cfg.askForAccount) { Qt.exit(8); return }
                App.send("play")
                break
            case 11: {
                const stay = win.find("stay")
                if (!stay) return
                if (stay.selected || win.find("username").font.family !== App.sans) { Qt.exit(9); return }
                stay.clicked()
                win.find("username").text = "fixture-user"
                win.find("secret").text = "fixture-password"
                App.go("Home")
                break
            }
            case 12: {
                // The form moves along with what was typed, and takes on Home's typeface.
                if (!win.currentPage || win.rail) return
                const username = win.find("username")
                if (username?.text !== "fixture-user" || username.font.family !== App.homeSans || !win.find("stay")?.selected) { Qt.exit(10); return }
                win.find("submit").clicked()
                break
            }
            case 13:
                if (!App.state.running) return
                App.go("Settings")
                App.send("interface", "Standard")
                App.send("signOut")
                if (App.state.canSwitch || App.state.play.signingOut) { Qt.exit(11); return }
                break
            case 14:
                if (App.state.play.active || App.blocked) return
                if (App.error || App.cfg.interface !== "Qt") { Qt.exit(12); return }
                win.currentPage.contentItem.contentY = 260
                break
            case 15:
                win.capture("account")
                break
            case 16:
                console.info("scenario passed")
                win.find("interfaceStandard").clicked()
                break
            default:
                return
            }
            ++win.step
        }
    }
}
