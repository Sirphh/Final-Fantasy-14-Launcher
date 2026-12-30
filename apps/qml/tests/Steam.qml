import QtQuick
import Aethergate.Native 1.0

// Recover from a failed headline request, switch to the installed Steam edition
// and show what integrated sign-in still needs. Links are checked, not opened.
Main {
    id: win
    width: 1240
    height: 760
    property int step: 0
    property int elapsed: 0
    function button(item, label) {
        if (!item.visible) return null
        if (item.text === label && typeof item.clicked === "function") return item
        for (const child of Array.from(item.children)) {
            const match = button(child, label)
            if (match) return match
        }
        return null
    }
    function shows(item, text) {
        if (!item.visible) return false
        if (typeof item.text === "string" && item.text.includes(text)) return true
        return Array.from(item.children).some(child => shows(child, text))
    }
    Timer {
        interval: 100
        running: true
        repeat: true
        onTriggered: {
            if (++win.elapsed > 120) {
                console.error("Timed out during Steam setup", win.step, App.message)
                Qt.exit(2)
                return
            }
            if (App.state.saving || App.setup.busy || App.setup.wizard?.scanning || !win.currentPage) return
            switch (win.step) {
            case 0: {
                const retry = win.button(win.shell, "Retry")
                if (!App.content.newsFailed || !retry) return
                retry.clicked()
                break
            }
            case 1:
                if (App.content.newsFailed || !win.shows(win.shell, "Recovered headline")) return
                if (win.button(win.shell, "Retry")) { Qt.exit(3); return }
                App.go("Manage")
                break
            case 2: {
                const change = win.button(win.shell, "Use free trial")
                if (!change || !change.enabled) return
                if (!win.button(win.shell, "Patch 7.5 Notes  ↗")) { Qt.exit(4); return }
                change.clicked()
                break
            }
            case 3:
                if (!App.cfg.trial || App.setup.steam !== "Found") return
                if (win.button(win.shell, "Use full game")) { Qt.exit(5); return }
                App.send("setup.open")
                break
            case 4:
                if (!App.wizard) return
                App.send("setup.next")
                break
            case 5:
                if (App.setup.wizard.step !== "Launcher") return
                App.send("setup.engine", "Integrated")
                break
            case 6:
                if (App.setup.wizard.engine !== "Integrated" || !win.button(win.shell, "Companion guide  ↗")) return
                if (!win.shows(win.shell, "with pre-launch hook support") || App.setup.wizard.detected.target) { Qt.exit(6); return }
                if (win.button(win.shell, "Review installation")) { Qt.exit(7); return }
                App.send("setup.dismiss")
                break
            case 7:
                if (App.wizard) return
                console.info("scenario passed")
                win.close()
                break
            }
            ++win.step
        }
    }
}
