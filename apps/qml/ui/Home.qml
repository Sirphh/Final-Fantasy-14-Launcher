pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

PageScroll {
    id: page
    readonly property var stories: App.content.stories
    readonly property var features: App.content.features
    readonly property bool compact: availableWidth < 655
    readonly property int count: Math.max(3, Math.min(7,Math.floor((height * 0.46 - 85) / 42)))
    ColumnLayout {
        width: page.availableWidth
        spacing: 0
        RowLayout {
            visible: App.state.drafts
            Layout.margins: 9
            Repeater {
                model: ["Current","Play first","News desk","Compact console"]
                ActionButton {
                    required property int index
                    required property string modelData
                    selected: App.draft === index
                    text: modelData
                    onClicked: App.draft = index
                }
            }
        }
        Hero {
            visible: App.draft !== 3
            Layout.fillWidth: true
            Layout.preferredHeight: Math.max(232, Math.min(page.height * (App.draft === 2 ? 0.36 : 0.56), page.width * 0.59, 590))
        }
        RowLayout {
            visible: App.draft === 1 || App.draft === 3 || page.width < 650
            Layout.fillWidth: true
            Layout.margins: 12
            ActionButton { text: "Manage game"; onClicked: App.go("Manage") }
            ActionButton { text: "Game settings"; onClicked: App.go("GameSettings") }
            PlayButton { visible: App.state.drafts && App.draft !== 0 }
        }
        GridLayout {
            Layout.fillWidth: true
            Layout.margins: page.width < 620 ? 15 : 23
            columns: page.compact || App.draft === 2 ? 1 : 2
            columnSpacing: 20
            rowSpacing: 15
            ColumnLayout {
                Layout.fillWidth: true
                Layout.preferredWidth: page.width * 0.56
                Layout.alignment: Qt.AlignTop
                spacing: 4
                RowLayout {
                    LabelText { size: 23; text: "News"; font.weight: Font.DemiBold; Layout.fillWidth: true }
                    ActionButton { quiet: true; text: "View all  ›"; onClicked: App.go("News") }
                }
                Rectangle { Layout.fillWidth: true; implicitHeight: 1; color: App.theme.rule }
                SetupText { visible: !!text; text: App.content.newsNotice; Layout.topMargin: 9 }
                Repeater {
                    model: Math.min(page.stories.length, App.draft === 2 || App.draft === 3 ? 9 : page.count)
                    AbstractButton {
                        id: row
                        required property int index
                        readonly property var story: page.stories[index] || ({})
                        Layout.fillWidth: true
                        implicitHeight: 39
                        hoverEnabled: true
                        Accessible.name: story.title || ""
                        onClicked: Qt.openUrlExternally(story.url)
                        ToolTip.visible: (hovered || visualFocus) && line.truncated
                        ToolTip.text: (story.title || "").replace(/</g, "&lt;")
                        background: Rectangle {
                            radius: 5
                            color: row.hovered || row.visualFocus ? App.theme.hover : "transparent"
                        }
                        contentItem: RowLayout {
                            spacing: 10
                            LabelText {
                                size: 12
                                text: row.story.category || ""
                                color: row.story.category === "Maintenance" ? App.theme.caution : App.theme.accent
                            }
                            LabelText {
                                id: line
                                Layout.fillWidth: true
                                text: row.story.title || ""
                                elide: Text.ElideRight
                            }
                            LabelText { size: 12; muted: true; text: row.story.date || ""; visible: row.width > 355 }
                        }
                    }
                }
                RowLayout {
                    visible: !page.stories.length
                    Layout.topMargin: 10
                    ActionButton { text: "The Lodestone  ↗"; onClicked: Qt.openUrlExternally("https://na.finalfantasyxiv.com/lodestone/news/") }
                    ActionButton { text: "Patch notes"; onClicked: App.go("Patches") }
                }
                ActionButton {
                    visible: !!App.cfg.pinnedWorld && page.compact
                    text: App.cfg.pinnedWorld + " · " + App.content.pinned
                    onClicked: { App.send("content.revealPin"); App.go("Worlds") }
                }
            }
            GridLayout {
                Layout.fillWidth: true
                Layout.alignment: Qt.AlignTop
                Layout.preferredWidth: page.width * 0.34
                columns: page.compact || App.draft === 2 ? 2 : 1
                columnSpacing: 12; rowSpacing: 12
                Repeater {
                    model: 2
                    AbstractButton {
                        id: tile
                        required property int index
                        readonly property var feature: page.features[index]
                        Layout.fillWidth: true
                        Layout.preferredWidth: 1
                        Layout.preferredHeight: Math.max(98, Math.min(165,(page.height * 0.44 - 62) / 2))
                        clip: true
                        hoverEnabled: true
                        Accessible.name: caption.text
                        onClicked: Qt.openUrlExternally(feature?.url || (index ? "https://na.finalfantasyxiv.com/lodestone/community/" : "https://na.finalfantasyxiv.com/game_manual/"))
                        Image {
                            anchors.fill: parent
                            source: tile.feature?.image || (tile.index ? "qrc:/art/crossroads.jpg" : "qrc:/art/pictomancer.jpg")
                            fillMode: Image.PreserveAspectCrop
                            asynchronous: true
                            scale: tile.hovered || tile.visualFocus ? 1.055 : 1
                            Behavior on scale { NumberAnimation { duration: 240; easing.type: Easing.OutCubic } }
                        }
                        Rectangle {
                            anchors.fill: parent
                            border.color: tile.visualFocus ? App.theme.focus : "#44ffffff"
                            gradient: Gradient {
                                orientation: Gradient.Horizontal
                                GradientStop { position: 0; color: "#f0050c1c" }
                                GradientStop { position: 1; color: "#40051021" }
                            }
                        }
                        Column {
                            anchors.left: parent.left
                            anchors.leftMargin: 16
                            anchors.verticalCenter: parent.verticalCenter
                            width: parent.width - 30
                            spacing: 6
                            LabelText { text: tile.feature?.category || "LODESTONE"; size: 11; font.letterSpacing: 1.6; color: "#c4e6ff" }
                            LabelText {
                                id: caption
                                text: tile.feature?.title || (tile.index ? "Community" : "Game guide")
                                font.family: "serif"
                                font.weight: Font.DemiBold
                                size: width > 268 ? 20 : 17
                                color: "white"
                                width: parent.width
                                wrapMode: Text.Wrap
                                maximumLineCount: 2
                                elide: Text.ElideRight
                            }
                        }
                    }
                }
            }
        }
    }
}
