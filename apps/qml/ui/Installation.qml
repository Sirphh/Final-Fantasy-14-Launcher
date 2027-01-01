import QtQuick
import QtQuick.Layouts

// What was found of the selected version of the game.
ContentPanel {
    id: card
    readonly property var game: App.setup
    readonly property var patch: App.content.patches[0] ?? null
    title: "Installation"
    size: 23
    spacing: 8
    actions: TextLink { objectName: "checkAgain"; text: "Check again"; size: 12; onClicked: App.send("setup.refresh") }
    LabelText { Layout.fillWidth: true; text: card.game.state; wrapMode: Text.Wrap }
    SetupText { visible: !!text; text: card.game.runtime; size: 12 }
    SetupText { visible: !!card.game.version; text: "Installed build · " + card.game.version; size: 12 }
    SetupText { visible: !!text; text: card.game.root; size: 12; wrapMode: Text.WrapAnywhere }
    Flow {
        Layout.fillWidth: true
        visible: App.cfg.edition === "Windows"
        spacing: 8
        ActionButton {
            visible: App.cfg.engine !== "Official"
            text: "Configure launcher"
            enabled: !App.blocked
            onClicked: App.send("setup.configure")
        }
        ActionButton {
            visible: App.cfg.engine === "Official"
            text: "Run installer"
            enabled: !App.blocked && !!card.game.installer
            onClicked: App.send("setup.run")
        }
    }
    Line { Layout.topMargin: 8; Layout.bottomMargin: 8 }
    Cap { visible: !!card.patch; text: App.content.patchesSaved ? "CACHED PATCH NOTES" : "LATEST PUBLISHED PATCH" }
    TextLink {
        Layout.maximumWidth: parent.width
        text: card.patch ? card.patch.title + " ›" : "Patch notes ↗"
        onClicked: App.read(card.patch?.url ?? App.content.archiveUrl)
    }
}
