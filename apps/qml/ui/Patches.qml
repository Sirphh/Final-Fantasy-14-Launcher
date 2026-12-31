pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts

Sheet {
    id: page
    readonly property var feed: App.content
    limit: Infinity
    ContentPanel {
        PageHeading {
            title: "Patch Notes"
            size: 22
            plain: true
            ActionButton {
                visible: !App.offline && !page.feed.promotionsLoading
                text: "Refresh"
                onClicked: App.send("content.patches")
            }
            TextLink { text: "Full archive ↗"; url: page.feed.archiveUrl }
        }
        SetupText { text: page.feed.patchNotice }
        Repeater {
            model: page.feed.patches
            ColumnLayout {
                id: note
                required property var modelData
                spacing: 8
                Line { }
                TextLink {
                    Layout.maximumWidth: note.width
                    size: 15
                    text: note.modelData.title + "   ↗"
                    url: note.modelData.url
                }
            }
        }
    }
}
