import QtQuick
import QtTest
import Aethergate.Native 1.0

Main {
    id: win
    width: 1240
    height: 760
    property int step: 0
    property int elapsed: 0
    property var destinations: ["News","Patches","Worlds","Character","Settings","GameSettings","Manage","Activity","Home"]
    property int themeChangedAt: 0
    property bool minimizedByLauncher: false
    property bool restoredByLauncher: false
    Connections {
        target: Backend
        function onEffect(action, value) {
            if (action === "minimize") win.minimizedByLauncher = true
            if (action === "restore") win.restoredByLauncher = true
        }
    }
    TestCase { id: player; when: false }
    TextEdit { id: clipboard; visible: false }
    function paste(text) {
        clipboard.text = text
        clipboard.selectAll()
        clipboard.copy()
        activeFocusItem.paste()
    }
@TOOLS@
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
            if (win.capturing || win.pressing || App.setup.busy || App.state.saving) return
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
                break
            case 4:
                if (!App.setup.wizard.detected?.architecture) {
                    win.step = 8
                    return
                }
                if (!App.setup.wizard.detected.canInstall) return
                Backend.pick("setup.source." + App.setup.wizard.revision, "file://" + @ROOT@ + "/Publish")
                break
            case 5:
                if (!App.setup.wizard.detected?.source) return
                App.send("setup.reviewInstall")
                break
            case 6:
                if (!App.setup.wizard.approval?.destination) return
                App.send("setup.dismiss")
                break
            case 7:
                if (App.setup.wizard.approval || App.setup.wizard.ready) { Qt.exit(4); return }
                App.send("setup.reviewInstall")
                App.send("setup.install")
                break
            case 8:
                if (!App.setup.wizard.ready || App.setup.wizard.scanning) return
                App.send("setup.next")
                break
            case 9:
                if (App.setup.wizard.step !== "Review") return
                App.send("setup.save")
                break
            case 10:
                if (App.wizard || !win.currentPage || App.cfg.engine !== "Integrated") return
                App.send("close","false")
                App.send("minimize","true")
                App.send("restore","true")
                break
            case 11:
                if (App.cfg.close || !App.cfg.minimize || !App.cfg.restore) return
                if (!App.content.stories.length || win.elapsed < 12) return
                win.capture("home")
                break
            case 12:
                if (!win.currentPage) return
                // Offline pages say why they lack content, next to their titles.
                if (win.lost().length) {
                    console.error(App.page, "cuts", win.lost().join(" · "))
                    Qt.exit(10)
                    return
                }
                if (win.destinations.length) {
                    App.go(win.destinations.shift())
                    return
                }
                win.width = win.minimumWidth
                win.height = win.minimumHeight
                win.themeChangedAt = win.elapsed
                App.send("theme","Light")
                break
            case 13:
                if (App.cfg.theme !== "Light" || win.elapsed - win.themeChangedAt < 7) return
                win.capture("small")
                break
            case 14:
                Backend.pick("path.art","file://" + @ROOT@ + "/art.png")
                break
            case 15:
                if (!App.cfg.custom.startsWith("image://artwork/")) return
                App.go("Settings")
                break
            case 16:
                win.capture("settings")
                break
            case 17:
                App.go("Home")
                win.showMaximized()
                break
            case 18: {
                // Play from the keyboard. The launcher minimizes from maximized.
                if (win.visibility !== Window.Maximized) return
                const play = win.find("play")
                if (!play || !play.enabled) return
                play.forceActiveFocus(Qt.TabFocusReason)
                win.press(Qt.Key_Return)
                break
            }
            case 19:
                if (App.state.play.prompt !== "account") return
                if (win.activeFocusItem?.objectName !== "username") return
                win.paste("fixture-user\n")
                win.activeFocusItem.accepted()
                if (win.activeFocusItem?.objectName !== "secret") { Qt.exit(5); return }
                win.paste("fixture-password\r\n")
                win.activeFocusItem.accepted()
                break
            case 20:
                if (App.state.play.prompt !== "otp") return
                if (Backend.submit("","123",false,false,false)) { Qt.exit(3); return }
                if (win.activeFocusItem?.objectName !== "secret" || win.activeFocusItem.text) { Qt.exit(6); return }
                win.paste("123 456 \n")
                if (win.activeFocusItem.text !== "123456") { Qt.exit(9); return }
                win.activeFocusItem.accepted()
                break
            case 21:
                if (App.state.play.patch?.eta !== 2 || App.state.play.patch?.fraction !== 0.5) return
                break
            case 22:
                if (!App.state.running) return
                break
            case 23:
                if (App.state.play.active || App.state.running || App.error) return
                if (!win.minimizedByLauncher || !win.restoredByLauncher) { Qt.exit(7); return }
                if (win.visibility !== Window.Maximized) { Qt.exit(8); return }
                console.info("scenario passed")
                win.close()
                break
            }
            win.step++
        }
    }
}
