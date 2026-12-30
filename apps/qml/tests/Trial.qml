import QtQuick
import Aethergate.Native 1.0

// A trial account must get the trial installer. Closing the wizard discards
// the draft, and a tall custom picture stays uncropped.
Main {
    id: win
    property int step: 0
    property int elapsed: 0
    function find(item, name) {
        if (!item.visible) return null
        if (item.objectName === name) return item
        for (const child of Array.from(item.children)) {
            const match = find(child, name)
            if (match) return match
        }
        return null
    }
    Timer {
        interval: 100
        running: true
        repeat: true
        onTriggered: {
            if (++win.elapsed > 100) {
                console.error("Timed out during trial setup", win.step, App.message)
                Qt.exit(2)
                return
            }
            if (App.state.saving || App.setup.busy || App.setup.wizard?.scanning) return
            switch (win.step) {
            case 0:
                if (!App.setup.canOpen) return
                App.send("setup.open")
                break
            case 1:
                if (!App.wizard) return
                App.send("setup.edition", "Windows")
                App.send("setup.trial", "true")
                App.send("setup.next")
                break
            case 2:
                if (App.setup.wizard.step !== "Launcher") return
                App.send("setup.engine", "Official")
                break
            case 3: {
                const download = win.find(win.shell, "installerDownload")
                if (!download) return
                if (download.url !== "https://freetrial.finalfantasyxiv.com/na/download") { Qt.exit(3); return }
                App.send("setup.dismiss")
                break
            }
            case 4:
                if (App.wizard) return
                if (App.cfg.trial || App.cfg.engine !== "Integrated") { Qt.exit(4); return }
                Backend.pick("path.art", "file://" + @ROOT@ + "/art.png")
                break
            case 5: {
                const art = win.find(win.shell, "artwork")
                if (!App.cfg.custom || !art || art.source.toString() !== App.cfg.custom || !art.width) return
                if (!art.portrait || art.x < win.currentPage.width * 0.4
                    || art.height > art.parent.height + 1 || art.width > art.parent.width * 0.56) { Qt.exit(5); return }
                console.info("scenario passed")
                win.close()
                break
            }
            }
            ++win.step
        }
    }
}
