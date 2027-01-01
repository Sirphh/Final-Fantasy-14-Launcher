import QtQuick
import Aethergate.Native 1.0

// Every page with content, in both of Home's arrangements, the smallest window and two
// large ones, at the standard and the smallest interface size.
Main {
    id: win
    property int elapsed: 0
    property int stop: -1
    property int settled: 0
    readonly property var stops: {
        const all = []
        for (const size of [100, 70])
            for (const [width, height] of [[1280, 800], [960, 1080], [760, 470], [1243, 1340], [2510, 1340]])
                for (const page of Object.keys(texts))
                    all.push({ size, width, height, page })
        // A link here ends just after a whole pixel.
        all.push({ size: 90, width: 1280, height: 800, page: "News" })
        return all
    }
    readonly property var texts: ({
        Home: ["Learn More", "News", "Newest topic", "Crossroads", "Pictomancer", "Play", "Manage Game", "Test Profile"],
        News: ["News & Topics", "Newest topic", "Second notice", "Aether", "All worlds ›"],
        Patches: ["Patch 7.5 Notes", "Full archive ↗", "They have two parts.", "Quests", "Requires Dawntrail", "The Goblet",
            "Level 100 · Solution Nine", "This picture is unavailable.", "Read more ↗", "Fixture Sword 20", "Show all 24 rows"],
        Worlds: ["Adamantoise", "Partial maintenance", "Gilgamesh", "Unpin"],
        Character: ["Test Profile", "Job Levels", "Sage", "Equipment", "5 pts", "Nameday"],
        Settings: ["General", "Interface size", "Home artwork", "Play options", "Aethergate updates"],
        GameSettings: ["Play options", "Windows edition"],
        Manage: ["Installation", "Integrity Check", "Patch 7.5 Notes ›"],
        Activity: ["Activity"]
    })
    Geometry { id: probe; width: 1280; height: 800; zoom: 1; light: false }
    function geometry() {
        const wide = probe
        if (!wide.wide || wide.scale !== 1 || wide.title !== 1 || wide.art !== 720 || wide.fade !== 400
            || wide.newsRows !== 4 || wide.tile !== 100) return "1280 × 800"
        probe.width = 960
        probe.height = 1080
        if (probe.wide || probe.scale !== 1 || probe.title !== 1 || probe.art !== 780 || probe.fade !== 486
            || probe.newsRows !== 4 || probe.tile !== 128) return "960 × 1080"
        for (let size = 70; size <= 100; size += 5) {
            for (let width = 960; width <= 2560; width += 80) {
                for (let height = 640; height <= 1440; height += 40) {
                    probe.zoom = size / 100
                    probe.width = width / probe.zoom
                    probe.height = height / probe.zoom
                    // Everything between the header and the lower margin.
                    const news = probe.news(probe.newsRows)
                    const used = probe.wide ? Math.max(news, 2 * probe.tile + 14) + 231 * probe.title / probe.scale + 16
                        : 16 + 187 + 31 + news + 16 + probe.tile
                    if (used > probe.body + 0.5 || probe.newsRows < 2 || probe.tile < 79.99
                        || probe.art >= probe.height || probe.fade >= probe.art || probe.pageFade >= probe.pageEnd)
                        return [width, height, size].join(" × ")
                }
            }
        }
        return ""
    }
@TOOLS@
    Timer {
        interval: 50
        running: win.stop < win.stops.length
        repeat: true
        onTriggered: {
            if (++win.elapsed > 900) {
                console.error("Timed out on a page", win.stop, JSON.stringify(win.stops[win.stop]))
                Qt.exit(2)
                return
            }
            if (App.state.saving || win.capturing || !win.currentPage) return
            if (win.stop < 0) {
                if (App.content.worldsLoading || !App.content.centers.length || !App.content.patches.length || !App.content.primary) return
                const wrong = win.geometry()
                if (wrong) {
                    console.error("Home does not fit", wrong)
                    Qt.exit(3)
                    return
                }
                App.read(App.content.patches[0].url)
            } else {
                const { size, width, height, page } = win.stops[win.stop]
                if (App.cfg.interfaceSize !== size) {
                    App.send("interfaceSize", size)
                    return
                }
                if (App.page !== page) App.go(page)
                if (win.width !== width || win.height !== height) {
                    win.width = width
                    win.height = height
                    win.settled = 0
                }
                // Layouts and pictures arrive a moment later.
                if (++win.settled < 3) return
                const missing = win.texts[page].filter(text => !win.shows(text))
                const cut = win.lost()
                const blurred = win.blurred()
                const strays = win.strays()
                if (missing.length || cut.length || blurred.length || strays.length) {
                    console.error(width, "×", height, size + "%", page, "lacks", missing.join(" · "), "cuts", cut.join(" · "),
                        "blurs", blurred.join(" · "), "has a stray scroll bar in", strays.join(" · "))
                    win.capture("page")
                    if (++win.failures > 5) { Qt.exit(4); return }
                }
                if (page === "Character" || page === "Home" || page === "Patches") win.capture(page + "-" + width + "-" + size)
            }
            win.settled = 0
            if (++win.stop < win.stops.length) return
            if (win.failures) { Qt.exit(4); return }
            console.info("scenario passed")
            win.close()
        }
    }
    property int failures: 0
}
