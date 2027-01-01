import QtQuick
import Aethergate.Native 1.0

// A trial account must get the trial installer. Closing the wizard discards
// the draft. A tall custom picture stands beside the title in a wide window and
// brings an accent of its own.
Main {
    id: win
    width: 1280
    height: 800
    property int step: 0
    property int elapsed: 0
@TOOLS@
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
                const download = win.find("installerDownload")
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
                const art = win.find("artwork")
                if (!App.cfg.custom || !art || art.source.toString() !== App.cfg.custom || !art.width || !win.shows("Explore Eorzea")) return
                const place = art.parent
                if (place.x < win.shell.width * 0.4 || place.width > win.shell.width * 0.56
                    || art.width < place.width - 1 || art.height < place.height - 1) { Qt.exit(5); return }
                if (App.change < 1) return
                if (!Qt.colorEqual(App.accent, App.cfg.customLook.accent.dark) || Qt.colorEqual(App.accent, App.pictures[0].look.accent.dark)) { Qt.exit(6); return }
                console.info("scenario passed")
                win.close()
                break
            }
            }
            ++win.step
        }
    }
}
