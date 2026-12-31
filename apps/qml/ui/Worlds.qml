pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import Aethergate.Native 1.0

Sheet {
    id: page
    readonly property var feed: App.content
    readonly property string pin: App.cfg.pinnedWorld
    property Item pinnedRow: null
    limit: Infinity
    spacing: 16

    Connections {
        target: Backend
        function onEffect(action, value) {
            if (action === "revealWorld" && value === page.pin)
                Qt.callLater(page.revealWorld)
        }
    }
    function revealWorld() {
        if (!pinnedRow)
            return
        const view = contentItem as Flickable
        const y = pinnedRow.mapToItem(view.contentItem, 0, 0).y
        view.contentY = Math.max(0, Math.min(y - view.height / 3, view.contentHeight - view.height))
    }

    PageHeading {
        title: "World status"
        size: 34
        notice: page.feed.worldNotice
        ActionButton {
            visible: !App.offline && !page.feed.worldsLoading
            text: "Refresh"
            onClicked: App.send("content.worlds")
        }
        TextLink { text: "Official status ↗"; url: page.feed.worldsUrl }
    }
    // The pinned World may be missing from the list for now.
    RowLayout {
        visible: !!page.pin && !page.feed.pinRegion
        spacing: 8
        LabelText { text: page.pin; elide: Text.ElideRight }
        LabelText { text: "Status unavailable"; size: 12; muted: true }
        PinButton { world: page.pin }
    }
    Flow {
        Layout.fillWidth: true
        spacing: 8
        visible: page.feed.regions.length > 0
        Repeater {
            model: page.feed.regions
            ActionButton {
                required property string modelData
                text: modelData
                fill: modelData === page.feed.region ? App.theme.selected : App.theme.raised
                Accessible.role: Accessible.RadioButton
                Accessible.checked: modelData === page.feed.region
                onClicked: App.send("content.region", modelData)
            }
        }
    }
    GridLayout {
        readonly property int most: page.span >= 1180 ? 4 : page.span >= 980 ? 3 : page.span >= 565 ? 2 : 1
        visible: page.feed.centers.length > 0
        columns: Math.max(1, Math.min(most, page.feed.centers.length))
        columnSpacing: 16
        rowSpacing: 16
        Repeater {
            model: page.feed.centers
            ContentPanel {
                id: center
                required property var modelData
                Layout.alignment: Qt.AlignTop | Qt.AlignLeft
                Layout.preferredWidth: 1
                Layout.maximumWidth: 600
                spacing: 8
                RowLayout {
                    spacing: 8
                    Dot { color: App.theme[center.modelData.color] }
                    LabelText {
                        Layout.fillWidth: true
                        text: center.modelData.name
                        size: 24
                        font.family: App.serif
                        elide: Text.ElideRight
                    }
                    LabelText { text: center.modelData.summary; size: 12; muted: true }
                }
                Line { }
                Repeater {
                    model: center.modelData.worlds
                    Rectangle {
                        id: row
                        required property var modelData
                        readonly property bool pinned: page.pin === modelData.name
                        readonly property bool old: page.feed.stale && modelData.color !== "muted"
                        onPinnedChanged: if (pinned) page.pinnedRow = row
                        Component.onCompleted: if (pinned) page.pinnedRow = row
                        Layout.fillWidth: true
                        implicitHeight: info.implicitHeight
                        color: pinned ? App.theme.selected : "transparent"
                        RowLayout {
                            id: info
                            width: parent.width
                            spacing: 8
                            Dot { color: App.theme[row.modelData.color]; Layout.alignment: Qt.AlignTop; Layout.topMargin: 8 }
                            ColumnLayout {
                                Layout.alignment: Qt.AlignTop
                                spacing: 0
                                LabelText { Layout.fillWidth: true; text: row.modelData.name; line: 19; wrapMode: Text.Wrap }
                                SetupText { visible: !!text; text: row.modelData.details; size: 11; line: 16 }
                            }
                            ColumnLayout {
                                Layout.alignment: Qt.AlignTop
                                spacing: 0
                                LabelText {
                                    Layout.alignment: Qt.AlignRight
                                    text: row.modelData.status
                                    size: 12
                                    line: 19
                                    color: App.theme[row.modelData.color]
                                }
                                LabelText { visible: row.old; Layout.alignment: Qt.AlignRight; text: "Last known"; size: 11; line: 16; muted: true }
                            }
                            PinButton { world: row.modelData.name; Layout.alignment: Qt.AlignTop }
                        }
                    }
                }
            }
        }
        // Keep a lone card in its own column.
        Item { visible: page.feed.centers.length === 1; Layout.fillWidth: true }
    }
}
