import QtQuick
import QtQuick.Layouts

PageScroll {
    id: rail
    property bool steam: App.cfg.edition === "Steam"
    property bool mismatch: steam && App.setup.steam === "OtherEdition"
    readonly property var character: App.content.primary
    background: Rectangle {
        gradient: Gradient {
            GradientStop { position: 0; color: App.theme.raised }
            GradientStop { position: 0.6; color: App.theme.surface }
        }
    }

    ColumnLayout {
        width: rail.availableWidth
        spacing: 0
        ColumnLayout {
            Layout.fillWidth: true
            Layout.margins: rail.width < 290 ? 14 : 22
            spacing: rail.height < 555 ? 9 : 14
            LabelText {
                size: 12
                font.letterSpacing: 1.6
                font.weight: Font.DemiBold
                color: App.theme.accent
                text: "GAME VERSION"
            }
            EditionPicker { enabled: App.canEdit }
            PlayButton { }
            LabelText {
                Layout.fillWidth: true
                font.weight: Font.DemiBold
                text: App.state.stage
                wrapMode: Text.Wrap
            }
            Meter { reading: App.state.play.patch }
            ActionButton {
                visible: App.state.cancel
                Layout.fillWidth: true
                text: "Cancel sign-in"
                onClicked: App.send("cancel")
            }
            ActionButton {
                visible: App.state.fallback
                enabled: !App.blocked
                Layout.fillWidth: true
                text: "Open external launcher"
                onClicked: App.send("fallback")
            }
            SetupText {
                size: 13
                text: App.state.route + (App.setup.version ? "\nBuild " + App.setup.version : "")
            }
            SetupText {
                size: 13
                text: rail.mismatch ? "Files for the other Steam edition were found. Check your account license." : App.setup.state
                color: rail.mismatch ? App.theme.caution : App.theme.muted
            }
            ActionButton {
                visible: rail.mismatch && !App.blocked && !App.state.retry
                text: App.cfg.trial ? "Use full game" : "Use free trial"
                onClicked: App.send("trial", !App.cfg.trial)
            }
            ActionButton {
                visible: rail.steam && (App.state.waiting || App.state.retry || App.setup.steam !== "Found")
                text: "Open Steam library  ↗"
                onClicked: App.send("steam")
            }
            Rectangle { Layout.fillWidth: true; implicitHeight: 1; color: App.theme.rule }
            Repeater {
                model: [["Manage game","Manage"],["Integrity check","Check"],["Game settings","GameSettings"]]
                ActionButton {
                    id: shortcut
                    required property var modelData
                    Layout.fillWidth: true
                    quiet: true
                    padding: 7
                    horizontalPadding: 4
                    text: modelData[0]
                    contentItem: RowLayout {
                        LabelText { Layout.fillWidth: true; text: shortcut.text }
                        LabelText { text: "›"; size: 18; muted: true }
                    }
                    onClicked: {
                        App.go(modelData[1] === "Check" ? "Manage" : modelData[1])
                        if (modelData[1] === "Check") App.send("setup.check")
                    }
                }
            }
            Card {
                Layout.fillWidth: true
                visible: !!rail.character
                implicitHeight: summary.implicitHeight + 20
                RowLayout {
                    id: summary
                    anchors.centerIn: parent
                    width: parent.width - 20
                    Image {
                        visible: !!source.toString()
                        Layout.preferredHeight: 44
                        Layout.preferredWidth: 44
                        source: rail.character?.image || ""
                        asynchronous: true
                    }
                    ColumnLayout {
                        LabelText {
                            text: rail.character?.name || ""
                            font.weight: Font.DemiBold
                            Layout.fillWidth: true
                            elide: Text.ElideRight
                        }
                        SetupText { text: rail.character?.job || ""; size: 12 }
                    }
                }
                TapHandler {
                    enabled: !App.state.play.active
                    onTapped: { App.send("content.select", rail.character.id); App.go("Character") }
                }
            }
            ActionButton {
                Layout.fillWidth: true
                visible: !!App.cfg.pinnedWorld
                text: App.cfg.pinnedWorld
                contentItem: ColumnLayout {
                    LabelText { text: App.cfg.pinnedWorld; color: App.theme.link }
                    SetupText { text: App.content.pinned; size: 12 }
                }
                onClicked: { App.send("content.revealPin"); App.go("Worlds") }
            }
        }
    }
}
