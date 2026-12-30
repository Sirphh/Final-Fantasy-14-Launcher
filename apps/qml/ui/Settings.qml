import QtQuick
import QtQuick.Layouts

PageScroll {
    id: page
    readonly property bool game: App.page === "GameSettings"
    readonly property bool integrated: App.cfg.engine === "Integrated"
    onGameChanged: (contentItem as Flickable).contentY = 0
    ColumnLayout {
        width: page.availableWidth
        ColumnLayout {
            Layout.fillWidth: true
            Layout.margins: 24
            spacing: 16
            RowLayout {
                LabelText {
                    Layout.fillWidth: true
                    text: page.game ? "Game settings" : "Settings"
                    font.weight: Font.DemiBold
                    size: page.width > 650 ? 28 : 23
                }
                ActionButton {
                    text: "Setup wizard"
                    enabled: App.setup.canOpen
                    onClicked: App.send("setup.open")
                }
                ActionButton {
                    text: page.game ? "Manage game" : "Game settings"
                    onClicked: App.go(page.game ? "Manage" : "GameSettings")
                }
            }
            SetupText {
                visible: App.state.play.active
                text: "Preferences are read-only during integrated sign-in."
                color: App.theme.caution
            }
            SetupPanel {
                visible: !page.game
                title: "General"
                Preference { key: "close"; label: "Close launcher when the game starts" }
                Preference { visible: !App.cfg.close; key: "minimize"; label: "Minimize when the game starts" }
                Preference { visible: !App.cfg.close && App.cfg.minimize; key: "restore"; label: "Restore when the game exits" }
                Preference { key: "content.showOnHome"; label: "Show primary character on Home" }
                RowLayout {
                    ActionButton { text: "Activity"; onClicked: App.go("Activity") }
                    ActionButton { text: "Copy launch report"; onClicked: App.send("report") }
                }
            }
            SetupPanel {
                visible: !page.game
                enabled: App.canEdit
                title: "Appearance"
                GridLayout {
                    Layout.fillWidth: true
                    columns: page.width >= 740 ? 4 : 2
                    columnSpacing: 8
                    rowSpacing: 8
                    Repeater {
                        model: Object.keys(App.palettes.colors)
                        ActionButton {
                            required property string modelData
                            Layout.fillWidth: true
                            Layout.preferredWidth: 1
                            selected: App.cfg.theme === modelData
                            leftPadding: 27
                            horizontalPadding: 8
                            text: App.palettes.colors[modelData].name
                            onClicked: App.send("theme", modelData)
                            Rectangle {
                                anchors.left: parent.left
                                anchors.leftMargin: 12
                                anchors.verticalCenter: parent.verticalCenter
                                width: 11; height: 11; radius: 6
                                color: App.palettes.colors[parent.modelData].primaryBottom
                            }
                        }
                    }
                }
                LabelText { text: "Home artwork"; size: 16; font.weight: Font.Medium; Layout.topMargin: 7 }
                GridLayout {
                    Layout.fillWidth: true
                    columns: page.width >= 740 ? 4 : 2
                    columnSpacing: 8
                    rowSpacing: 8
                    Repeater {
                        model: ["","Dawntrail","Endwalker","Shadowbringers"]
                        ActionButton {
                            required property string modelData
                            Layout.fillWidth: true
                            Layout.preferredWidth: 1
                            text: modelData || "Theme default"
                            selected: (App.cfg.artwork || "") === modelData
                            onClicked: App.send("artwork",modelData)
                        }
                    }
                }
                Preference { visible: !App.cfg.art; key: "rotate"; label: "Rotate artwork every 30 seconds" }
                PathRow { field: "art"; title: "Custom artwork"; hint: "PNG or JPEG up to 64 MiB" }
                SetupText { visible: !!App.cfg.art; text: "Custom artwork takes priority and pauses rotation. Reset it to use the expansion artwork." }
                SetupText { visible: !!App.cfg.artError; color: App.theme.alert; text: App.cfg.artError }
                ColumnLayout {
                    visible: App.state.standard
                    spacing: 12
                    LabelText { text: "Interface"; size: 16; font.weight: Font.Medium; Layout.topMargin: 7 }
                    Flow {
                        Layout.fillWidth: true
                        spacing: 8
                        Repeater {
                            model: [["Standard","Standard (GPUI)"],["Qt","Qt (experimental)"]]
                            ActionButton {
                                required property var modelData
                                objectName: "interface" + modelData[0]
                                enabled: App.state.canSwitch
                                selected: App.cfg.interface === modelData[0]
                                text: modelData[1]
                                onClicked: App.send("interface", modelData[0])
                            }
                        }
                    }
                    SetupText {
                        text: App.state.canSwitch ? "Aethergate reopens when you switch. Both interfaces use the same settings and login."
                            : "Finish the active game, launcher or update before switching."
                    }
                }
            }
            SetupPanel {
                title: "Play options"
                enabled: App.canEdit
                EditionPicker { }
                LabelText { text: "Launcher engine"; font.weight: Font.DemiBold }
                Flow {
                    Layout.fillWidth: true
                    spacing: 6
                    Repeater {
                        model: App.linux ? [["Official","Official"],["External","XIVLauncher.Core"],["Integrated","Integrated sign-in"]]
                            : [["Official","Official"],["External","XIVLauncher"]]
                        ActionButton {
                            required property var modelData
                            text: modelData[1]
                            selected: modelData[0] === App.cfg.engine
                            onClicked: App.send("engine",modelData[0])
                        }
                    }
                }
                SetupText {
                    text: page.integrated ? "Use the setup wizard to verify the compatible companion. Steam also needs native Steam and the Aethergate hook for XLCore [XLM]."
                        : App.cfg.edition === "Steam" ? (App.linux && App.cfg.engine === "External" ? "Select XLCore [XLM] in Steam compatibility settings." : "Play opens Steam entry " + App.cfg.appId + ".")
                        : "The selected launcher handles credentials, patches and game startup."
                }
                LabelText { text: "Login"; font.weight: Font.DemiBold }
                Flow {
                    visible: page.integrated
                    Layout.fillWidth: true
                    spacing: 6
                    Repeater {
                        model: [[false,"Use saved login"],[true,"Ask every time"]]
                        ActionButton {
                            required property var modelData
                            text: modelData[1]
                            selected: App.cfg.askForAccount === modelData[0]
                            onClicked: App.send("askForAccount", modelData[0])
                        }
                    }
                }
                SetupText {
                    text: !page.integrated ? "Sign in, sign out and change accounts in the "
                            + (App.cfg.engine === "Official" ? "official launcher." : App.linux ? "XIVLauncher.Core window." : "XIVLauncher window.")
                        : App.cfg.askForAccount ? "Play asks for an account each time. A saved login stays in XIVLauncher.Core until you sign out."
                        : "Play signs in with the login saved in XIVLauncher.Core, or asks for an account if there is none."
                }
                ActionButton {
                    objectName: "signOut"
                    visible: page.integrated
                    enabled: !App.state.busy
                    text: "Sign out…"
                    onClicked: App.signOut()
                }
                RowLayout {
                    ActionButton { text: "Manage game"; onClicked: App.go("Manage") }
                    ActionButton {
                        text: "XIVLauncher guide  ↗"
                        onClicked: Qt.openUrlExternally(App.linux ? "https://goatcorp.github.io/faq/steamdeck.html" : "https://goatcorp.github.io/")
                    }
                }
            }
            SetupPanel {
                enabled: App.canEdit
                title: "Square Enix Windows edition"
                PathRow { visible: App.linux; field: "prefix"; title: "Wine prefix"; hint: "Default ($WINEPREFIX or ~/.wine)" }
                PathRow { field: "boot"; title: "Boot executable"; hint: "Detect ffxivboot.exe or ffxivboot64.exe" }
                PathRow { field: "installer"; title: "Website installer"; hint: "Choose a downloaded ffxivsetup.exe" }
                RowLayout {
                    ActionButton { text: "Run installer"; enabled: !App.blocked && !!App.cfg.installer; onClicked: App.send("installer") }
                    ActionButton { text: "Official download  ↗"; onClicked: Qt.openUrlExternally("https://na.finalfantasyxiv.com/windows/download/") }
                }
            }
            SetupPanel {
                enabled: App.canEdit
                title: "Runtime"
                RowLayout {
                    visible: App.linux
                    Repeater {
                        model: ["Auto","Native","Flatpak"]
                        ActionButton {
                            required property string modelData
                            Layout.fillWidth: true
                            selected: App.cfg.steamClient === modelData
                            text: modelData
                            onClicked: App.send("steamClient",modelData)
                        }
                    }
                }
                SetupText {
                    visible: App.linux
                    text: "Auto uses a custom Steam executable if selected. Otherwise it prefers native Steam and checks for Flatpak."
                }
                PathRow { field: "steamCommand"; title: "Steam executable" }
                PathRow { visible: App.linux; field: "wineCommand"; title: "Wine executable" }
                PathRow { visible: App.linux; field: "companionCommand"; title: "Sign-in companion" }
                ActionButton {
                    visible: App.linux && page.integrated && App.cfg.edition === "Windows"
                    text: "Configure companion"
                    enabled: !App.blocked
                    onClicked: App.send("companion")
                }
            }
            Updates { visible: !page.game }
            Flow {
                Layout.fillWidth: true
                spacing: 5
                Repeater {
                    model: [["Mog Station","https://www.mogstation.com/"],["Support","https://support.na.square-enix.com/"],
                        ["Community","https://na.finalfantasyxiv.com/lodestone/community/"],["Online Store","https://store.finalfantasyxiv.com/ffxivstore/en-us/"]]
                    ActionButton {
                        required property var modelData
                        quiet: true
                        text: modelData[0] + "  ↗"
                        onClicked: Qt.openUrlExternally(modelData[1])
                    }
                }
            }
        }
    }
}
