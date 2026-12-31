import QtQuick

// Describes the control under the pointer or with keyboard focus.
Item {
    id: overlay
    readonly property PressButton about: App.hinted as PressButton
    property bool shown: false
    onAboutChanged: {
        shown = false
        if (about) wait.restart()
        else wait.stop()
    }
    Timer {
        id: wait
        interval: 500
        onTriggered: {
            overlay.place()
            overlay.shown = true
        }
    }
    function place() {
        if (!about)
            return
        const below = about.mapToItem(overlay, about.width / 2, about.height)
        const above = about.mapToItem(overlay, 0, 0).y
        card.x = Math.max(6, Math.min(width - card.width - 6, below.x - card.width / 2))
        card.y = below.y + 6 + card.height > height - 6 ? Math.max(6, above - 6 - card.height) : below.y + 6
    }
    Card {
        id: card
        visible: overlay.shown && !!overlay.about && !App.menu
        radius: 5
        width: Math.min(340, Math.max(title.implicitWidth, line.implicitWidth) + 26)
        height: words.height + 26
        onHeightChanged: overlay.place()
        Column {
            id: words
            x: 13
            y: 13
            width: parent.width - 26
            spacing: 4
            LabelText {
                id: title
                width: parent.width
                text: overlay.about?.hint ?? ""
                color: App.theme.link
                font.weight: App.strong
                wrapMode: Text.Wrap
            }
            LabelText {
                id: line
                visible: !!text
                width: parent.width
                text: overlay.about?.hintLine ?? ""
                size: 13
                wrapMode: Text.Wrap
            }
        }
    }
}
