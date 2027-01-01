pragma Singleton
import QtQuick
import Aethergate.Native 1.0

QtObject {
    id: app
    readonly property var state: JSON.parse(Backend.state)
    readonly property var cfg: JSON.parse(Backend.settings)
    readonly property var content: JSON.parse(Backend.content)
    // What the patch notes say, and what the player has open of them, by their address.
    readonly property var notes: JSON.parse(Backend.notes)
    readonly property var reading: JSON.parse(Backend.reading)
    readonly property var setup: JSON.parse(Backend.setup)
    readonly property var updates: JSON.parse(Backend.updates)
    readonly property bool linux: state.linux
    readonly property bool offline: state.offline
    readonly property bool canEdit: state.canEdit
    readonly property bool blocked: state.blocked
    readonly property bool error: state.error
    readonly property string message: state.message
    readonly property bool wizard: setup.open
    readonly property bool integrated: cfg.engine === "Integrated"

    readonly property Themes palettes: Themes {}
    readonly property var theme: palettes.colors[cfg.theme]
    readonly property bool light: Qt.color(theme.canvas).g > 0.5
    // The ground behind the artwork. It stays dark in the Light theme, so the
    // tabs, logos and titles over the art keep their contrast.
    readonly property color scene: light ? palettes.colors.Dark.canvas : theme.canvas
    // Backing for text that sits directly on the artwork.
    readonly property color plate: light ? Qt.alpha(theme.surface, 0.94) : Qt.alpha(theme.canvas, 0.87)
    // The accent of the picture on screen fills Play, and colors links, focus rings and
    // selected controls. Controls on the artwork need the bright one in Light too.
    readonly property color artAccent: accentFor("dark")
    readonly property color accent: accentFor(light ? "light" : "dark")
    readonly property color accentHover: light ? Qt.tint(accent, "#1f000000") : Qt.tint(accent, "#29ffffff")
    /// Labels on the accent.
    readonly property color accentInk: light ? "#ffffff" : "#141416"
    /// The fill of selected controls.
    readonly property color selected: Qt.tint(theme.surface, Qt.alpha(accent, 0.18))

    // Main scales every page by the interface size, so lengths are in interface
    // pixels. `hair` is one pixel of the window, for lines that must stay sharp.
    property size window: Qt.size(1280, 800)
    readonly property real zoom: cfg.interfaceSize / 100
    readonly property real hair: 1 / zoom
    readonly property Geometry frame: Geometry {
        width: app.window.width / app.zoom
        height: app.window.height / app.zoom
        zoom: app.zoom
        light: app.light
    }

    readonly property var families: Qt.fontFamilies()
    readonly property string sans: linux ? "Noto Sans" : "Segoe UI"
    readonly property string serif: linux ? "Liberation Serif" : "Georgia"
    // Qt settles for a medium weight where a font has no semibold one, which
    // shows as text of the same width. Bold is closer to what the design asks for.
    component Sample: TextMetrics { font.pixelSize: 100; text: "Semibold" }
    readonly property Sample medium: Sample { font.family: app.sans; font.weight: Font.Medium }
    readonly property Sample semibold: Sample { font.family: app.sans; font.weight: Font.DemiBold }
    readonly property int strong: semibold.advanceWidth > medium.advanceWidth ? Font.DemiBold : Font.Bold
    // The mockups' typefaces for Home and the header, where they are installed.
    readonly property string homeSans: families.includes("Roboto") ? "Roboto" : sans
    readonly property string homeSerif: families.includes("Noto Serif") ? "Noto Serif" : serif

    // The artwork behind every page. `slide` was chosen last, `shown` is on
    // screen, which follows once the picture has been decoded.
    readonly property var pictures: JSON.parse(Backend.pictures())
    readonly property bool customArt: !!cfg.custom
    readonly property var slides: (customArt ? ["Custom"] : []).concat(pictures.map(picture => picture.name))
    readonly property string firstSlide: customArt ? "Custom" : cfg.picture
    property string slide: firstSlide
    property string shown: firstSlide
    onFirstSlideChanged: slide = firstSlide
    /// The title, file and colors of a slide.
    function picture(name) {
        return pictures.find(picture => picture.name === name) ?? {
            name: "Custom",
            title: "Custom artwork",
            subtitle: "Explore Eorzea",
            url: "https://na.finalfantasyxiv.com/game_manual/",
            file: cfg.custom,
            look: cfg.customLook
        }
    }
    // The accent of the picture on screen and its darkening behind Home's tabs. They
    // change over along with the picture, which has come as far as `change`.
    property var look: picture(firstSlide).look
    property var oldLook: look
    property real change: 1
    function accentFor(ground) {
        return Qt.tint(oldLook.accent[ground], Qt.alpha(look.accent[ground], change))
    }
    function scrim(part) {
        return oldLook.scrim[part] + (look.scrim[part] - oldLook.scrim[part]) * change
    }

    property string page: "Home"
    /// The arrangement of Home that --layout-drafts shows. The first is Home itself.
    property int draft: 0
    readonly property bool home: page === "Home" && !draft
    /// The player is asked whether to sign out. The answer applies to one launch route.
    property bool askSignOut: false
    readonly property string route: state.route
    onRouteChanged: askSignOut = false
    /// The button that opened a menu, the control to describe, and the button
    /// that copied a launch report.
    property Item menu: null
    property Item hinted: null
    property Item reporter: null
    property bool reported: false
    signal pick(string action, bool folder)

    function go(destination) {
        if (wizard || (destination === "Character" && state.play.active))
            return
        menu = null
        page = destination
    }
    function signOut() {
        if (page === "Character")
            go("Home")
        askSignOut = true
    }
    function send(action, value = "") {
        Backend.send(action, String(value))
    }
    function open(url) {
        Qt.openUrlExternally(url)
    }
    /// Open an article. Patch notes open in the launcher.
    function read(url) {
        if (content.patches.some(patch => patch.url === url)) {
            go("Patches")
            send("notes.read", url)
        } else {
            open(url)
        }
    }
    function bytes(n) {
        const units = ["B", "KiB", "MiB", "GiB", "TiB"]
        let i = 0
        while (n >= 1024 && i < units.length - 1) {
            n /= 1024
            ++i
        }
        return n.toFixed(i ? 1 : 0) + " " + units[i]
    }
    function eta(seconds) {
        const minutes = Math.floor(seconds / 60)
        if (minutes >= 60)
            return Math.floor(minutes / 60) + "h " + minutes % 60 + "m"
        return (minutes ? minutes + "m " : "") + seconds % 60 + "s"
    }
}
