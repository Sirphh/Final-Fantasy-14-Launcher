import QtQuick
import QtTest
import Aethergate.Native 1.0

// Menus, hints, the interface size, the character page and the title bar, with the
// keyboard and the pointer.
Main {
    id: win
    width: 1280
    height: 800
    property int step: 0
    property int elapsed: 0
    TestCase { id: player; when: false }
@TOOLS@
    Timer {
        interval: 80
        running: true
        repeat: true
        onTriggered: {
            if (++win.elapsed > 180) {
                console.error("Timed out at control", win.step, App.message)
                Qt.exit(2)
                return
            }
            if (App.state.saving || !win.currentPage) return
            switch (win.step) {
            case 0:
                if (App.content.worldsLoading || !App.content.centers.length || !App.content.primary) return
                win.find("primaryCharacter").clicked()
                break
            case 1:
                if (!win.shows("Paladin") && !win.find("jobsCrafting")) return
                win.find("jobsCrafting").clicked()
                break
            case 2:
                if (!win.shows("Carpenter") || !win.shows("Leatherworker") || win.shows("Botanist")) return
                win.find("jobsGathering").clicked()
                break
            case 3:
                if (!win.shows("Botanist") || win.shows("Carpenter")) return
                win.find("achievements").clicked()
                break
            case 4:
                if (!win.shows("Recent achievements") || !win.shows("Milestone") || !win.shows("Battle  1/5")) return
                win.find("addCharacter").forceActiveFocus(Qt.TabFocusReason)
                break
            case 5:
                // The hint takes a moment.
                if (!win.shows("Add character")) return
                player.keyClick(Qt.Key_Return)
                break
            case 6: {
                const query = win.find("characterQuery")
                if (!query?.activeFocus) return
                query.text = "https://example.com/"
                query.accepted()
                break
            }
            case 7:
                if (!win.shows("an official HTTPS Lodestone profile URL")) return
                player.keyClick(Qt.Key_Escape)
                break
            case 8:
                if (!win.find("characterName")) return
                win.find("removeCharacter").clicked()
                break
            case 9:
                if (!win.find("confirmRemove")) return
                player.keyClick(Qt.Key_Escape)
                break
            case 10:
                if (win.find("confirmRemove") || !win.find("characterName") || App.page !== "Character") return
                App.go("Settings")
                break
            case 11: {
                const bar = win.find("interfaceSize")
                if (!bar) return
                // A drag shows the size, and letting go applies it.
                player.mousePress(bar, bar.width - 9, bar.height / 2)
                player.mouseMove(bar, bar.width / 2, bar.height / 2)
                if (bar.size !== 85 || App.cfg.interfaceSize !== 100) { Qt.exit(3); return }
                player.mouseRelease(bar, bar.width / 2, bar.height / 2)
                break
            }
            case 12: {
                if (App.cfg.interfaceSize !== 85) return
                const bar = win.find("interfaceSize")
                if (Math.abs(win.shell.scale - 0.85) > 0.001 || Math.abs(win.shell.width * 0.85 - win.width) > 0.5 || !bar.activeFocus) { Qt.exit(4); return }
                player.keyClick(Qt.Key_Left)
                break
            }
            case 13:
                if (App.cfg.interfaceSize !== 80) return
                win.find("resetSize").clicked()
                break
            case 14:
                if (App.cfg.interfaceSize !== 100) return
                win.find("railVersion").forceActiveFocus(Qt.TabFocusReason)
                player.keyClick(Qt.Key_Space)
                break
            case 15:
                if (!win.button("Windows · Full Game")?.activeFocus && !win.button("Steam · Full Game")?.activeFocus) return
                player.keyClick(Qt.Key_Up)
                break
            case 16:
                // The last choice is the one above the first.
                if (!win.button("Windows · Free Trial")?.activeFocus) return
                player.keyClick(Qt.Key_Return)
                break
            case 17:
                if (!App.cfg.trial || App.menu) return
                if (App.cfg.edition !== "Windows" || !win.find("railVersion").activeFocus) { Qt.exit(5); return }
                win.find("account").clicked()
                break
            case 18:
                if (!win.button("Square Enix Windows")) return
                // A press outside only closes the menu when nothing is below it.
                player.mouseClick(win.shell, 20, win.shell.height - 20)
                break
            case 19:
                if (App.menu || win.button("Square Enix Windows")) return
                App.go("Home")
                break
            case 20:
                if (!win.find("pinnedWorld")) return
                App.send("content.region", "Europe")
                win.find("pinnedWorld").clicked()
                break
            case 21:
                if (App.page !== "Worlds" || App.content.region !== "North America" || !win.shows("Cactuar")) return
                win.button("Unpin").clicked()
                break
            case 22:
                if (App.cfg.pinnedWorld || win.button("Unpin")) return
                App.go("Home")
                break
            case 23:
                if (!win.find("slideEndwalker")) return
                if (win.find("pinnedWorld")) { Qt.exit(6); return }
                win.find("slideEndwalker").clicked()
                break
            case 24:
                if (App.shown !== "Endwalker" || !win.shows("Beyond the Final Days")) return
                win.find("maximize").clicked()
                break
            case 25:
                if (win.visibility !== Window.Maximized) return
                win.find("maximize").clicked()
                break
            case 26:
                if (win.visibility !== Window.Windowed) return
                win.find("minimize").clicked()
                break
            case 27:
                if (win.visibility !== Window.Minimized) return
                win.restore()
                break
            case 28:
                if (win.visibility !== Window.Windowed) return
                console.info("scenario passed")
                win.find("close").clicked()
                break
            }
            ++win.step
        }
    }
}
