import QtQuick
import Aethergate.Native 1.0

Main {
    id: win
    width: 1240
    height: 760
    property int step: 0
    property int elapsed: 0
    property var destinations: ["News","Patches","Worlds","Character","Settings","GameSettings","Manage","Activity","Home"]
    property bool capturing: false
    property int themeChangedAt: 0
    function capture(name) {
        capturing = true
        shell.grabToImage(result => {
            result.saveToFile(@ROOT@ + "/" + name + ".png")
            capturing = false
        })
    }
    Timer {
        interval: 120
        running: true
        repeat: true
        onTriggered: {
            if (++win.elapsed > 155) {
                console.error("Timed out at step", win.step, App.state.stage)
                Qt.exit(2)
                return
            }
            if (win.capturing || App.setup.busy || App.state.saving) return
            switch (win.step) {
            case 0:
                if (!App.wizard || !win.currentPage || App.setup.wizard.scanning) return
                win.capture("wizard")
                break
            case 1:
                App.send("setup.edition","Windows")
                App.send("setup.trial","false")
                App.send("setup.next")
                break
            case 2:
                if (App.setup.wizard.scanning || App.setup.wizard.step !== "Launcher") return
                win.capture("launcher")
                break
            case 3:
                App.send("setup.engine","Integrated")
                App.send("setup.next")
                break
            case 4:
                if (App.setup.wizard.step !== "Review") return
                App.send("setup.save")
                break
            case 5:
                if (App.wizard || !win.currentPage || App.cfg.engine !== "Integrated") return
                App.send("close","false")
                App.send("restore","true")
                break
            case 6:
                if (App.cfg.close || !App.cfg.restore) return
                if (!App.content.stories.length || win.elapsed < 12) return
                win.capture("home")
                break
            case 7:
                if (!win.currentPage) return
                if (win.destinations.length) {
                    App.go(win.destinations.shift())
                    return
                }
                win.width = 720
                win.height = 485
                win.themeChangedAt = win.elapsed
                App.send("theme","Light")
                break
            case 8:
                if (App.cfg.theme !== "Light" || win.elapsed - win.themeChangedAt < 7) return
                win.capture("small")
                break
            case 9:
                Backend.pick("path.art","file://" + @ROOT@ + "/art.png")
                break
            case 10:
                if (!App.cfg.custom.startsWith("image://artwork/")) return
                App.go("Settings")
                break
            case 11:
                win.capture("settings")
                break
            case 12:
                App.go("Home")
                App.send("play")
                break
            case 13:
                if (App.state.play.prompt !== "account") return
                Backend.submit("fixture-user","fixture-password",true,false)
                break
            case 14:
                if (App.state.play.prompt !== "otp") return
                if (Backend.submit("","123",false,false)) { Qt.exit(3); return }
                Backend.submit("","123456",false,false)
                break
            case 15:
                if (App.state.play.patch?.eta !== 2 || App.state.play.patch?.fraction !== 0.5) return
                break
            case 16:
                if (!App.state.running) return
                break
            case 17:
                if (App.state.play.active || App.state.running || App.error) return
                console.info("scenario passed")
                win.close()
                break
            }
            win.step++
        }
    }
}
