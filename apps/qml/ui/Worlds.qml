pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import Aethergate.Native 1.0

PageScroll {
    id: page
    readonly property var feed: App.content
    readonly property string pin: App.cfg.pinnedWorld || ""

    property Item pinnedRow
    Connections {
        target: Backend
        function onEffect(action, value) {
            if (action === "revealWorld" && value === page.pin)
                Qt.callLater(page.revealWorld)
        }
    }
    function revealWorld() {
        if (!pinnedRow) return
        const view = contentItem as Flickable
        const y = pinnedRow.mapToItem(view.contentItem, 0, 0).y
        view.contentY = Math.max(0, Math.min(y - view.height / 3, view.contentHeight - view.height))
    }

    ColumnLayout {
        width: page.availableWidth
        spacing: 0

        ColumnLayout {
            Layout.fillWidth: true
            Layout.margins: 24
            spacing: 14

            RowLayout {
                spacing: 8
                LabelText {
                    Layout.fillWidth: true
                    size: page.width < 640 ? 23 : 28
                    font.weight: Font.DemiBold
                    text: "World status"
                }
                ActionButton {
                    visible: !App.offline
                    enabled: !page.feed.worldsLoading
                    text: "Refresh"
                    onClicked: App.send("content.worlds")
                }
                ActionButton {
                    text: "Official status  ↗"
                    onClicked: Qt.openUrlExternally(page.feed.worldsUrl)
                }
            }

            LabelText {
                Layout.fillWidth: true
                wrapMode: Text.Wrap
                text: page.feed.worldNotice || ""
                color: page.feed.stale ? App.theme.caution : App.theme.muted
            }

            ContentPanel {
                visible: page.pin.length > 0
                border.color: App.theme.accent
                inset: 14

                RowLayout {
                    ColumnLayout {
                        spacing: 4
                        LabelText {
                            Layout.fillWidth: true
                            size: 17
                            font.weight: Font.DemiBold
                            text: page.pin + (page.feed.pinRegion ? "  ·  " + page.feed.pinRegion : "")
                            wrapMode: Text.Wrap
                        }
                        LabelText {
                            Layout.fillWidth: true
                            text: page.feed.pinned || ""
                            muted: true
                            wrapMode: Text.Wrap
                        }
                    }
                    ActionButton {
                        visible: !!page.feed.pinRegion
                        text: "Find world"
                        onClicked: App.send("content.revealPin")
                    }
                    ActionButton {
                        text: "Unpin"
                        Accessible.name: "Unpin " + page.pin
                        enabled: App.canEdit
                        onClicked: App.send("content.pin", "")
                    }
                }
            }

            Flow {
                id: regions
                Layout.fillWidth: true
                spacing: 8
                visible: regionButtons.count > 0

                Repeater {
                    id: regionButtons
                    model: (page.feed.regions || []).length
                    ActionButton {
                        required property int index
                        text: page.feed.regions[index] || ""
                        selected: text === page.feed.region
                        onClicked: App.send("content.region", text)
                    }
                }
            }

            GridLayout {
                Layout.fillWidth: true
                columns: Math.min(Math.max(1, centers.count), Math.max(1, Math.floor((width + 14) / 338)))
                columnSpacing: 14
                rowSpacing: 14

                Repeater {
                    id: centers
                    model: (page.feed.centers || []).length
                    ContentPanel {
                        id: center
                        required property int index
                        readonly property var dataCenter: page.feed.centers[index] || {}
                        Layout.alignment: Qt.AlignTop
                        Layout.preferredWidth: 1
                        inset: 10
                        spacing: 2

                        RowLayout {
                            Layout.margins: 6
                            spacing: 8
                            LabelText {
                                Layout.fillWidth: true
                                size: 20
                                font.weight: Font.DemiBold
                                text: center.dataCenter.name || ""
                                wrapMode: Text.Wrap
                            }
                            LabelText {
                                size: 12
                                color: App.theme[center.dataCenter.color || "muted"]
                                text: center.dataCenter.summary || ""
                            }
                        }

                        Rectangle { Layout.fillWidth: true; implicitHeight: 1; color: App.theme.rule }

                        Repeater {
                            model: (center.dataCenter.worlds || []).length

                            Rectangle {
                                id: row
                                required property int index
                                readonly property var world: (center.dataCenter.worlds || [])[index] || {}
                                readonly property bool pinned: page.pin === world.name
                                onPinnedChanged: if (pinned) page.pinnedRow = row
                                Component.onCompleted: if (pinned) page.pinnedRow = row
                                Layout.fillWidth: true
                                implicitHeight: info.implicitHeight + 16
                                radius: 6
                                color: pinned ? App.theme.selected : "transparent"

                                RowLayout {
                                    id: info
                                    x: 8
                                    y: 8
                                    width: Math.max(0, parent.width - 16)
                                    spacing: 8

                                    ColumnLayout {
                                        spacing: 3

                                        RowLayout {
                                            spacing: 8
                                            Rectangle {
                                                implicitWidth: 7
                                                implicitHeight: 7
                                                radius: 4
                                                color: App.theme[row.world.color || "muted"]
                                            }
                                            LabelText {
                                                Layout.fillWidth: true
                                                text: row.world.name || ""
                                                font.weight: Font.DemiBold
                                                wrapMode: Text.Wrap
                                            }
                                            LabelText {
                                                size: 12
                                                color: App.theme[row.world.color || "muted"]
                                                text: row.world.status || ""
                                            }
                                        }
                                        LabelText {
                                            Layout.fillWidth: true
                                            size: 12
                                            muted: true
                                            wrapMode: Text.Wrap
                                            text: (page.feed.stale && row.world.color !== "muted" ? "Last known  ·  " : "")
                                                  + (row.world.details || "")
                                            visible: text.length > 0
                                        }
                                    }

                                    ActionButton {
                                        enabled: App.canEdit
                                        text: row.pinned ? "Unpin" : "Pin"
                                        Accessible.name: text + " " + (row.world.name || "")
                                        selected: row.pinned
                                        onClicked: App.send("content.pin", row.pinned ? "" : row.world.name)
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
