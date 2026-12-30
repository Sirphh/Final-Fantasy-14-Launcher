pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts

PageScroll {
    id: page
    readonly property var game: App.setup
    readonly property var check: game.check
    readonly property bool mismatch: App.cfg.edition === "Steam" && game.steam === "OtherEdition"
    readonly property var patch: (App.content.patches || [])[0]
    ColumnLayout {
        width: page.availableWidth
        ColumnLayout {
            Layout.fillWidth: true
            Layout.margins: 24
            spacing: 16
            RowLayout {
                LabelText { text: "Manage game"; font.weight: Font.DemiBold; size: 27; Layout.fillWidth: true }
                ActionButton { text: "Game settings"; onClicked: App.go("GameSettings") }
            }
            SetupPanel {
                title: page.game.state
                SetupText { text: page.game.runtime; visible: !!text }
                SetupText { text: page.game.root; visible: !!text }
                SetupText { text: page.game.version ? "Game version · " + page.game.version : ""; visible: !!text }
                SetupText {
                    visible: page.mismatch
                    color: App.theme.caution
                    text: "Files for the other Steam edition were found. They don’t confirm your account’s license."
                }
                Flow {
                    Layout.fillWidth: true
                    spacing: 8
                    ActionButton {
                        visible: page.mismatch && !App.blocked && !App.state.retry
                        enabled: App.canEdit
                        text: App.cfg.trial ? "Use full game" : "Use free trial"
                        onClicked: App.send("trial", !App.cfg.trial)
                    }
                    ActionButton { text: "Refresh"; onClicked: App.send("setup.refresh") }
                    ActionButton { text: "Setup wizard"; enabled: App.setup.canOpen; onClicked: App.send("setup.open") }
                    ActionButton { visible: App.cfg.edition === "Steam"; text: "Steam library"; onClicked: App.send("steam") }
                    ActionButton {
                        visible: App.cfg.edition === "Windows" && App.cfg.engine !== "Official"
                        text: "Configure launcher"
                        enabled: !App.blocked
                        onClicked: App.send("setup.configure")
                    }
                    ActionButton {
                        visible: App.cfg.edition === "Windows" && App.cfg.engine === "Official"
                        text: "Run installer"
                        enabled: !App.blocked && !!page.game.installer
                        onClicked: App.send("setup.run")
                    }
                }
            }
            SetupPanel {
                title: "Integrity check"
                SetupText { text: "Check the headers of four key files. For a full repair, use the game launcher." }
                RowLayout {
                    enabled: !page.check.checking
                    ActionButton {
                        text: page.check.checking ? "Checking…" : "Check installation"
                        primary: true
                        onClicked: App.send("setup.check")
                    }
                    ActionButton { text: "Choose folder…"; onClicked: App.pick("setup.folder." + page.game.revision,true) }
                }
                SetupText { text: page.check.error || page.check.root || ""; visible: !!text; color: page.check.error ? App.theme.caution : App.theme.muted }
                Repeater {
                    model: page.check.files || []
                    RowLayout {
                        id: fileRow
                        required property var modelData
                        SetupText { text: fileRow.modelData[0]; muted: false }
                        LabelText { text: fileRow.modelData[1] ? "Passed" : "Missing or invalid"; color: fileRow.modelData[1] ? App.theme.online : App.theme.alert }
                    }
                }
            }
            SetupPanel {
                title: "Game updates"
                SetupText {
                    text: App.cfg.engine === "Integrated" ? "Play checks for patches after sign-in. Download progress appears in the launch panel."
                        : "The selected launcher downloads and applies available patches when you play."
                }
                Flow {
                    Layout.fillWidth: true
                    spacing: 8
                    ActionButton {
                        visible: !!page.patch
                        text: (page.patch?.title || "") + "  ↗"
                        onClicked: Qt.openUrlExternally(page.patch.url)
                    }
                    ActionButton { text: "Patch notes"; onClicked: App.go("Patches") }
                }
            }
        }
    }
}
