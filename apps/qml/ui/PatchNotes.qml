pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts

// A patch, whose notes open below its title.
ColumnLayout {
    id: notes
    required property var patch
    readonly property var reading: App.reading[patch.url] ?? { open: false, sections: [], tables: [], pictures: {}, missing: [] }
    readonly property var text: App.notes[patch.url] ?? { loading: false, failed: false, saved: false, intro: [], sections: [] }
    readonly property string notice: text.loading ? "Loading the notes…"
        : text.failed ? (App.offline ? "These notes were not saved before you went offline." : "The Lodestone did not send these notes.")
        : text.saved && !App.offline ? "The Lodestone is unavailable. This is a saved copy." : ""
    spacing: 0
    Line { }
    Fold {
        Layout.fillWidth: true
        implicitHeight: 44
        text: notes.patch.title
        size: 16
        open: notes.reading.open
        onClicked: App.send("notes.toggle", notes.patch.url)
    }
    // Qt 6.4 can't load a bound component through a Loader. A closed patch has no blocks.
    Column {
        id: body
        Layout.fillWidth: true
        visible: notes.reading.open
        topPadding: 8
        bottomPadding: 12
        spacing: 8
        LabelText { visible: !!notes.notice; width: parent.width; text: notes.notice; size: 13; muted: true; wrapMode: Text.Wrap }
        Repeater {
            model: notes.reading.open ? notes.text.intro.length : 0
            NoteBlock { block: notes.text.intro[index] ?? {}; reading: notes.reading; width: body.width }
        }
        Flow {
            width: parent.width
            spacing: 8
            ActionButton {
                visible: notes.text.failed && !App.offline
                text: "Retry"
                onClicked: App.send("notes.retry", notes.patch.url)
            }
            TextLink { leftPadding: 0; text: "Open on the Lodestone ↗"; url: notes.patch.url }
        }
        Column {
            width: parent.width
            Repeater {
                model: notes.reading.open ? notes.text.sections.length : 0
                NoteSection {
                    width: body.width
                    section: notes.text.sections[index] ?? { title: "", group: "", blocks: [] }
                    reading: notes.reading
                    url: notes.patch.url
                }
            }
        }
    }
}
