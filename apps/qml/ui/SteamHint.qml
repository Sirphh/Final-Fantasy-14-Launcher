import QtQuick
import QtQuick.Layouts

// Tells the player when Steam's game files don't match the selected version.
ColumnLayout {
    id: steam
    readonly property string files: App.setup.steam
    readonly property bool mismatch: files === "OtherEdition"
    readonly property string selected: App.cfg.trial ? "Free Trial" : "Full Game"
    readonly property string other: App.cfg.trial ? "Full Game" : "Free Trial"
    readonly property bool needed: App.cfg.edition === "Steam" && !App.blocked && !App.state.retry && !!files && files !== "Found"
    Layout.fillWidth: true
    visible: needed
    spacing: 4
    SetupText {
        size: 12
        color: App.theme.caution
        text: steam.mismatch ? steam.selected + " selected · " + steam.other + " detected"
            : steam.files === "Missing" ? "Game files not found" : "Couldn’t inspect Steam libraries"
    }
    SetupText { visible: steam.mismatch; size: 11; text: "Files don’t confirm your account’s license." }
    Flow {
        Layout.fillWidth: true
        spacing: 12
        TextLink { visible: steam.mismatch; padding: 1; size: 12; text: "Use " + steam.other; onClicked: App.send("trial", !App.cfg.trial) }
        TextLink { padding: 1; size: 12; text: "Open Steam Library"; onClicked: App.send("steam") }
    }
}
