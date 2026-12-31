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
@TOOLS@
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
                const retry = win.button("Retry")
                if (!App.content.newsFailed || !retry) return
                const notice = Array.from(retry.parent.children).find(item => item.text === App.content.newsNotice)
                if (Math.abs(notice.y + notice.height / 2 - retry.y - retry.height / 2) > 1) {
                    console.error("Retry isn't in line with its text")
                    Qt.exit(8)
                    return
                }
                retry.clicked()
                break
            }
            case 1:
                if (App.content.newsFailed || !win.shows("Recovered headline")) return
                if (win.button("Retry")) { Qt.exit(3); return }
                App.go("Manage")
                break
            case 2: {
                const change = win.button("Use Free Trial")
                if (!change || !change.enabled) return
                if (!win.button("Patch 7.5 Notes ↗")) { Qt.exit(4); return }
                change.clicked()
                break
            }
            case 3:
                if (!App.cfg.trial || App.setup.steam !== "Found") return
                if (win.button("Use Full Game")) { Qt.exit(5); return }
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
                if (App.setup.wizard.engine !== "Integrated" || !win.find("companionGuide")) return
                if (!win.shows("with pre-launch hook support") || App.setup.wizard.detected.target) { Qt.exit(6); return }
                if (win.find("reviewInstall")) { Qt.exit(7); return }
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
