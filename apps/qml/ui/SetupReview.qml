import QtQuick

ContentPanel {
    id: step
    required property var draft
    readonly property bool steam: draft.edition === "Steam"
    readonly property bool wine: !steam && draft.engine === "Official"
    SetupText { text: (step.steam ? "Steam" : "Standalone Square Enix") + (step.draft.trial ? " · Free trial" : " · Full game"); size: 17; muted: false }
    SetupText { text: step.draft.engineLabel ?? ""; size: 15; muted: false }
    SetupText {
        visible: step.steam
        text: (step.draft.client === "Native" ? "Native Steam" : step.draft.client === "Flatpak" ? "Flatpak Steam"
            : step.draft.customSteam ? "Configured Steam runner" : "Automatic Steam selection") + " · library entry " + step.draft.entry
        size: 14
    }
    SetupText { visible: step.wine; text: step.draft.prefix ? "Wine prefix · " + step.draft.prefix : "Default Wine prefix ($WINEPREFIX or ~/.wine)" }
    SetupText { visible: step.wine && !!step.draft.boot; text: "Game launcher · " + step.draft.boot }
    SetupText { visible: step.wine && !!step.draft.installer; text: "Game installer · " + step.draft.installer }
    SetupText { visible: !step.steam && step.draft.engine === "Integrated"; text: "Companion · " + step.draft.command }
    Line { }
    SetupText {
        text: step.draft.ready ? "The required launcher components were detected. The game may still need installation or patches."
            : "Some setup is still needed. You can save these choices and finish later, or go back for installation instructions."
        color: step.draft.ready ? App.theme.online : App.theme.caution
    }
    SetupText { visible: !!step.draft.existing; text: "Your other Aethergate preferences stay in place." }
}
