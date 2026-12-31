import QtQuick
import QtQuick.Layouts

// What Home shows above the version: the primary character, the pinned World,
// and whatever needs attention before Play. Often that is nothing.
ColumnLayout {
    id: notices
    /// Signing in or out takes the place of all but errors.
    property bool form: false
    readonly property var character: App.state.play.active ? null : App.content.primary
    // The official Windows launcher still has to be installed or patched.
    readonly property bool missing: App.cfg.engine === "Official" && App.cfg.edition === "Windows" && App.setup.inspected && !App.setup.root
    readonly property bool told: !!App.message && !App.error && App.message !== "Settings saved."
    spacing: 8

    component Tag: PressButton {
        Layout.fillWidth: true
        radius: 5
        padding: 0
        topPadding: 9
        bottomPadding: 9
        leftPadding: 13
        rightPadding: 13
        fill: Qt.alpha(App.theme.canvas, 0.96)
        hoverFill: App.theme.hover
        edge: App.theme.rule
    }
    Tag {
        id: person
        objectName: "primaryCharacter"
        visible: !notices.form && !!notices.character
        text: notices.character?.name ?? ""
        hint: "Primary character"
        hintLine: "Saved Lodestone snapshot"
        contentItem: RowLayout {
            spacing: 12
            Avatar { source: notices.character?.image ?? ""; density: Math.min(1, App.zoom * App.frame.scale) }
            ColumnLayout {
                spacing: 0
                LabelText { Layout.fillWidth: true; text: person.text; size: 15; elide: Text.ElideRight }
                LabelText {
                    Layout.fillWidth: true
                    text: (notices.character?.job ?? "") + "  ·  " + (notices.character?.world ?? "")
                    size: 12
                    muted: true
                    elide: Text.ElideRight
                }
            }
        }
        onClicked: {
            App.send("content.select", notices.character.id)
            App.go("Character")
        }
    }
    Tag {
        id: world
        objectName: "pinnedWorld"
        readonly property var status: App.content.pinned
        visible: !notices.form && !!App.cfg.pinnedWorld
        text: App.cfg.pinnedWorld
        contentItem: ColumnLayout {
            spacing: 4
            RowLayout {
                spacing: 8
                Dot { color: App.theme[world.status.color] }
                // The layout rounds this limit down to whole pixels, which would shorten the name.
                LabelText { text: world.text; elide: Text.ElideRight; Layout.fillWidth: true; Layout.maximumWidth: Math.ceil(implicitWidth) }
                LabelText { text: world.status.status; size: 12; color: App.theme[world.status.color] }
                Item { Layout.fillWidth: true; Layout.preferredWidth: 1 }
            }
            LabelText { visible: !!text; text: world.status.checked; size: 11; muted: true }
        }
        onClicked: {
            App.send("content.revealPin")
            App.go("Worlds")
        }
    }
    Rectangle {
        Layout.fillWidth: true
        visible: !notices.form && (App.state.active || hint.needed || notices.missing || notices.told)
        implicitHeight: status.implicitHeight + 16
        radius: 8
        color: App.plate
        ColumnLayout {
            id: status
            x: 12
            y: 8
            width: parent.width - 24
            spacing: 4
            LaunchStatus { visible: App.state.active }
            SteamHint { id: hint }
            SetupText { visible: !App.state.active && notices.missing; text: App.setup.state; color: App.theme.caution }
            SetupText { visible: !App.state.active && notices.told; text: App.message; muted: false }
            CancelButton { Layout.fillWidth: false; Layout.topMargin: 4 }
        }
    }
    LaunchError { }
}
