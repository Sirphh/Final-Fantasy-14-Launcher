pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

PageScroll {
    id: page
    readonly property var directory: App.content.character
    readonly property bool wide: availableWidth >= 930
    readonly property bool searching: directory.discovering
    readonly property bool busy: !!directory.loading
    readonly property string selectedId: directory.current || ""
    property string removing: ""

    Component.onCompleted: App.send("content.open")
    onSelectedIdChanged: removing = ""
    onSearchingChanged: removing = ""
    Shortcut {
        sequence: "Escape"
        enabled: !App.state.play.prompt
        onActivated: {
            if (page.removing)
                page.removing = ""
            else if (page.searching && page.selectedId)
                App.send("content.open")
            else
                App.go("Home")
        }
    }

    function search() {
        if (searchButton.enabled)
            App.send("content.search", JSON.stringify([query.text, world.text]))
    }

    ColumnLayout {
        width: page.availableWidth
        spacing: 0

        ColumnLayout {
            Layout.fillWidth: true
            Layout.margins: 24
            spacing: 16

            RowLayout {
                spacing: 8
                LabelText {
                    Layout.fillWidth: true
                    size: page.width < 640 ? 23 : 28
                    font.weight: Font.DemiBold
                    text: page.searching ? "Add a character" : "Characters"
                }
                ActionButton {
                    visible: !page.searching && !App.offline
                    text: "+  Add character"
                    onClicked: {
                        query.clear()
                        world.clear()
                        App.send("content.discover")
                        Qt.callLater(() => query.forceActiveFocus(Qt.TabFocusReason))
                    }
                }
                ActionButton {
                    visible: page.searching && !!page.selectedId
                    text: "Cancel"
                    onClicked: App.send("content.open")
                }
            }

            GridLayout {
                Layout.fillWidth: true
                columns: page.wide && savedList.visible ? 2 : 1
                columnSpacing: 16
                rowSpacing: 14

                ColumnLayout {
                    id: savedList
                    visible: !!page.selectedId
                    Layout.alignment: Qt.AlignTop
                    Layout.fillWidth: true
                    Layout.maximumWidth: page.wide ? 262 : Infinity
                    Layout.preferredWidth: page.wide ? 262 : -1
                    spacing: 10

                    ContentPanel {
                        inset: 10
                        spacing: 6
                        LabelText {
                            Layout.leftMargin: 6
                            size: 12
                            muted: true
                            text: "SAVED PROFILES"
                            font.letterSpacing: 1.4
                        }
                        GridLayout {
                            Layout.fillWidth: true
                            columns: page.wide || width < 560 ? 1 : 2
                            rowSpacing: 4
                            columnSpacing: 8

                            Repeater {
                                model: page.directory.saved.length

                                RowLayout {
                                    id: entry
                                    required property int index
                                    readonly property var person: page.directory.saved[index] || {}
                                    readonly property bool current: !page.searching && person.id === page.selectedId
                                    Layout.fillWidth: true
                                    Layout.preferredWidth: 1
                                    spacing: 4

                                    AbstractButton {
                                        id: select
                                        Layout.fillWidth: true
                                        implicitHeight: Math.max(56, contentItem.implicitHeight + padding * 2)
                                        padding: 6
                                        enabled: App.canEdit || entry.person.id === page.selectedId
                                        hoverEnabled: true
                                        Accessible.name: (entry.person.name || "") + ", " + (entry.person.world || "")
                                        onClicked: App.send("content.select", entry.person.id)
                                        background: Rectangle {
                                            radius: 6
                                            color: entry.current ? App.theme.selected : select.hovered ? App.theme.hover : "transparent"
                                            border.width: select.visualFocus ? 2 : 0
                                            border.color: App.theme.focus
                                        }
                                        contentItem: RowLayout {
                                            spacing: 9
                                            Image {
                                                Layout.preferredWidth: 38
                                                Layout.preferredHeight: 38
                                                visible: !!entry.person.image
                                                asynchronous: true
                                                source: entry.person.image || ""
                                            }
                                            ColumnLayout {
                                                spacing: 3
                                                LabelText {
                                                    Layout.fillWidth: true
                                                    font.weight: Font.DemiBold
                                                    text: entry.person.name || ""
                                                    wrapMode: Text.Wrap
                                                }
                                                LabelText {
                                                    Layout.fillWidth: true
                                                    muted: true
                                                    size: 12
                                                    wrapMode: Text.Wrap
                                                    text: entry.person.world || ""
                                                }
                                            }
                                        }
                                    }
                                    ActionButton {
                                        Layout.preferredWidth: 38
                                        text: entry.index === 0 ? "★" : "☆"
                                        selected: entry.index === 0
                                        enabled: App.canEdit
                                        Accessible.name: (selected ? "Primary character, " : "Set primary character, ") + (entry.person.name || "")
                                        ToolTip.visible: hovered || visualFocus
                                        ToolTip.text: selected ? "Primary character" : "Set as primary"
                                        onClicked: if (!selected) App.send("content.primary", entry.person.id)
                                    }
                                }
                            }
                        }
                    }
                    ActionButton {
                        Layout.fillWidth: true
                        enabled: App.canEdit
                        selected: !!App.content.showOnHome
                        text: selected ? "Hide primary on Home" : "Show primary on Home"
                        onClicked: App.send("content.showOnHome", selected ? "false" : "true")
                    }
                }

                ColumnLayout {
                    id: body
                    Layout.fillWidth: true
                    Layout.alignment: Qt.AlignTop
                    spacing: 14

                    LabelText {
                        Layout.fillWidth: true
                        visible: App.offline && page.searching
                        muted: true
                        text: "Character search is offline. Reopen without --offline to find a public Lodestone profile."
                        wrapMode: Text.Wrap
                    }

                    ContentPanel {
                        visible: page.searching && !App.offline

                        LabelText {
                            Layout.fillWidth: true
                            text: "Find a public profile on the Lodestone. No sign-in required."
                            wrapMode: Text.Wrap
                        }
                        GridLayout {
                            Layout.fillWidth: true
                            columns: width < 610 ? 2 : 3
                            columnSpacing: 10
                            rowSpacing: 10
                            ColumnLayout {
                                Layout.columnSpan: parent.columns === 2 ? 2 : 1
                                Layout.fillWidth: true
                                LabelText { text: "Character name, ID or profile URL"; muted: true; size: 13 }
                                Field {
                                    id: query
                                    Layout.fillWidth: true
                                    Accessible.name: "Character name, ID or Lodestone profile URL"
                                    maximumLength: 512
                                    onAccepted: page.search()
                                }
                            }
                            ColumnLayout {
                                Layout.fillWidth: true
                                Layout.maximumWidth: parent.columns === 3 ? 184 : Infinity
                                LabelText { text: "Home world (optional)"; muted: true; size: 13 }
                                Field {
                                    id: world
                                    Layout.fillWidth: true
                                    Accessible.name: "Home world (optional)"
                                    maximumLength: 32
                                    onAccepted: page.search()
                                }
                            }
                            ActionButton {
                                id: searchButton
                                Layout.alignment: Qt.AlignBottom
                                primary: true
                                text: "Search"
                                enabled: !page.busy && query.text.trim().length > 0
                                onClicked: page.search()
                            }
                        }
                    }

                    RowLayout {
                        visible: !page.searching && !!page.selectedId
                        spacing: 8
                        ActionButton {
                            text: "Lodestone  ↗"
                            onClicked: Qt.openUrlExternally(page.directory.url)
                        }
                        ActionButton {
                            visible: !App.offline
                            enabled: !page.busy
                            text: "Refresh"
                            onClicked: App.send("content.refresh")
                        }
                        Item { Layout.fillWidth: true }
                        ActionButton {
                            visible: !page.removing
                            enabled: App.canEdit
                            text: "Remove…"
                            Accessible.name: "Remove selected character"
                            onClicked: page.removing = page.selectedId
                        }
                    }

                    ContentPanel {
                        visible: !!page.removing
                        border.color: App.theme.caution
                        LabelText {
                            Layout.fillWidth: true
                            text: "Remove this saved character and its local snapshot?"
                            wrapMode: Text.Wrap
                        }
                        RowLayout {
                            ActionButton {
                                text: "Cancel"
                                onClicked: page.removing = ""
                            }
                            ActionButton {
                                text: "Remove"
                                enabled: App.canEdit
                                onClicked: App.send("content.remove", page.removing)
                            }
                        }
                    }

                    LabelText {
                        Layout.fillWidth: true
                        visible: page.busy
                        text: page.directory.loading || ""
                        color: App.theme.link
                        wrapMode: Text.Wrap
                    }

                    LabelText {
                        Layout.fillWidth: true
                        visible: !!page.directory.notice
                        text: page.directory.notice || ""
                        color: App.theme.caution
                        wrapMode: Text.Wrap
                    }

                    Loader {
                        Layout.fillWidth: true
                        active: !!page.directory.profile
                        visible: active
                        sourceComponent: ContentProfile {}
                    }

                    LabelText {
                        Layout.fillWidth: true
                        visible: page.searching && !!page.directory.results
                        text: page.directory.results && page.directory.results.length
                              ? "Select a match to preview  ·  Up to 50 results"
                              : "No matches. Check the spelling or try a different home world."
                        muted: true
                        wrapMode: Text.Wrap
                    }

                    Repeater {
                        model: page.directory.results || []

                        ContentPanel {
                            id: result
                            required property var modelData
                            inset: 12
                            RowLayout {
                                ColumnLayout {
                                    LabelText {
                                        Layout.fillWidth: true
                                        text: result.modelData.name
                                        font.weight: Font.DemiBold
                                        wrapMode: Text.Wrap
                                    }
                                    LabelText {
                                        Layout.fillWidth: true
                                        muted: true
                                        text: result.modelData.world
                                        wrapMode: Text.Wrap
                                    }
                                }
                                ActionButton {
                                    text: "Preview"
                                    Accessible.name: "Preview " + result.modelData.name + " on " + result.modelData.world
                                    enabled: !page.busy
                                    onClicked: {
                                        App.send("content.preview", result.modelData.id);
                                        (page.contentItem as Flickable).contentY = 0
                                    }
                                }
                            }
                        }
                    }
                }
            }

            LabelText { text: "The Lodestone  ·  © SQUARE ENIX"; muted: true; size: 12 }
        }
    }
}
