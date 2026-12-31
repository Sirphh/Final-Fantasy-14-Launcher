import QtQuick
import QtQuick.Layouts

// Which version of the game the player has. On Windows this is the only step.
ContentPanel {
    id: step
    required property var draft
    readonly property bool steam: draft.edition === "Steam"
    readonly property bool chosen: !!draft.editionConfirmed
    readonly property bool typed: !!draft.accountConfirmed
    enabled: !App.setup.busy
    SetupText {
        text: App.linux ? "Choose the edition linked to your Square Enix service account."
            : "Choose the edition linked to your Square Enix account. Your launcher handles sign-in and game updates."
        size: 14
    }
    Cap { text: App.linux ? "EDITION" : "ACCOUNT EDITION" }
    RowLayout {
        spacing: 8
        Choice {
            objectName: "editionSteam"
            text: "Steam"
            selected: step.chosen && step.steam
            onClicked: App.send("setup.edition", "Steam")
        }
        Choice {
            objectName: "editionWindows"
            text: App.linux ? "Standalone Square Enix" : "Square Enix Windows"
            selected: step.chosen && !step.steam
            onClicked: App.send("setup.edition", "Windows")
        }
    }
    Cap { visible: types.visible; text: App.linux ? "ACCOUNT TYPE" : "STEAM LIBRARY ENTRY" }
    RowLayout {
        id: types
        visible: step.chosen && (App.linux || step.steam)
        spacing: 8
        Choice {
            objectName: "fullGame"
            text: "Full game"
            selected: step.typed && !step.draft.trial
            onClicked: App.send("setup.trial", "false")
        }
        Choice {
            objectName: "freeTrial"
            text: "Free trial"
            selected: step.typed && !!step.draft.trial
            onClicked: App.send("setup.trial", "true")
        }
    }
    Cap { visible: launchers.visible; text: "LAUNCHER" }
    RowLayout {
        id: launchers
        visible: !App.linux && !step.steam
        spacing: 8
        Choice { text: "Official"; selected: step.draft.engine === "Official"; onClicked: App.send("setup.engine", "Official") }
        Choice { text: "XIVLauncher"; selected: step.draft.engine === "External"; onClicked: App.send("setup.engine", "External") }
    }
    Line { visible: !App.linux }
    SetupText {
        visible: !App.linux || !!step.draft.scanning
        text: App.linux ? "Looking for launchers and game files…" : step.draft.launcher ?? ""
        size: App.linux ? 13 : 14
        color: step.draft.scanning ? App.theme.muted : step.draft.ready ? App.theme.online : App.theme.caution
    }
    SetupText {
        visible: !!step.draft.needsSettings
        text: "Continue to Game Settings to select a custom installation or download the official installer."
        size: 14
    }
    RowLayout {
        visible: !App.linux && !step.draft.scanning
        spacing: 12
        ActionButton { text: "Scan again"; onClicked: App.send("setup.scan") }
        TextLink { visible: step.steam && !step.draft.ready; text: "Get Steam ↗"; url: "https://store.steampowered.com/about/" }
    }
}
