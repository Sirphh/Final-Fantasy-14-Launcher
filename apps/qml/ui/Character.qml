import QtQuick

Item {
    id: page
    readonly property var directory: App.content.character
    readonly property bool searching: directory.discovering
    readonly property bool saved: !!directory.current
    readonly property var profile: directory.profile
    Component.onCompleted: App.send("content.open")

    /// Leave a question or the search. Returns whether there was one.
    function back() {
        if (list.removing) {
            list.removing = false
        } else if (searching && saved) {
            App.send("content.open")
            forceActiveFocus()
        } else {
            return false
        }
        return true
    }
    onSearchingChanged: Qt.callLater(rewind)
    function rewind() {
        (stage.contentItem as Flickable).contentY = 0
    }

    CharacterList {
        id: list
        width: App.frame.whole(Math.max(250, App.frame.width * App.zoom * 0.217))
        height: parent.height
        onDiscover: {
            App.send("content.discover")
            Qt.callLater(search.start)
        }
    }
    PageScroll {
        id: stage
        x: list.width
        width: parent.width - x
        height: parent.height
        contentHeight: Math.max(height, notice.height + (search.visible ? search.height : sheet.visible ? sheet.height : 0))

        SetupText {
            id: notice
            visible: App.error
            width: parent.width
            height: visible ? implicitHeight : 0
            padding: 12
            text: App.message
            color: App.theme.alert
        }
        CharacterSearch {
            id: search
            visible: page.searching
            y: notice.height
            width: parent.width
            onPreviewed: page.rewind()
        }
        CharacterProfile {
            id: sheet
            visible: !page.searching && !!page.profile
            y: notice.height
            width: parent.width
            person: visible ? page.profile : null
            stageHeight: stage.height
        }
        Column {
            visible: !page.searching && !page.profile
            x: (parent.width - width) / 2
            y: Math.max(24, (stage.height - height) / 2)
            spacing: 16
            LabelText { text: "Character profile"; size: 32; font.family: App.serif }
            LabelText {
                width: Math.min(implicitWidth, stage.width - 48)
                text: page.directory.notice || page.directory.loading || "Select a saved character."
                size: 15
                muted: true
                wrapMode: Text.Wrap
            }
            ProfileActions { visible: page.saved }
        }
    }
}
