pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts

// Who signs in and updates the game.
ContentPanel {
    id: options
    readonly property string engine: App.cfg.engine
    title: "Play options"
    about: App.linux ? "Choose who handles account verification and updates."
        : "Steam accounts always open the selected Steam library entry."

    Cap { text: App.linux ? "LAUNCHER ENGINE" : "SQUARE ENIX WINDOWS LAUNCHER" }
    RowLayout {
        id: engines
        enabled: App.canEdit
        spacing: 4
        Repeater {
            model: App.linux ? [["Official", "Official"], ["External", "External XIVLauncher.Core"], ["Integrated", "Integrated sign-in"]]
                : [["Official", "Official"], ["External", "XIVLauncher"]]
            Choice {
                required property var modelData
                // The names differ too much in length to share a narrow card equally.
                Layout.preferredWidth: App.linux && engines.width < 560 ? implicitWidth : 1
                objectName: "engine" + modelData[0]
                text: modelData[1]
                selected: options.engine === modelData[0]
                onClicked: App.send("engine", modelData[0])
            }
        }
    }
    SetupText {
        text: App.linux ? "Integrated sign-in needs the Aethergate-compatible XIVLauncher.Core build. Native Steam also needs the Aethergate hook for XLCore [XLM]."
            : "XIVLauncher requires a separate installation. Choose your game folder there."
    }
    TextLink {
        text: App.linux ? "XIVLauncher setup guide  ↗" : "XIVLauncher for Windows ↗"
        url: App.linux ? "https://goatcorp.github.io/faq/steamdeck.html" : "https://goatcorp.github.io/"
    }

    Line { }
    Cap { text: "LOGIN" }
    RowLayout {
        visible: App.integrated
        enabled: App.canEdit
        spacing: 4
        Choice { text: "Use saved login"; selected: !App.cfg.askForAccount; onClicked: App.send("askForAccount", false) }
        Choice { text: "Ask every time"; selected: App.cfg.askForAccount; onClicked: App.send("askForAccount", true) }
    }
    SetupText {
        text: !App.integrated ? "Sign in, sign out and change accounts in the "
                + (options.engine === "Official" ? "official launcher." : App.linux ? "XIVLauncher.Core window." : "XIVLauncher window.")
            : App.cfg.askForAccount ? "Play asks for an account each time. A saved login stays in XIVLauncher.Core until you sign out."
            : "Play signs in with the login saved in XIVLauncher.Core, or asks for an account if there is none."
    }
    ActionButton {
        objectName: "signOut"
        visible: App.integrated
        enabled: !App.state.busy && !App.askSignOut
        text: "Sign out…"
        onClicked: App.signOut()
    }

    Line { }
    Cap { text: "STEAM LIBRARY ENTRY" }
    RowLayout {
        enabled: App.canEdit
        spacing: 4
        Choice { text: "Full Game"; selected: !App.cfg.steamTrial; onClicked: App.send("steamTrial", false) }
        Choice { text: "Free Trial"; selected: App.cfg.steamTrial; onClicked: App.send("steamTrial", true) }
    }
    SetupText { text: "Select the library entry that matches your Steam service account." }
}
