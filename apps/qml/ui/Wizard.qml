pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts

Item {
    id: root

    readonly property var draft: App.setup.wizard || ({})
    readonly property bool steam: draft.edition === "Steam"
    readonly property bool account: draft.step === "Account"
    readonly property bool review: draft.step === "Review"
    readonly property bool approval: !!draft.approval
    readonly property var request: draft.approval || ({})
    readonly property bool finish: !App.linux || review
    readonly property bool busy: !!App.setup.busy || !!draft.validating
    readonly property string section: approval ? "Consent" : draft.step || ""
    readonly property string error: draft.error || ""
    readonly property string client: draft.client === "Native" ? "Native Steam"
        : draft.client === "Flatpak" ? "Flatpak Steam"
        : draft.customSteam ? "Configured Steam runner" : "Automatic Steam selection"

    function scrollToTop() {
        if (page && page.contentItem instanceof Flickable)
            (page.contentItem as Flickable).contentY = 0
    }

    onSectionChanged: scrollToTop()
    onErrorChanged: if (error) scrollToTop()

    ColumnLayout {
        anchors.fill: parent
        spacing: 0

        PageScroll {
            id: page
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.minimumHeight: 0

            ColumnLayout {
                width: page.availableWidth
                spacing: 0

                ColumnLayout {
                    Layout.fillWidth: true
                    Layout.maximumWidth: 832
                    Layout.alignment: Qt.AlignHCenter
                    Layout.margins: 24
                    spacing: 14

                    RowLayout {
                        spacing: 8
                        LabelText {
                            size: 13
                            font.weight: Font.DemiBold
                            color: App.theme.link
                            text: "Setup wizard"
                        }
                        Item { Layout.fillWidth: true }
                        LabelText {
                            visible: App.linux
                            size: 13
                            muted: true
                            text: root.account ? "Account · 1 of 3" : root.review ? "Review · 3 of 3" : "Launcher · 2 of 3"
                        }
                        Repeater {
                            model: App.linux ? 3 : 0
                            Rectangle {
                                required property int index
                                width: 24
                                height: 4
                                radius: 2
                                color: index <= (root.account ? 0 : root.review ? 2 : 1) ? App.theme.accent : App.theme.rule
                            }
                        }
                    }

                    SetupText {
                        muted: false
                        size: root.width < 640 ? 24 : 28
                        font.weight: Font.DemiBold
                        text: root.account ? "Choose your FFXIV account"
                            : root.review ? "Review your launch settings"
                            : root.approval ? "Install companion components?"
                            : "Choose a launcher"
                    }

                    SetupText {
                        visible: !!root.error
                        text: root.error
                        color: App.theme.alert
                    }

                    SetupPanel {
                        visible: root.account
                        enabled: !root.busy

                        SetupText {
                            text: "Choose the edition linked to your Square Enix service account."
                        }

                        LabelText { text: "Edition"; font.weight: Font.DemiBold }
                        RowLayout {
                            spacing: 8
                            ActionButton {
                                Layout.fillWidth: true
                                text: "Steam"
                                selected: !!root.draft.editionConfirmed && root.steam
                                onClicked: App.send("setup.edition", "Steam")
                            }
                            ActionButton {
                                Layout.fillWidth: true
                                text: App.linux ? "Standalone Square Enix" : "Square Enix Windows"
                                selected: !!root.draft.editionConfirmed && !root.steam
                                onClicked: App.send("setup.edition", "Windows")
                            }
                        }

                        ColumnLayout {
                            visible: !!root.draft.editionConfirmed && (App.linux || root.steam)
                            spacing: 10
                            LabelText {
                                text: App.linux ? "Account type" : "Steam library entry"
                                font.weight: Font.DemiBold
                            }
                            RowLayout {
                                spacing: 8
                                ActionButton {
                                    Layout.fillWidth: true
                                    text: "Full game"
                                    selected: !!root.draft.accountConfirmed && !root.draft.trial
                                    onClicked: App.send("setup.trial", "false")
                                }
                                ActionButton {
                                    Layout.fillWidth: true
                                    text: "Free trial"
                                    selected: !!root.draft.accountConfirmed && !!root.draft.trial
                                    onClicked: App.send("setup.trial", "true")
                                }
                            }
                        }

                        ColumnLayout {
                            visible: !App.linux && !root.steam
                            spacing: 10
                            LabelText { text: "Launcher"; font.weight: Font.DemiBold }
                            RowLayout {
                                spacing: 8
                                ActionButton {
                                    Layout.fillWidth: true
                                    text: "Official"
                                    selected: root.draft.engine === "Official"
                                    onClicked: App.send("setup.engine", "Official")
                                }
                                ActionButton {
                                    Layout.fillWidth: true
                                    text: "XIVLauncher"
                                    selected: root.draft.engine === "External"
                                    onClicked: App.send("setup.engine", "External")
                                }
                            }
                        }

                        SetupText {
                            visible: !App.linux || !!root.draft.scanning
                            color: root.draft.scanning ? App.theme.muted
                                : root.draft.ready ? App.theme.online : App.theme.caution
                            text: App.linux ? "Looking for launchers and game files…" : root.draft.launcher || ""
                        }
                        SetupText {
                            visible: !!root.draft.needsSettings
                            text: "Continue to Game Settings to select a custom installation or download the official installer."
                        }
                        RowLayout {
                            visible: !App.linux && !root.draft.scanning
                            ActionButton {
                                visible: root.steam && !root.draft.ready
                                text: "Get Steam  ↗"
                                onClicked: Qt.openUrlExternally("https://store.steampowered.com/about/")
                            }
                            ActionButton {
                                text: "Scan again"
                                onClicked: App.send("setup.scan")
                            }
                        }
                    }

                    SetupText {
                        visible: !root.account && (!!root.draft.scanning || !!root.draft.installing)
                        color: App.theme.link
                        text: root.draft.installing ? "Installing and verifying companion components…"
                                                   : "Looking for launchers and game files…"
                    }

                    Loader {
                        Layout.fillWidth: true
                        visible: active
                        active: root.section === "Launcher" && !!root.draft.detected && !root.draft.installing
                        enabled: !root.busy
                        source: "SetupLauncher.qml"
                    }

                    SetupPanel {
                        visible: root.approval
                        title: root.request.destination ? "Companion publish folder" : "Existing XLM companion"
                        SetupText { text: root.request.source || ""; muted: false }
                        SetupText {
                            visible: !!root.request.destination
                            text: "Aethergate will install a private copy under " + root.request.destination
                        }
                        SetupText {
                            visible: !!root.request.replaces
                            text: root.request.steam ? "It replaces the companion in XLCore [XLM]. One that you installed by hand is kept beside it as xlcore-previous."
                                : "It replaces the companion Aethergate uses now. The current one stays on your disk."
                        }
                        SetupText {
                            visible: !!root.request.steam
                            text: "Aethergate will add the Steam bridge and pre-launch hook under " + root.request.steam
                        }
                        SetupText {
                            visible: !!root.request.steam
                            text: "Select XLCore [XLM] in the compatibility settings for Steam entry " + root.draft.entry + "."
                        }
                        SetupText {
                            text: "Aethergate runs the companion to verify compatibility before sign-in. Only install a build you trust. These files stay in your user folders even if you close the wizard."
                            color: App.theme.caution
                        }
                        SetupText {
                            visible: !!root.request.error
                            text: root.request.error || ""
                            color: App.theme.alert
                        }
                    }

                    SetupPanel {
                        visible: root.review && !root.draft.scanning
                        title: (root.steam ? "Steam" : "Standalone Square Enix") + (root.draft.trial ? " · Free trial" : " · Full game")
                        SetupText {
                            text: root.draft.engineLabel || ""
                            muted: false
                            size: 16
                        }
                        SetupText {
                            visible: root.steam
                            text: root.client + " · Library entry " + root.draft.entry
                        }
                        ColumnLayout {
                            visible: !root.steam && root.draft.engine === "Official"
                            spacing: 8
                            SetupText {
                                text: root.draft.prefix ? "Wine prefix · " + root.draft.prefix : "Default Wine prefix ($WINEPREFIX or ~/.wine)"
                            }
                            SetupText {
                                visible: !!root.draft.boot
                                text: "Game launcher · " + root.draft.boot
                            }
                            SetupText {
                                visible: !!root.draft.installer
                                text: "Game installer · " + root.draft.installer
                            }
                        }
                        SetupText {
                            visible: !root.steam && root.draft.engine === "Integrated"
                            text: "Companion · " + root.draft.command
                        }
                        Rectangle { Layout.fillWidth: true; implicitHeight: 1; color: App.theme.rule }
                        SetupText {
                            color: root.draft.ready ? App.theme.online : App.theme.caution
                            text: root.draft.ready
                                ? "The required launcher components were detected. The game may still need installation or patches."
                                : "Some setup is still needed. Save these choices and finish later, or go back for installation instructions."
                        }
                        SetupText {
                            visible: !!root.draft.existing
                            text: "Your other Aethergate preferences stay in place."
                        }
                    }
                }
            }
        }

        Rectangle { Layout.fillWidth: true; implicitHeight: 1; color: App.theme.rule }
        ColumnLayout {
            Layout.fillWidth: true
            Layout.maximumWidth: 832
            Layout.alignment: Qt.AlignHCenter
            Layout.leftMargin: 24
            Layout.rightMargin: 24
            Layout.topMargin: 12
            Layout.bottomMargin: 12
            spacing: 8
            SetupText {
                visible: !!root.draft.waiting || !!root.draft.validating || (root.approval && App.state.busy)
                text: root.draft.validating ? "Checking the selected path…"
                    : root.draft.waiting ? "Waiting for the external launcher to finish…"
                    : "Close the game before you install the components."
            }
            RowLayout {
                spacing: 8
                ActionButton {
                    enabled: !App.setup.busy
                    text: root.approval ? "Cancel install" : root.draft.firstRun ? "Skip setup" : "Close wizard"
                    onClicked: App.send("setup.dismiss")
                }
                Item { Layout.fillWidth: true }
                ActionButton {
                    visible: !root.account && !root.approval
                    enabled: !root.busy
                    text: "Back"
                    onClicked: App.send("setup.back")
                }
                ActionButton {
                    primary: true
                    enabled: !root.busy && !root.draft.scanning && !!root.draft.accountConfirmed
                        && (!root.approval || (!App.blocked && !root.request.error))
                        && (!root.finish || !root.draft.waiting)
                    text: root.draft.saving ? "Saving…"
                        : root.draft.installing ? "Installing…"
                        : root.approval ? "Install components"
                        : root.draft.needsSettings ? "Save and open Game Settings"
                        : root.finish ? (root.draft.unchanged ? "Done" : root.draft.existing ? "Apply launch changes" : "Save and finish")
                        : root.account ? "Continue" : "Review settings"
                    onClicked: App.send(root.approval ? "setup.install" : root.finish ? "setup.save" : "setup.next")
                }
            }
        }
    }
}
