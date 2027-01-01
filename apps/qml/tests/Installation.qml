import QtQuick
import Aethergate.Native 1.0

Main {
    id: win
    width: 760
    height: 510
    readonly property string home: "file://" + @ROOT@
    property int step: 0
    property int elapsed: 0
    property string previousArt
    Timer {
        interval: 100
        running: true
        repeat: true
        onTriggered: {
            if (++win.elapsed > 130) {
                console.error("Timed out during installation", win.step, App.message)
                Qt.exit(2)
                return
            }
            if (App.state.saving || App.setup.busy) return
            switch (win.step) {
            case 0:
                App.go("GameSettings")
                App.send("engine", "Official")
                Backend.pick("path.installer", win.home + "/Client%20files/ffxivsetup.exe")
                Backend.pick("path.prefix", win.home + "/Wine%20prefix")
                Backend.pick("wineCommand", win.home + "/wine%20runner")
                Backend.pick("path.art", win.home + "/art.png")
                break
            case 1:
                if (!App.cfg.custom || !App.cfg.installer || App.blocked) return
                win.previousArt = App.cfg.custom
                Backend.pick("path.art", win.home + "/bad.png")
                // The failed write must leave the error visible, even on a pending close.
                win.close()
                break
            case 2:
                if (!App.error || App.state.closing || App.cfg.custom !== win.previousArt) return
                App.go("Manage")
                App.send("setup.run")
                break
            case 3:
                if (App.blocked || App.error || !App.message.startsWith("Opened")) return
                Backend.pick("setup.folder." + App.setup.revision, win.home + "/Client%20files")
                break
            case 4: {
                const files = App.setup.check.files
                if (!files) return
                if (files.length !== 4 || files[0][1] || !files[1][1] || files[2][1] || files[3][1]) {
                    Qt.exit(3)
                    return
                }
                // The test parent checks the committed value after the process exits.
                App.send("theme", "OledBlack")
                console.info("scenario passed")
                win.close()
                break
            }
            }
            ++win.step
        }
    }
}
