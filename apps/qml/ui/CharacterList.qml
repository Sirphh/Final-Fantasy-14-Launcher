pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

// The saved characters.
Item {
    id: list
    readonly property var directory: App.content.character
    readonly property bool roomy: width >= 310
    /// The player is asked whether to remove the selected character.
    property bool removing: false
    signal discover

    Connections {
        target: App
        function onContentChanged() { if (list.directory.discovering) list.removing = false }
    }
    Rectangle {
        anchors.right: parent.right
        width: App.hair
        height: parent.height
        color: Qt.alpha(App.theme.muted, 0.29)
    }
    ColumnLayout {
        readonly property real inset: App.frame.whole(Math.min(App.frame.clamp(list.width * 0.08, 10, 30), Math.floor((list.width - 229) / 2)))
        x: inset
        y: 16
        width: parent.width - 2 * inset
        height: parent.height - 32
        spacing: 12

        RowLayout {
            Layout.topMargin: 12
            Layout.leftMargin: 4
            Layout.preferredHeight: 38
            LabelText { Layout.fillWidth: true; text: "Characters"; size: 18 }
            ActionButton {
                id: add
                objectName: "addCharacter"
                visible: !App.offline
                implicitWidth: 32
                implicitHeight: 32
                padding: 0
                horizontalPadding: 0
                radius: 5
                text: "+"
                size: 22
                hint: "Add character"
                Accessible.name: hint
                onClicked: list.discover()
            }
        }
        ScrollView {
            id: scroll
            Layout.fillWidth: true
            Layout.fillHeight: true
            contentWidth: availableWidth
            ScrollBar.horizontal.policy: ScrollBar.AlwaysOff
            ScrollBar.vertical.policy: contentHeight > height + 1 ? ScrollBar.AsNeeded : ScrollBar.AlwaysOff
            clip: true
            Column {
                width: scroll.availableWidth
                spacing: 4
                Repeater {
                    model: list.directory.saved
                    Rectangle {
                        id: row
                        required property var modelData
                        required property int index
                        readonly property bool current: !list.directory.discovering && modelData.id === list.directory.current
                        width: parent.width
                        height: 2 * App.hair + person.implicitHeight
                        radius: 6
                        color: over.hovered ? App.theme.hover : current ? App.theme.selected : "transparent"
                        border.width: App.hair
                        border.pixelAligned: false
                        border.color: Qt.alpha(App.theme.accent, current ? 0.78 : 0)
                        HoverHandler { id: over }
                        PressButton {
                            id: person
                            x: 4 + App.hair
                            y: App.hair
                            width: star.x - 4 - x
                            padding: 0
                            topPadding: 9
                            bottomPadding: 9
                            enabled: App.canEdit || row.current
                            text: row.modelData.name
                            Accessible.name: row.modelData.name + ", " + row.modelData.world
                            contentItem: RowLayout {
                                spacing: 8
                                Avatar { source: row.modelData.image; size: list.roomy ? 46 : 36 }
                                ColumnLayout {
                                    spacing: 0
                                    LabelText { Layout.fillWidth: true; text: row.modelData.name; size: list.roomy ? 16 : 14; wrapMode: Text.Wrap }
                                    LabelText { Layout.fillWidth: true; text: row.modelData.world; size: list.roomy ? 14 : 12; muted: true; wrapMode: Text.Wrap }
                                }
                            }
                            onClicked: App.send("content.select", row.modelData.id)
                        }
                        PressButton {
                            id: star
                            readonly property bool primary: row.index === 0
                            anchors.right: parent.right
                            anchors.rightMargin: 4 + App.hair
                            anchors.verticalCenter: parent.verticalCenter
                            padding: 5
                            enabled: App.canEdit
                            hint: primary ? "Primary character" : "Set as primary"
                            Accessible.name: hint + ", " + row.modelData.name
                            contentItem: LabelText {
                                text: star.primary ? "★" : "☆"
                                size: 18
                                color: star.hovered ? App.theme.focus : star.primary ? App.theme.accent : Qt.alpha(App.theme.muted, 0.52)
                            }
                            onClicked: if (!primary) App.send("content.primary", row.modelData.id)
                        }
                    }
                }
            }
        }
        SetupText {
            visible: !!text && !!list.directory.profile
            text: list.directory.loading ?? ""
            size: 12
            color: App.theme.link
        }
        TextLink {
            objectName: "removeCharacter"
            visible: !!list.directory.current && !list.directory.discovering && !list.removing
            padding: 1
            topPadding: 5
            bottomPadding: 5
            enabled: App.canEdit
            text: "Remove selected character"
            size: 12
            color: hovered ? App.theme.alert : App.theme.muted
            onClicked: list.removing = true
        }
        SetupText { visible: list.removing; text: "Remove this saved profile and its local snapshot?"; muted: false }
        RowLayout {
            visible: list.removing
            spacing: 8
            ActionButton {
                objectName: "confirmRemove"
                text: "Remove"
                ink: App.theme.alert
                enabled: App.canEdit
                onClicked: {
                    list.removing = false
                    App.send("content.remove", list.directory.current)
                }
            }
            ActionButton { text: "Cancel"; onClicked: list.removing = false }
        }
        SetupText { text: "The Lodestone   ·   © SQUARE ENIX"; size: 11 }
    }
}
