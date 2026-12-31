pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts

// The programs that can start the game, and what each still needs.
ColumnLayout {
    id: step
    readonly property var draft: App.setup.wizard ?? ({})
    readonly property var found: draft.detected ?? ({})
    readonly property bool steam: draft.edition === "Steam"
    readonly property bool official: draft.engine === "Official"
    readonly property bool external: draft.engine === "External"
    readonly property bool integrated: draft.engine === "Integrated"
    readonly property bool ready: !!draft.ready
    readonly property string guide: "https://goatcorp.github.io/faq/steamdeck.html"
    readonly property string companionGuide: "https://github.com/Sirphh/Final-Fantasy-14-Launcher/blob/main/docs/integrated-sign-in.md"
    spacing: 12

    component Path: GridLayout {
        id: path
        property string field: ""
        property string label: ""
        property string hint: ""
        columns: width >= 330 ? 2 : 1
        columnSpacing: 8
        ColumnLayout {
            spacing: 0
            LabelText { text: path.label }
            SetupText { text: step.draft[path.field] || path.hint; wrapMode: Text.WrapAnywhere }
        }
        ActionButton {
            text: "Browse…"
            Accessible.name: "Browse for " + path.label
            onClicked: App.pick("setup." + path.field + "." + step.draft.revision, path.field === "prefix")
        }
    }
    // Offers to add the companion, or the bridge that Steam needs.
    component Companion: ColumnLayout {
        spacing: 8
        SetupText {
            visible: !step.found.target
            text: "Install native XLCore [XLM] 0.4.0 with pre-launch hook support, then scan again to install the Aethergate bridge."
            color: App.theme.caution
        }
        SetupText {
            visible: !!step.found.target && !step.found.architecture
            text: "The supported companion build requires x86-64 Linux."
            color: App.theme.caution
        }
        SetupText {
            visible: !!step.found.canInstall
            text: !step.found.installed ? "Choose the publish folder of a compatible Aethergate companion build. Aethergate can copy it into your user data folder."
                : step.ready ? "The companion is installed. To update it, choose the publish folder of a newer build."
                : "The XLM companion is already in place. You can add the Aethergate Steam bridge and hook, or choose the publish folder of a newer build."
        }
        SetupText { visible: !!step.found.canInstall && !!text; text: step.found.source ?? ""; muted: false; wrapMode: Text.WrapAnywhere }
        Flow {
            Layout.fillWidth: true
            visible: !!step.found.canInstall
            spacing: 8
            ActionButton {
                objectName: "choosePublish"
                text: "Choose publish folder…"
                onClicked: App.pick("setup.source." + step.draft.revision, true)
            }
            ActionButton {
                objectName: "reviewInstall"
                visible: !!step.found.canReview
                text: "Review component install…"
                onClicked: App.send("setup.reviewInstall")
            }
        }
        TextLink {
            objectName: "companionGuide"
            text: step.found.target ? "Companion build and requirements ↗" : "Aethergate Steam companion guide ↗"
            url: step.companionGuide
        }
    }
    component Configure: ActionButton {
        visible: step.ready && !App.state.busy
        text: "Open XIVLauncher.Core"
        onClicked: App.send("setup.configure")
    }

    ContentPanel {
        ColumnLayout {
            visible: step.steam
            spacing: 8
            Cap { text: "STEAM CLIENT" }
            RowLayout {
                spacing: 8
                Repeater {
                    model: [["Auto", step.draft.customSteam ? "Configured runner" : "Automatic"], ["Native", "Native Steam"], ["Flatpak", "Flatpak Steam"]]
                    Choice {
                        required property var modelData
                        text: modelData[1]
                        selected: step.draft.client === modelData[0]
                        onClicked: App.send("setup.client", modelData[0])
                    }
                }
            }
            SetupText {
                visible: step.found.suggestedClient !== step.draft.client && step.found.suggestedClient !== "Auto"
                text: "Suggested client · " + step.found.suggestedClient + " Steam"
            }
        }
        Repeater {
            model: [
                ["Official", "Official launcher", "Steam starts the official launcher using Proton. Sign-in and game updates happen there.",
                    "Wine runs the Square Enix Windows launcher, which handles sign-in and game updates."],
                ["External", "External XIVLauncher.Core", "Steam opens XIVLauncher.Core through XLCore [XLM], chosen in the game’s Steam compatibility settings.",
                    "A separate XIVLauncher.Core window handles sign-in, patches, and game setup."],
                ["Integrated", "Integrated sign-in", "Aethergate shows sign-in and patch progress. Requires native Steam, XLCore [XLM], and the companion with its Steam bridge.",
                    "Aethergate shows sign-in and patch progress using the compatible XIVLauncher.Core companion."]
            ]
            PressButton {
                id: engine
                required property var modelData
                readonly property bool selected: step.draft.engine === modelData[0]
                objectName: "setupEngine" + modelData[0]
                Layout.fillWidth: true
                padding: 9
                leftPadding: 13
                rightPadding: 13
                text: modelData[1]
                fill: selected ? App.theme.selected : App.theme.raised
                hoverFill: App.theme.hover
                edge: selected ? App.theme.accent : App.theme.rule
                Accessible.role: Accessible.RadioButton
                Accessible.checked: selected
                contentItem: ColumnLayout {
                    spacing: 4
                    RowLayout {
                        spacing: 8
                        LabelText { text: engine.text; size: 15 }
                        Cap { visible: step.found.recommended === engine.modelData[0]; text: "Recommended" }
                    }
                    SetupText { text: engine.modelData[step.steam ? 2 : 3] }
                }
                onClicked: App.send("setup.engine", modelData[0])
            }
        }
    }

    ContentPanel {
        visible: step.steam
        title: "Steam setup"
        LabelText { text: "Library entry " + step.draft.entry + (step.draft.trial ? " · Free Trial" : " · Full Game") }
        ColumnLayout {
            visible: !step.found.steam
            spacing: 12
            SetupText {
                text: "Install your selected Steam client from your software center or use one of these downloads. Open Steam and sign in before scanning again."
                color: App.theme.caution
            }
            Flow {
                Layout.fillWidth: true
                spacing: 12
                TextLink { text: "Steam download ↗"; url: "https://store.steampowered.com/about/" }
                TextLink { text: "Steam on Flathub ↗"; url: "https://flathub.org/apps/com.valvesoftware.Steam" }
            }
        }
        ColumnLayout {
            visible: !!step.found.steam
            spacing: 12
            SetupText {
                text: step.found.games?.length ? "Game files found in this Steam client"
                    : "No game files found for this entry. Add the matching game or Free Trial in Steam, then select Install from your library."
                color: step.found.games?.length ? App.theme.online : App.theme.muted
            }
            SetupText { visible: !!text; text: (step.found.games ?? []).join("\n"); size: 12; wrapMode: Text.WrapAnywhere }
            SetupText {
                visible: step.official && !step.found.proton
                text: "In Steam, open this library entry’s Properties → Compatibility and select Proton. Steam downloads it when you start the entry."
                color: App.theme.caution
            }
            SetupText {
                visible: !step.official && !step.found.xlm
                text: "Install XLCore [XLM] for this Steam client. In the matching library entry’s Properties → Compatibility, select XLCore [XLM], then scan again."
                color: App.theme.caution
            }
            TextLink { visible: !step.official && !step.found.xlm; text: "XIVLauncher Steam setup ↗"; url: step.guide }
            SetupText {
                visible: step.integrated && !step.found.bridgeSupported
                text: "Integrated Steam sign-in requires native Steam. Choose the external launcher or switch to native Steam."
                color: App.theme.caution
            }
            Companion { visible: step.integrated && !!step.found.bridgeSupported }
        }
    }

    ContentPanel {
        visible: !step.steam && step.official
        title: "Wine setup"
        SetupText {
            visible: !step.found.wine
            text: "Install Wine from your Linux software center or follow WineHQ’s instructions for your distribution. Scan again when installed."
            color: App.theme.caution
        }
        TextLink { visible: !step.found.wine; text: "Wine installation instructions ↗"; url: "https://www.winehq.org/download" }
        Path { field: "prefix"; label: "Wine prefix"; hint: "Default Wine prefix ($WINEPREFIX or ~/.wine)" }
        Path { field: "boot"; label: "FFXIV boot executable"; hint: "No boot executable found in the selected prefix" }
        Cap { visible: !!step.found.prefixes?.length; text: "DETECTED WINE INSTALLATIONS" }
        Repeater {
            model: step.found.prefixes ?? []
            RowLayout {
                id: prefix
                required property var modelData
                required property int index
                spacing: 8
                SetupText { text: (prefix.modelData.game ? "Game files · " : "Boot executable · ") + prefix.modelData.prefix; wrapMode: Text.WrapAnywhere }
                ActionButton { visible: !prefix.modelData.selected; text: "Use this prefix"; onClicked: App.send("setup.usePrefix", prefix.index) }
            }
        }
        ColumnLayout {
            visible: !step.draft.boot
            spacing: 12
            SetupText { text: "Download and select the Square Enix installer for your account. FFXIV installs into the Wine prefix shown above." }
            TextLink {
                objectName: "installerDownload"
                text: step.draft.trial ? "Square Enix Free Trial download ↗" : "Square Enix installer download ↗"
                url: step.draft.trial ? "https://freetrial.finalfantasyxiv.com/na/download" : "https://na.finalfantasyxiv.com/windows/download/"
            }
            Path { field: "installer"; label: "FFXIV installer"; hint: "Select the downloaded ffxivsetup executable" }
            ActionButton {
                visible: !!step.found.installerReady && !App.state.busy
                text: "Run FFXIV installer"
                onClicked: App.send("setup.run")
            }
        }
    }

    ContentPanel {
        visible: !step.steam && step.external
        title: "XIVLauncher.Core setup"
        SetupText { text: step.found.xiv || "XIVLauncher.Core was not found."; size: 14; color: step.found.xiv ? App.theme.online : App.theme.caution }
        SetupText { text: "Install XIVLauncher from your software center or Flathub. Open it once to choose your game folder, Wine setup, and matching standalone full-game or trial account." }
        TextLink { visible: !step.found.xiv; text: "XIVLauncher on Flathub ↗"; url: "https://flathub.org/apps/dev.goats.xivlauncher" }
        Configure { }
    }

    ContentPanel {
        visible: !step.steam && step.integrated
        title: "Integrated sign-in setup"
        SetupText { text: "Configure the game folder and Wine in XIVLauncher.Core first. If XIVLauncher auto-login is enabled, select the matching account there." }
        SetupText { text: "Install aria2 and libsecret from your software center if needed. Saved accounts use your desktop’s Secret Service keyring." }
        SetupText { visible: step.ready; text: "Aethergate companion executable found"; color: App.theme.online }
        Configure { }
        Companion { }
    }

    ContentPanel {
        title: "Detected software"
        Flow {
            Layout.fillWidth: true
            spacing: 12
            Repeater {
                model: step.found.runtime ?? []
                Row {
                    id: program
                    required property var modelData
                    spacing: 4
                    Dot { anchors.verticalCenter: parent.verticalCenter; color: program.modelData[1] ? App.theme.online : App.theme.rule }
                    LabelText { text: program.modelData[0] + (program.modelData[1] ? " · Found" : " · Not found"); size: 12; muted: true }
                }
            }
        }
        SetupText { visible: !!text; text: (step.found.installs ?? []).join("\n") }
        SetupText {
            visible: step.steam && step.integrated
            text: step.found.bridge ? "Aethergate Steam bridge and hook found" : "Aethergate Steam bridge or hook missing"
            color: step.found.bridge ? App.theme.online : App.theme.muted
        }
        RowLayout {
            spacing: 8
            ActionButton { objectName: "scanAgain"; text: "Scan again"; onClicked: App.send("setup.scan") }
            ActionButton {
                visible: step.draft.engine !== step.found.recommended || !step.ready
                text: "Use recommended settings"
                onClicked: App.send("setup.recommend")
            }
        }
    }
}
