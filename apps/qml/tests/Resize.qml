import QtQuick
import Aethergate.Native 1.0

// A page that stays open while the window changes ends up like one that opens at that
// size, and no text loses its end. Settings has the least room for its choices at 86%.
Main {
    id: win
    readonly property var pages: ["Home", "News", "Patches", "Worlds", "Character", "Settings", "GameSettings", "Manage", "Activity"]
    readonly property var stops: {
        const all = []
        for (const page of pages)
            for (const fresh of [true, false])
                for (const [width, height] of [[1280, 800], [760, 470], [1500, 940], [960, 1080]])
                    all.push({ page, fresh, width, height })
        return all
    }
    property int elapsed: 0
    property int settled: 0
    property int stop: 0
    property bool left: false
    property var expected: ({})
@TOOLS@
    /// Where every text and named control is.
    function places(item = shell) {
        if (!item.visible || !item.opacity) return []
        const at = item.mapToItem(shell, 0, 0)
        const name = item.text || item.objectName
        return Array.from(item.children).reduce((all, child) => all.concat(places(child)),
            name ? [[String(name), at.x, at.y, item.width, item.height]] : [])
    }
    function differences(now, then) {
        if (now.length !== then.length) return [now.length + " items instead of " + then.length]
        return now.filter((place, i) => place.some((value, n) => n ? Math.abs(value - then[i][n]) > 1 : value !== then[i][n]))
            .map(([name, ...numbers]) => name.slice(0, 40) + " (" + numbers.map(Math.round) + ")")
    }
    Timer {
        interval: 20
        running: win.stop < win.stops.length
        repeat: true
        onTriggered: {
            const { page, fresh, width, height } = win.stops[win.stop]
            if (++win.elapsed > 1500) {
                console.error("Timed out", page, fresh, width)
                Qt.exit(2)
                return
            }
            if (App.state.saving || !win.currentPage) return
            if (App.content.worldsLoading || !App.content.centers.length || !App.content.patches.length || !App.content.primary) return
            if (App.cfg.interfaceSize !== 86) {
                App.send("interfaceSize", 86)
                return
            }
            if (win.width !== width || win.height !== height) {
                win.width = width
                win.height = height
                win.settled = 0
            }
            const wanted = fresh && !win.left ? (page === "Activity" ? "Patches" : "Activity") : page
            if (App.page !== wanted) App.go(wanted)
            if (++win.settled < 4) return
            win.settled = 0
            if (App.page !== page) {
                win.left = true
                return
            }
            win.left = false
            const key = [page, width, height].join(" ")
            const wrong = win.lost()
            if (fresh) win.expected[key] = win.places()
            else wrong.push(...win.differences(win.places(), win.expected[key]))
            if (wrong.length) {
                console.error(key, fresh ? "opened:" : "resized:", wrong.slice(0, 6).join(" · "))
                win.failed = true
            }
            if (++win.stop < win.stops.length) return
            if (win.failed) { Qt.exit(4); return }
            console.info("scenario passed")
            win.close()
        }
    }
    property bool failed: false
}
