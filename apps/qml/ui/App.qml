pragma Singleton
import QtQuick
import Aethergate.Native 1.0

QtObject {
    readonly property var state: JSON.parse(Backend.state)
    readonly property var cfg: JSON.parse(Backend.settings)
    readonly property var content: JSON.parse(Backend.content)
    readonly property var setup: JSON.parse(Backend.setup)
    readonly property var updates: JSON.parse(Backend.updates)
    readonly property Themes palettes: Themes {}
    readonly property var theme: palettes.colors[cfg.theme]
    readonly property bool linux: state.linux
    readonly property bool offline: state.offline
    readonly property bool canEdit: state.canEdit
    readonly property bool blocked: state.blocked
    readonly property bool error: state.error
    readonly property string message: state.message
    readonly property bool wizard: setup.open
    readonly property int homeRailWidth: 780
    property string page: "Home"
    property int draft: 0
    signal pick(string action, bool folder)
    signal signOut

    function go(destination) {
        if (!wizard && !(destination === "Character" && state.play.active))
            page = destination
    }
    function send(action, value = "") {
        Backend.send(action, String(value))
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
