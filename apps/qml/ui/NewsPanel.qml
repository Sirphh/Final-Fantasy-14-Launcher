pragma ComponentBehavior: Bound
import QtQuick

// Home's newest headlines, in mockup pixels.
Rectangle {
    id: panel
    property int rows: 4
    readonly property var stories: App.content.stories.slice(0, rows)
    readonly property color edge: Qt.alpha(App.theme.rule, 0.73)
    /// Window pixels for each of its own.
    property real density: App.zoom * App.frame.scale
    readonly property real hair: 1 / density
    implicitHeight: whole(App.frame.news(rows))
    radius: 8
    color: Qt.alpha(Qt.tint(App.theme.canvas, Qt.alpha(App.theme.surface, 0.72)), 0.92)
    border.color: edge
    border.width: hair
    border.pixelAligned: false
    function whole(length) {
        return App.frame.whole(length, density / App.zoom)
    }

    component Notice: Row {
        spacing: 8
        LabelText { anchors.verticalCenter: parent.verticalCenter; text: App.content.newsNotice; size: 12; muted: true }
        TextLink {
            visible: App.content.newsFailed
            text: "Retry"
            size: 12
            density: panel.density
            Accessible.name: "Retry news"
            onClicked: App.send("content.news")
        }
    }

    LabelText {
        id: heading
        x: 19
        y: 5 + (41 - height) / 2
        text: "News"
        size: 21
        font.weight: Font.Bold
    }
    Notice {
        visible: panel.stories.length > 0
        anchors.left: heading.right
        anchors.leftMargin: 12
        y: 7 + (41 - height) / 2
    }
    TextLink {
        id: all
        objectName: "allNews"
        padding: 1
        anchors.right: parent.right
        anchors.rightMargin: 17
        y: 9 + (41 - height) / 2
        text: "View All"
        suffix: "↗"
        density: panel.density
        onClicked: App.go("News")
    }
    Rectangle { x: 19; y: panel.whole(46); width: parent.width - 38; height: panel.hair; color: panel.edge }

    Item {
        x: panel.whole(12)
        width: parent.width - 2 * x
        Repeater {
            model: panel.stories
            PressButton {
                id: row
                required property int index
                required property var modelData
                y: panel.whole(47 + 39 * index)
                width: parent.width
                height: panel.whole(47 + 39 * (index + 1)) - y
                padding: 0
                bottomPadding: 1
                bottomInset: 1
                density: panel.density
                text: modelData.title
                hint: modelData.title
                hintLine: modelData.date
                hoverFill: App.theme.hover
                Accessible.role: Accessible.Link
                contentItem: Item {
                    Rectangle {
                        visible: row.index > 0
                        x: 7
                        y: -panel.hair
                        width: parent.width - 14
                        height: panel.hair
                        color: panel.edge
                    }
                    CategoryLabel {
                        id: category
                        x: 7
                        anchors.verticalCenter: parent.verticalCenter
                        category: row.modelData.category
                    }
                    LabelText {
                        anchors.left: category.right
                        anchors.leftMargin: 14
                        anchors.right: day.left
                        anchors.rightMargin: 14
                        anchors.verticalCenter: parent.verticalCenter
                        text: row.modelData.title
                        elide: Text.ElideRight
                    }
                    LabelText {
                        id: day
                        anchors.right: parent.right
                        anchors.rightMargin: 7
                        anchors.verticalCenter: parent.verticalCenter
                        text: row.modelData.day
                        size: 12
                        muted: true
                    }
                }
                onClicked: App.open(modelData.url)
            }
        }
    }

    // Without headlines, say why and offer other places to go.
    Item {
        visible: !panel.stories.length
        x: 19
        y: 47
        width: parent.width - 38
        height: parent.height - 47 - 6
        Notice {
            anchors.horizontalCenter: parent.horizontalCenter
            y: (parent.height - 38 - height) / 2
        }
        Rectangle { y: panel.whole(parent.y + parent.height - 38) - parent.y; width: parent.width; height: panel.hair; color: panel.edge }
        Row {
            y: parent.height - 38 + (38 - height) / 2
            spacing: (parent.width - guide.width - community.width - store.width) / 2
            TextLink { id: guide; text: "Play Guide"; suffix: "↗"; density: panel.density; url: "https://na.finalfantasyxiv.com/game_manual/" }
            TextLink { id: community; text: "Community"; suffix: "↗"; density: panel.density; url: "https://na.finalfantasyxiv.com/lodestone/community/" }
            TextLink { id: store; text: "Store"; suffix: "↗"; density: panel.density; url: "https://store.finalfantasyxiv.com/ffxivstore/en-us/" }
        }
    }
}
