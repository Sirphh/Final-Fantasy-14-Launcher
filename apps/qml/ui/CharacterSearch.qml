pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts

// Finds public profiles on the Lodestone.
Item {
    id: search
    readonly property var directory: App.content.character
    readonly property var preview: directory.profile
    readonly property var results: directory.results
    readonly property bool compact: width < 670
    readonly property bool busy: !!directory.loading
    signal previewed

    /// Begin a new search.
    function start() {
        query.clear()
        world.clear()
        query.forceActiveFocus()
    }
    function find() {
        if (!busy)
            App.send("content.search", JSON.stringify([query.text, world.text]))
    }
    implicitHeight: page.height + page.y + page.inset

    ColumnLayout {
        id: page
        readonly property real inset: search.compact ? 16 : 36
        x: (search.width - width) / 2
        y: search.compact ? 28 : 74
        width: Math.min(840, search.width) - 2 * inset
        spacing: 16

        PageHeading {
            title: "Add a character"
            size: 32
            ActionButton { visible: !!search.directory.current; text: "Cancel"; onClicked: App.send("content.open") }
        }
        SetupText {
            visible: App.offline
            text: "Discovery is offline. Select a saved character or restart without --offline to search Lodestone."
            size: 15
        }
        ContentPanel {
            visible: !App.offline
            radius: 6
            SetupText { text: "Find a public Lodestone profile. No sign-in required."; size: 15; muted: false }
            GridLayout {
                columns: search.compact ? 1 : 3
                columnSpacing: 12
                rowSpacing: 12
                ColumnLayout {
                    spacing: 4
                    LabelText { text: "Character name, ID or profile URL"; size: 13; muted: true }
                    Field {
                        id: query
                        objectName: "characterQuery"
                        Layout.fillWidth: true
                        Accessible.name: "Character name, ID or Lodestone profile URL"
                        maximumLength: 512
                        onAccepted: search.find()
                    }
                }
                ColumnLayout {
                    Layout.fillWidth: search.compact
                    Layout.preferredWidth: search.compact ? -1 : 172
                    spacing: 4
                    LabelText { text: "Home world (optional)"; size: 13; muted: true }
                    Field {
                        id: world
                        Layout.fillWidth: true
                        Accessible.name: "Home world (optional)"
                        maximumLength: 32
                        onAccepted: search.find()
                    }
                }
                ActionButton {
                    objectName: "searchCharacters"
                    Layout.alignment: Qt.AlignBottom
                    Layout.fillWidth: search.compact
                    implicitHeight: 36
                    horizontalPadding: 21
                    primary: true
                    enabled: !search.busy
                    text: "Search"
                    onClicked: search.find()
                }
            }
        }
        SetupText { visible: !!text; text: search.directory.notice ?? ""; size: 14; color: App.theme.alert }
        SetupText { visible: !!text; text: search.directory.loading ?? ""; size: 14 }

        ContentPanel {
            visible: !!search.preview
            radius: 6
            RowLayout {
                spacing: 20
                Image {
                    visible: !!search.preview?.portrait
                    Layout.preferredWidth: search.compact ? 124 : 170
                    Layout.preferredHeight: search.compact ? 169 : 232
                    source: search.preview?.portrait ?? ""
                    fillMode: Image.PreserveAspectFit
                    mipmap: true
                }
                Avatar { visible: !search.preview?.portrait; source: search.preview?.image ?? ""; size: 100 }
                ColumnLayout {
                    spacing: 8
                    LabelText {
                        Layout.fillWidth: true
                        text: search.preview?.name ?? ""
                        size: search.compact ? 24 : 30
                        font.family: App.serif
                        wrapMode: Text.Wrap
                    }
                    SetupText { visible: !!text; text: search.preview?.title ?? ""; size: 15; color: App.theme.link }
                    SetupText { text: search.preview?.world ?? ""; size: 14; muted: false }
                    SetupText { text: search.preview?.job ?? ""; size: 14 }
                    ActionButton {
                        objectName: "saveCharacter"
                        Layout.topMargin: 8
                        implicitHeight: 38
                        horizontalPadding: 17
                        primary: true
                        enabled: App.canEdit && !App.offline && !search.busy
                        text: search.directory.saved.some(entry => entry.id === search.preview?.id) ? "View saved profile" : "Add character"
                        onClicked: App.send("content.save", search.preview.id)
                    }
                    TextLink { text: "Open on Lodestone ↗"; url: search.preview?.url ?? "" }
                }
            }
        }

        SetupText {
            visible: !!search.results
            text: search.results?.length ? "Select a match to preview · Up to 50 results"
                : "No characters found. Check the spelling or try another home world."
            size: search.results?.length ? 13 : 14
        }
        ColumnLayout {
            visible: !!search.results?.length
            spacing: 4
            Repeater {
                model: search.results ?? []
                PressButton {
                    id: match
                    required property var modelData
                    Layout.fillWidth: true
                    padding: 9
                    leftPadding: 13
                    rightPadding: 13
                    enabled: !search.busy
                    text: modelData.name
                    Accessible.name: "Preview " + modelData.name + ", " + modelData.world
                    fill: App.theme.surface
                    hoverFill: App.theme.hover
                    contentItem: RowLayout {
                        spacing: 8
                        LabelText { Layout.fillWidth: true; text: match.text; size: 15; elide: Text.ElideRight }
                        LabelText { text: match.modelData.world + "    ›"; size: 13; color: App.theme.link }
                    }
                    onClicked: {
                        App.send("content.preview", modelData.id)
                        search.previewed()
                    }
                }
            }
        }
    }
}
