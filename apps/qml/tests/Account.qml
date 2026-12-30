import QtQuick
import QtQuick.Controls
import Aethergate.Native 1.0

// Change accounts with a companion that is updated on the way, then switch to the
// standard interface. The test parent checks the exit status and the saved settings.
Main {
    id: win
    width: 1240
    height: 760
    property int step: 0
    property int elapsed: 0
    property bool capturing: false
    function find(item, name) {
        if (!item.visible) return null
        if (item.objectName === name) return item
        for (const child of Array.from(item.children)) {
            const match = find(child, name)
            if (match) return match
        }
        return null
    }
    function button(name) { return find(shell, name) }
    function popup(name) { return find(Overlay.overlay, name) }
    function capture(name, item) {
        capturing = true
        item.grabToImage(result => {
            result.saveToFile(@ROOT@ + "/" + name + ".png")
            capturing = false
        })
    }
    Timer {
        interval: 100
        running: true
        repeat: true
        onTriggered: {
            if (++win.elapsed > 140) {
                console.error("Timed out while changing accounts", win.step, App.message)
                Qt.exit(2)
                return
            }
            if (App.state.saving || win.capturing) return
            switch (win.step) {
            case 0:
                App.go("Settings")
                break
            case 1: {
                const qt = win.button("interfaceQt")
                if (!qt) return
                if (!qt.selected || !qt.enabled) { Qt.exit(3); return }
                win.button("signOut").clicked()
                break
            }
            case 2:
                if (!win.popup("confirmSignOut")) return
                // Asking alone changes nothing.
                if (App.blocked || App.cfg.askForAccount) { Qt.exit(4); return }
                win.popup("confirmSignOut").clicked()
                break
            case 3:
                if (!App.cfg.askForAccount || App.blocked) return
                if (!App.error || !App.message.includes("XIVLauncher.Core still has it")) { Qt.exit(5); return }
                App.send("play")
                break
            case 4:
                if (App.state.play.prompt !== "account") return
                if (App.state.play.canSave || win.popup("stay") || App.state.canSwitch) { Qt.exit(6); return }
                App.send("cancel")
                break
            case 5:
                if (App.state.play.active || App.blocked) return
                App.send("signOut")
                break
            case 6:
                if (App.blocked || !App.message.startsWith("Signed out.")) return
                // No login is left to skip, and the next form can offer to keep a new one.
                if (App.error || App.cfg.askForAccount) { Qt.exit(7); return }
                App.send("play")
                break
            case 7: {
                const stay = win.popup("stay")
                if (!stay) return
                if (stay.checked) { Qt.exit(8); return }
                stay.checked = true
                win.popup("username").text = "fixture-user"
                win.popup("secret").text = "fixture-password"
                win.popup("secret").accepted()
                break
            }
            case 8:
                if (!App.state.running) return
                App.go("Settings")
                App.send("interface", "Standard")
                App.send("signOut")
                if (App.state.canSwitch || App.state.play.signingOut) { Qt.exit(9); return }
                break
            case 9:
                if (App.state.play.active || App.blocked) return
                if (App.error || App.cfg.interface !== "Qt") { Qt.exit(10); return }
                win.currentPage.contentItem.contentY = 260
                break
            case 10:
                win.capture("account", win.shell)
                break
            case 11:
                console.info("scenario passed")
                win.button("interfaceStandard").clicked()
                break
            default:
                return
            }
            ++win.step
        }
    }
}
