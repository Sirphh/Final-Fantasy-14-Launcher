import QtQuick
import Aethergate.Native 1.0

Main {
    id: win
    width: 1060
    height: 680
    property int elapsed: 0
    property int step: 0
    property string pin
    property var pages: ["News", "Patches", "Settings", "Home"]
    Timer {
        interval: 250
        running: true
        repeat: true
        onTriggered: {
            if (++win.elapsed > 230) {
                console.error("Timed out on public services", win.step, App.content.worldNotice,
                              App.content.newsNotice, App.content.patchNotice, App.updates.state)
                Qt.exit(2)
                return
            }
            const feed = App.content
            if (App.state.saving) return
            switch (win.step) {
            case 0: {
                if (feed.worldsLoading || feed.newsLoading || feed.promotionsLoading || App.updates.state === "checking") return
                console.info("Headlines", feed.stories.length, "regions", feed.regions.length,
                             "patches", feed.patches.length, "update state", App.updates.state)
                if (!feed.centers.length || !feed.stories.length || !feed.patches.length || App.offline) {
                    Qt.exit(3)
                    return
                }
                App.go("Worlds")
                const rows = feed.centers[feed.centers.length - 1].worlds
                win.pin = rows[rows.length - 1].name
                App.send("content.pin", win.pin)
                break
            }
            case 1:
                if (App.cfg.pinnedWorld !== win.pin) return
                App.send("content.region", feed.regions[1])
                break
            case 2:
                if (feed.region !== feed.regions[1]) return
                App.go("Home")
                break
            case 3:
                App.send("content.revealPin")
                App.go("Worlds")
                break
            case 4:
                if (feed.pinRegion !== feed.region || !win.currentPage?.pinnedRow) return
                App.send("content.pin")
                break
            case 5:
                if (win.pages.length) {
                    App.go(win.pages.shift())
                    return
                }
                if (App.cfg.pinnedWorld || App.error || App.blocked) { Qt.exit(4); return }
                console.info("scenario passed")
                win.close()
                break
            }
            ++win.step
        }
    }
}
