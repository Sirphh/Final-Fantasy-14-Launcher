pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts

// The settings, or only those of the game.
Sheet {
    id: page
    readonly property bool game: App.page === "GameSettings"
    readonly property bool split: App.frame.content >= 1120
    limit: split ? 1200 : 760
    onGameChanged: (contentItem as Flickable).contentY = 0

    SetupText {
        visible: App.state.play.active
        text: "Preferences are read-only during integrated sign-in."
        size: 14
        color: App.theme.caution
    }
    PageHeading {
        visible: !page.game
        title: "Settings"
        ActionButton {
            objectName: "setupWizard"
            text: "Setup wizard"
            enabled: App.setup.canOpen
            onClicked: App.send("setup.open")
        }
    }
    GridLayout {
        columns: page.split ? 2 : 1
        columnSpacing: 12
        rowSpacing: 12
        ColumnLayout {
            Layout.alignment: Qt.AlignTop
            Layout.preferredWidth: 1
            spacing: 12
            GeneralSettings { visible: !page.game }
            AppearanceSettings { visible: !page.game }
            ArtworkSettings { visible: !page.game }
            Updates { visible: !page.game }
            PlayOptions { visible: page.game }
        }
        ColumnLayout {
            Layout.alignment: Qt.AlignTop
            Layout.preferredWidth: 1
            spacing: 12
            PlayOptions { visible: !page.game }
            WindowsEdition { }
            RuntimeSettings { }
        }
    }
    RowLayout {
        visible: !page.game
        spacing: 12
        Flow {
            Layout.fillWidth: true
            spacing: 12
            TextLink { text: "Mog Station ↗"; url: "https://www.mogstation.com/" }
            TextLink { text: "Square Enix support ↗"; url: "https://support.na.square-enix.com/" }
            TextLink { text: "Community ↗"; url: "https://na.finalfantasyxiv.com/lodestone/community/" }
            TextLink { text: "Online Store ↗"; url: "https://store.finalfantasyxiv.com/ffxivstore/en-us/" }
        }
        LabelText { text: "English (NA)"; size: 11; muted: true }
    }
}
