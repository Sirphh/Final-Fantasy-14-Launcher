pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

PageScroll {
    id: page
    readonly property bool patches: App.page === "Patches"
    readonly property var feed: App.content
    readonly property var articles: (patches ? feed.patches : feed.stories) || []
    readonly property bool busy: !!(patches ? feed.promotionsLoading : feed.newsLoading)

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
                    text: page.patches ? "Patch notes" : "News & topics"
                }
                ActionButton {
                    visible: !App.offline
                    enabled: !page.busy
                    text: "Refresh"
                    onClicked: App.send(page.patches ? "content.patches" : "content.news")
                }
                ActionButton {
                    text: page.patches ? "Full archive  ↗" : "The Lodestone  ↗"
                    onClicked: Qt.openUrlExternally(page.patches ? page.feed.archiveUrl
                                                : "https://na.finalfantasyxiv.com/lodestone/news/")
                }
            }

            ContentCarousel {
                Layout.fillWidth: true
                visible: !page.patches && slides.length > 0
            }

            ContentPanel {
                inset: 8
                spacing: 0

                LabelText {
                    Layout.fillWidth: true
                    Layout.margins: 12
                    visible: text.length > 0
                    muted: true
                    text: (page.patches ? page.feed.patchNotice : page.feed.newsNotice) || ""
                    wrapMode: Text.Wrap
                }

                Repeater {
                    model: page.articles.length

                    AbstractButton {
                        id: article
                        required property int index
                        readonly property var entry: page.articles[index] || {}
                        Layout.fillWidth: true
                        hoverEnabled: true
                        padding: 12
                        implicitHeight: Math.max(50, contentItem.implicitHeight + 2 * padding)
                        Accessible.name: [entry.category, entry.title, entry.date].filter(Boolean).join(" · ")
                        onClicked: if (entry.url) Qt.openUrlExternally(entry.url)

                        background: Rectangle {
                            radius: 6
                            color: article.hovered ? App.theme.hover : "transparent"
                            border.width: article.visualFocus ? 2 : 0
                            border.color: App.theme.focus
                            Rectangle {
                                visible: article.index > 0 && !article.visualFocus
                                color: App.theme.rule
                                width: parent.width
                                height: 1
                            }
                        }

                        contentItem: RowLayout {
                            spacing: 14

                            Image {
                                visible: !!article.entry.image
                                Layout.preferredWidth: page.width < 650 ? 100 : 146
                                Layout.preferredHeight: page.width < 650 ? 58 : 76
                                source: article.entry.image || ""
                                fillMode: Image.PreserveAspectCrop
                                clip: true
                                asynchronous: true
                            }
                            ColumnLayout {
                                spacing: 4

                                RowLayout {
                                    visible: !page.patches
                                    spacing: 12

                                    LabelText {
                                        size: 12
                                        font.bold: true
                                        color: article.entry.category === "Maintenance" ? App.theme.caution : App.theme.link
                                        text: article.entry.category || ""
                                    }
                                    LabelText {
                                        muted: true
                                        size: 12
                                        text: article.entry.date || ""
                                    }
                                }
                                LabelText {
                                    Layout.fillWidth: true
                                    size: 15
                                    text: article.entry.title || ""
                                    wrapMode: Text.Wrap
                                }
                            }
                            LabelText {
                                color: App.theme.link
                                text: "↗"
                                size: 18
                            }
                        }
                    }
                }
            }

            RowLayout {
                visible: !page.patches
                spacing: 8

                ActionButton {
                    text: "Play guide  ↗"
                    onClicked: Qt.openUrlExternally("https://na.finalfantasyxiv.com/game_manual/")
                }
                ActionButton {
                    text: "Community  ↗"
                    onClicked: Qt.openUrlExternally("https://na.finalfantasyxiv.com/lodestone/community/")
                }
                ActionButton {
                    text: "Store  ↗"
                    onClicked: Qt.openUrlExternally("https://store.finalfantasyxiv.com/ffxivstore/en-us/")
                }
            }

            ContentPanel {
                visible: !page.patches
                RowLayout {
                    LabelText {
                        Layout.fillWidth: true
                        size: 19
                        font.weight: Font.DemiBold
                        text: "World status" + (page.feed.region ? "  ·  " + page.feed.region : "")
                        wrapMode: Text.Wrap
                    }
                    ActionButton {
                        text: "All worlds  ›"
                        onClicked: App.go("Worlds")
                    }
                }
                LabelText {
                    Layout.fillWidth: true
                    wrapMode: Text.Wrap
                    text: page.feed.worldNotice || ""
                    muted: true
                }
                Repeater {
                    model: page.feed.centers || []
                    RowLayout {
                        required property var modelData
                        LabelText { Layout.fillWidth: true; text: parent.modelData.name }
                        LabelText { color: App.theme[parent.modelData.color]; text: parent.modelData.summary }
                    }
                }
            }

            LabelText { text: "The Lodestone  ·  © SQUARE ENIX"; muted: true; size: 12 }
        }
    }
}
