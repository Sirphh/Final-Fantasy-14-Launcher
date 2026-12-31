import QtQuick
import Aethergate.Native 1.0

// A headline, with its banner if it is a topic.
PressButton {
    id: card
    required property var modelData
    text: modelData.title
    radius: 8
    padding: App.hair
    fill: App.theme.surface
    hoverFill: App.theme.hover
    edge: App.theme.rule
    Accessible.role: Accessible.Link
    contentItem: Item {
        implicitHeight: banner.height + words.height + 24
        Item {
            id: banner
            visible: card.modelData.banner
            width: parent.width
            height: visible ? width * 188 / 720 : 0
            clip: true
            // Hold the place of a banner that is still loading.
            Rectangle {
                visible: !picture.ready
                width: parent.width
                height: parent.height + radius
                radius: 7
                color: App.theme.raised
            }
            Picture {
                id: picture
                anchors.fill: parent
                source: card.modelData.image
                radius: 7
                roundBottom: false
                density: App.zoom
            }
        }
        Column {
            id: words
            x: 12
            y: banner.height + 12
            width: parent.width - 24
            spacing: 8
            Item {
                width: parent.width
                height: category.height
                CategoryLabel { id: category; category: card.modelData.category }
                LabelText {
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    text: card.modelData.fullDate
                    size: 12
                    muted: true
                }
            }
            LabelText {
                width: parent.width
                text: card.text
                line: 20
                wrapMode: Text.Wrap
            }
        }
    }
    onClicked: App.open(modelData.url)
}
