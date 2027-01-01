pragma ComponentBehavior: Bound
import QtQuick

Sheet {
    id: page
    readonly property var feed: App.content
    // Longer lines are hard to read.
    limit: 960
    ContentPanel {
        spacing: 0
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
        SetupText { text: page.feed.patchNotice; topPadding: 8 + drop; bottomPadding: 12 - drop }
        Repeater {
            // A number keeps the notes that are open when the list is refreshed.
            model: page.feed.patches.length
            PatchNotes { required property int index; patch: page.feed.patches[index] ?? { title: "", url: "" } }
        }
    }
}
