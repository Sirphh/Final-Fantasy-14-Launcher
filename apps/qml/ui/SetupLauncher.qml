pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts

ColumnLayout {
    id: view
    readonly property var draft: App.setup.wizard || ({})
    readonly property var found: draft.detected || ({})
    readonly property bool steam: draft.edition === "Steam"
    readonly property bool integrated: draft.engine === "Integrated"
    readonly property bool official: draft.engine === "Official"
    readonly property bool wine: !steam && official
    spacing: 12
    SetupPanel {
        title: "Launcher engine"
        RowLayout {
            Repeater {
                model: [["Official","Official"], ["External","XIVLauncher.Core"], ["Integrated","Integrated sign-in"]]
                ActionButton {
                    required property var modelData
                    text: modelData[1]
                    Layout.fillWidth: true
                    Layout.preferredWidth: 1
                    horizontalPadding: 9
                    selected: view.draft.engine === modelData[0]
                    onClicked: App.send("setup.engine", modelData[0])
                }
            }
        }
        SetupText {
            text: view.integrated ? "Sign in here with the Aethergate companion. XIVLauncher.Core handles patches and credentials." :
                view.official ? "The official launcher handles login and patches." : "Use the external XIVLauncher.Core window for login and patches."
        }
        SetupText {
            text: "Recommended for this account · " + (view.found.recommended === "Integrated" ? "Integrated sign-in"
                : view.found.recommended === "External" ? "XIVLauncher.Core" : "Official launcher")
                + (view.steam ? " · Steam client " + view.found.suggestedClient : "")
        }
        RowLayout {
            ActionButton { text: "Use recommendation"; onClicked: App.send("setup.recommend") }
            ActionButton { text: "Scan again"; onClicked: App.send("setup.scan") }
        }
    }

    SetupPanel {
        visible: view.steam
        title: "Steam · " + view.draft.entry
        RowLayout {
            Repeater {
                model: ["Auto","Native","Flatpak"]
                ActionButton {
                    required property string modelData
                    Layout.fillWidth: true
                    text: modelData === "Auto" && view.draft.customSteam ? "Custom" : modelData
                    selected: view.draft.client === modelData
                    onClicked: App.send("setup.client",modelData)
                }
            }
        }
        SetupText {
            text: !view.found.steam ? "This Steam client was not found. Install Steam and open it once."
                : view.official ? (view.found.proton ? "Steam and Proton detected." : "Select Proton under the game’s Steam compatibility settings.")
                : !view.found.xlm ? "Install XIVLauncher.Core and select XLCore [XLM] in the game’s Steam compatibility settings."
                : "XLCore [XLM] detected."
        }
        SetupText {
            visible: view.integrated
            text: !view.found.bridgeSupported ? "Integrated Steam sign-in needs native Steam and the supported XLCore [XLM] tool."
                : view.found.bridge ? "Steam bridge detected."
                : !view.found.target ? "Install native XLCore [XLM] 0.4.0 with pre-launch hook support, then scan again to add the Aethergate bridge."
                : "Install the Aethergate Steam bridge before using integrated sign-in."
        }
        SetupText {
            text: view.found.games?.length ? view.found.games.join("\n") : "No matching game folder found. Install the selected entry in Steam."
        }
        Flow {
            Layout.fillWidth: true
            spacing: 8
            visible: !view.found.steam
            ActionButton {
                text: "Steam download  ↗"
                onClicked: Qt.openUrlExternally("https://store.steampowered.com/about/")
            }
            ActionButton {
                text: "Steam on Flathub  ↗"
                onClicked: Qt.openUrlExternally("https://flathub.org/apps/com.valvesoftware.Steam")
            }
        }
    }
    SetupPanel {
        visible: view.wine
        title: "Windows installation"
        SetupText {
            text: view.found.wine ? "Wine detected. The installer and Play use the same prefix." : "Wine was not found. Install Wine or set a custom Wine executable in Game settings."
        }
        ActionButton {
            visible: !view.found.wine
            text: "Wine installation instructions  ↗"
            onClicked: Qt.openUrlExternally("https://www.winehq.org/download")
        }
        Repeater {
            model: view.found.prefixes || []
            ActionButton {
                required property var modelData
                required property int index
                Layout.fillWidth: true
                text: modelData.prefix + (modelData.game ? "  ·  Game found" : "  ·  Boot only")
                selected: modelData.selected
                onClicked: App.send("setup.usePrefix", index)
            }
        }
        Repeater {
            model: [["prefix","Wine prefix","Default Wine prefix"], ["boot","Game launcher","Choose ffxivboot.exe or ffxivboot64.exe"],
                ["installer","Website installer","Choose ffxivsetup.exe"]]
            RowLayout {
                id: pathRow
                required property var modelData
                ColumnLayout {
                    LabelText { text: pathRow.modelData[1] }
                    SetupText { text: view.draft[pathRow.modelData[0]] || pathRow.modelData[2]; size: 13 }
                }
                ActionButton {
                    text: "Browse…"
                    onClicked: App.pick("setup." + pathRow.modelData[0] + "." + view.draft.revision, pathRow.modelData[0] === "prefix")
                }
            }
        }
        RowLayout {
            ActionButton {
                text: "Run installer"
                enabled: !!view.found.installerReady && !App.blocked
                onClicked: App.send("setup.run")
            }
            ActionButton {
                objectName: "installerDownload"
                readonly property string url: view.draft.trial ? "https://freetrial.finalfantasyxiv.com/na/download"
                    : "https://na.finalfantasyxiv.com/windows/download/"
                text: view.draft.trial ? "Free trial download  ↗" : "Official download  ↗"
                onClicked: Qt.openUrlExternally(url)
            }
        }
    }
    SetupPanel {
        visible: !view.official
        title: view.integrated ? "Compatible companion" : "XIVLauncher.Core"
        SetupText {
            visible: !view.steam
            text: view.integrated ? view.draft.command || "" : view.found.xiv || "Install XIVLauncher.Core before playing."
        }
        SetupText {
            visible: !view.steam
            text: view.integrated ? "Configure the game folder and Wine in XIVLauncher.Core first. Install aria2 and libsecret if needed. Saved accounts use your desktop’s Secret Service keyring."
                : "Open XIVLauncher.Core once to choose the game folder, Wine setup and matching full-game or trial account."
        }
        SetupText {
            visible: view.integrated && !view.found.architecture
            text: "Companion installation requires x86-64 Linux."
        }
        SetupText {
            visible: !!view.found.canInstall
            text: view.found.source || (!view.found.installed ? "Choose the publish folder of a compatible Aethergate companion build. Aethergate can copy it into your user data folder."
                : view.draft.ready ? "The companion is installed. To update it, choose the publish folder of a newer build."
                : "The XLM companion is already in place. You can add the Aethergate Steam bridge and hook, or choose the publish folder of a newer build.")
        }
        Flow {
            Layout.fillWidth: true
            spacing: 8
            ActionButton {
                visible: !!view.found.canInstall
                text: "Choose publish folder…"
                onClicked: App.pick("setup.source." + view.draft.revision, true)
            }
            ActionButton {
                visible: !!view.found.canInstall && !!view.found.canReview
                text: "Review installation"
                onClicked: App.send("setup.reviewInstall")
            }
            ActionButton {
                visible: !view.steam && !!view.draft.ready
                enabled: !App.blocked
                text: "Configure launcher"
                onClicked: App.send("setup.configure")
            }
            ActionButton {
                visible: !view.steam && !view.integrated && !view.found.xiv
                text: "XIVLauncher on Flathub  ↗"
                onClicked: Qt.openUrlExternally("https://flathub.org/apps/dev.goats.xivlauncher")
            }
            ActionButton {
                visible: view.integrated
                text: "Companion guide  ↗"
                onClicked: Qt.openUrlExternally("https://github.com/Sirphh/Final-Fantasy-14-Launcher/blob/main/docs/integrated-sign-in.md")
            }
            ActionButton {
                visible: view.steam || !view.integrated
                text: "XIVLauncher guide  ↗"
                onClicked: Qt.openUrlExternally("https://goatcorp.github.io/faq/steamdeck.html")
            }
        }
    }
    SetupPanel {
        title: "Detected on this computer"
        GridLayout {
            columns: 2
            Layout.fillWidth: true
            Repeater {
                model: view.found.runtime || []
                LabelText {
                    required property var modelData
                    text: (modelData[1] ? "✓  " : "–  ") + modelData[0]
                    color: modelData[1] ? App.theme.online : App.theme.muted
                    Layout.fillWidth: true
                }
            }
        }
        SetupText { visible: !!text; text: (view.found.installs || []).join("\n") }
    }
}
