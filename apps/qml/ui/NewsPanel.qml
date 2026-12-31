pragma ComponentBehavior: Bound
import QtQuick

// Home's newest headlines, in mockup pixels.
Rectangle {
    id: panel
    property int rows: 4
    readonly property var stories: App.content.stories.slice(0, rows)
    readonly property color edge: Qt.alpha(App.theme.rule, 0.73)
    property real hair: App.hair / App.frame.scale
    implicitHeight: App.frame.news(rows)
    radius: 8
    color: Qt.alpha(Qt.tint(App.theme.canvas, Qt.alpha(App.theme.surface, 0.72)), 0.92)
    border.color: edge
    border.width: hair
    border.pixelAligned: false

    component Notice: Row {
        spacing: 8
        LabelText { text: App.content.newsNotice; size: 12; muted: true }
        TextLink {
            visible: App.content.newsFailed
            text: "Retry"
            size: 12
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
        onClicked: App.go("News")
    }
    Rectangle { x: 19; y: 46; width: parent.width - 38; height: panel.hair; color: panel.edge }

    Column {
        x: 12
        y: 47
        width: parent.width - 24
        Repeater {
            model: panel.stories
            PressButton {
                id: row
                required property int index
                required property var modelData
                width: parent.width
                height: 39
                padding: 0
                bottomPadding: 1
                bottomInset: 1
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
        Rectangle { y: parent.height - 38; width: parent.width; height: panel.hair; color: panel.edge }
        Row {
            anchors.horizontalCenter: parent.horizontalCenter
            y: parent.height - 38 + (38 - height) / 2
            spacing: 28
            TextLink { text: "The Lodestone"; suffix: "↗"; url: "https://na.finalfantasyxiv.com/lodestone/news/" }
            TextLink { text: "Play Guide"; suffix: "↗"; url: "https://na.finalfantasyxiv.com/game_manual/" }
            TextLink { text: "Community"; suffix: "↗"; url: "https://na.finalfantasyxiv.com/lodestone/community/" }
        }
    }
}
