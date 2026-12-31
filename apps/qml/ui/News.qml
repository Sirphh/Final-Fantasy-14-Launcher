pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts

Sheet {
    id: page
    readonly property var feed: App.content
    readonly property int across: App.frame.clamp(Math.floor((span + 14) / 294), 1, 3)
    // Topics come with a banner.
    readonly property var topics: feed.stories.filter(story => story.banner)
    readonly property var notices: feed.stories.filter(story => !story.banner)
    spacing: 14

    component Stories: GridLayout {
        id: stories
        property var list: []
        visible: list.length > 0
        columns: page.across
        columnSpacing: 14
        rowSpacing: 14
        Repeater {
            model: stories.list
            StoryCard { Layout.fillWidth: true; Layout.preferredWidth: 1; Layout.fillHeight: true }
        }
        // Cards keep their width where a row isn't full.
        Repeater {
            model: Math.max(0, page.across - stories.list.length)
            Item { Layout.fillWidth: true; Layout.preferredWidth: 1 }
        }
    }

    Promotions {
        Layout.fillWidth: true
        implicitHeight: App.frame.clamp(page.span * 0.25, 224, 300)
        visible: features.length > 0
    }
    PageHeading {
        title: "News & Topics"
        size: 21
        plain: true
        beside: true
        notice: page.feed.newsNotice
        ActionButton {
            objectName: "refreshNews"
            visible: !App.offline && !page.feed.newsLoading
            text: "Refresh"
            onClicked: App.send("content.news")
        }
        TextLink { text: "The Lodestone ↗"; url: "https://na.finalfantasyxiv.com/lodestone/news/" }
    }
    Stories { list: page.topics }
    LabelText {
        visible: page.topics.length > 0 && page.notices.length > 0
        Layout.topMargin: 8
        text: "Notices"
        size: 17
        font.weight: App.strong
    }
    Stories { list: page.notices }
    WorldSummary { columns: App.frame.clamp(Math.floor((page.span + 14) / 224), 1, 4); Layout.topMargin: 8 }
    Flow {
        Layout.fillWidth: true
        Layout.topMargin: 8
        spacing: 12
        TextLink { text: "Play Guide ↗"; url: "https://na.finalfantasyxiv.com/game_manual/" }
        TextLink { text: "Community ↗"; url: "https://na.finalfantasyxiv.com/lodestone/community/" }
        TextLink { text: "Store ↗"; url: "https://store.finalfantasyxiv.com/ffxivstore/en-us/" }
    }
}
