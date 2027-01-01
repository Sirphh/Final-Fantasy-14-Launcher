pragma ComponentBehavior: Bound
import QtQuick

// A section of the patch notes, whose text opens below its title.
Column {
    id: part
    required property int index
    required property var section
    required property var reading
    required property string url
    readonly property bool open: reading.sections.includes(index)
    topPadding: 6
    Fold {
        width: parent.width
        height: 36
        text: part.section.title
        group: part.section.group
        open: part.open
        fill: open ? App.selected : App.theme.raised
        onClicked: App.send("notes.section", part.url + " " + part.index)
    }
    Column {
        id: body
        x: 18
        width: part.width - 36
        visible: part.open
        topPadding: 4
        bottomPadding: 12
        spacing: 6
        Repeater {
            model: part.open ? part.section.blocks.length : 0
            NoteBlock {
                width: body.width
                block: part.section.blocks[index] ?? {}
                reading: part.reading
                path: part.index + " " + index
                onShowAll: App.send("notes.table", part.url + " " + path)
            }
        }
    }
}
