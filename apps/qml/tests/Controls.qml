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
    property real place: 0
    TestCase { id: player; when: false }
    /// Whether the page has come to rest since the last turn of the wheel.
    function still() {
        place = currentPage.view.contentY
        // The animation, and the timer that shows the scroll bar while the page moves.
        const parts = Array.from(currentPage.wheel.resources).filter(part => part.running !== undefined)
        if (parts.length !== 2) {
            console.error("The wheel has", parts.length, "parts to wait for")
            Qt.exit(11)
        }
        return !wheel.steps && !parts.some(part => part.running) && place > 0
    }
    // Turns the wheel quickly.
    Timer {
        id: wheel
        property int steps: 0
        interval: 30
        running: steps > 0
        repeat: true
        onTriggered: {
            --steps
            player.mouseWheel(win.shell, 60, 600, 0, -120)
        }
    }
@TOOLS@
    Timer {
        interval: 80
        running: true
        repeat: true
        onTriggered: {
            if (++win.elapsed > 210) {
                console.error("Timed out at control", win.step, App.message)
                Qt.exit(2)
                return
            }
            if (win.pressing || App.state.saving || !win.currentPage) return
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
                win.press(Qt.Key_Return)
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
                win.press(Qt.Key_Escape)
                break
            case 8:
                if (!win.find("characterName")) return
                win.find("removeCharacter").clicked()
                break
            case 9:
                if (!win.find("confirmRemove")) return
                win.press(Qt.Key_Escape)
                break
            case 10:
                if (win.find("confirmRemove") || !win.find("characterName") || App.page !== "Character") return
                App.go("Settings")
                break
            case 11:
                if (!win.find("interfaceSize")) return
                wheel.steps = 3
                break
            case 12:
                // Quick steps of the wheel go as far as slow ones.
                if (!win.still()) return
                if (win.place !== 72 * Application.styleHints.wheelScrollLines) {
                    console.error("Three steps of the wheel went", win.place)
                    Qt.exit(7)
                    return
                }
                wheel.steps = 40
                break
            case 13: {
                // And they stop at the end.
                if (!win.still()) return
                const view = win.currentPage.view
                if (Math.abs(win.place - (view.contentHeight - view.height)) > 0.5) {
                    console.error("The wheel ended at", win.place, "of", view.contentHeight - view.height)
                    Qt.exit(8)
                    return
                }
                win.currentPage.show(0)
                break
            }
            case 14: {
                const bar = win.find("interfaceSize")
                if (!bar) return
                // A drag shows the size, and letting go applies it.
                player.mousePress(bar, bar.width - 9, bar.height / 2)
                player.mouseMove(bar, bar.width / 2, bar.height / 2)
                if (bar.size !== 85 || App.cfg.interfaceSize !== 100) { Qt.exit(3); return }
                player.mouseRelease(bar, bar.width / 2, bar.height / 2)
                break
            }
            case 15: {
                if (App.cfg.interfaceSize !== 85) return
                const bar = win.find("interfaceSize")
                if (Math.abs(win.shell.scale - 0.85) > 0.001 || Math.abs(win.shell.width * 0.85 - win.width) > 0.5 || !bar.activeFocus) { Qt.exit(4); return }
                win.press(Qt.Key_Left)
                break
            }
            case 16:
                if (App.cfg.interfaceSize !== 80) return
                win.find("resetSize").clicked()
                break
            case 17:
                if (App.cfg.interfaceSize !== 100) return
                win.button("Browse…").clicked()
                break
            case 18:
                // There is no portal here, so Qt draws the chooser. Escape only closes that.
                if (!win.picker.shown) return
                win.press(Qt.Key_Escape)
                break
            case 19:
                if (win.picker.shown) return
                if (App.page !== "Settings") { Qt.exit(10); return }
                // A window manager would do that.
                win.requestActivate()
                break
            case 20:
                win.find("railVersion").forceActiveFocus(Qt.TabFocusReason)
                win.press(Qt.Key_Space)
                break
            case 21:
                if (!win.button("Steam · Full Game")?.activeFocus) return
                win.press(Qt.Key_Up)
                break
            case 22:
                // The last choice is the one above the first.
                if (!win.button("Windows · Free Trial")?.activeFocus) return
                win.press(Qt.Key_Return)
                break
            case 23:
                if (!App.cfg.trial || App.menu) return
                if (App.cfg.edition !== "Windows" || !win.find("railVersion").activeFocus) { Qt.exit(5); return }
                win.find("account").clicked()
                break
            case 24:
                if (!win.button("Square Enix Windows")) return
                if (win.button("Square Enix Windows").font.family !== App.homeSans) { Qt.exit(9); return }
                // A press outside only closes the menu when nothing is below it.
                player.mouseClick(win.shell, 20, win.shell.height - 20)
                break
            case 25:
                if (App.menu || win.button("Square Enix Windows")) return
                App.go("Home")
                break
            case 26:
                if (!win.find("pinnedWorld")) return
                App.send("content.region", "Europe")
                win.find("pinnedWorld").clicked()
                break
            case 27:
                if (App.page !== "Worlds" || App.content.region !== "North America" || !win.shows("Gilgamesh")) return
                win.button("Unpin").clicked()
                break
            case 28:
                if (App.cfg.pinnedWorld || win.button("Unpin")) return
                App.go("Patches")
                break
            case 29:
                if (!win.button("Patch 7.5 Notes")) return
                if (win.button("Quests")) { Qt.exit(13); return }
                win.button("Patch 7.5 Notes").clicked()
                break
            case 30:
                if (!win.button("Show all 24 rows")) return
                win.button("Show all 24 rows").clicked()
                break
            case 31:
                if (!win.shows("Fixture Sword 24") || win.button("Show all 24 rows")) return
                win.button("Quests").clicked()
                break
            case 32:
                // Only this section closes.
                if (win.shows("The Goblet")) return
                if (!win.shows("Fixture Sword 24")) { Qt.exit(14); return }
                win.button("Patch 7.5 Notes").clicked()
                break
            case 33:
                if (win.button("Quests")) return
                App.go("Home")
                break
            case 34:
                if (!win.find("slideOldSharlayan")) return
                if (win.find("pinnedWorld")) { Qt.exit(6); return }
                win.find("slideOldSharlayan").clicked()
                break
            case 35:
                // The accent changes over with the picture.
                if (App.shown !== "OldSharlayan" || !win.shows("Endwalker") || App.change < 1) return
                if (!Qt.colorEqual(App.accent, "#e8c573")) { Qt.exit(12); return }
                win.find("maximize").clicked()
                break
            case 36:
                if (win.visibility !== Window.Maximized) return
                win.find("maximize").clicked()
                break
            case 37:
                if (win.visibility !== Window.Windowed) return
                win.find("minimize").clicked()
                break
            case 38:
                if (win.visibility !== Window.Minimized) return
                win.restore()
                break
            case 39:
                if (win.visibility !== Window.Windowed) return
                console.info("scenario passed")
                win.find("close").clicked()
                break
            }
            ++win.step
        }
    }
}
