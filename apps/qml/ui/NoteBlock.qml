pragma ComponentBehavior: Bound
import QtQuick

// A paragraph, title, link, table or picture of the patch notes.
Column {
    id: note
    required property int index
    required property var block
    /// What is open of the patch.
    required property var reading
    /// The section and the block that this is.
    property string path: ""
    readonly property string kind: block.kind ?? ""
    signal showAll()

    Repeater {
        model: ["heading", "subheading", "text"].includes(note.kind) ? 1 : 0
        NoteText { width: note.width; block: note.block }
    }
    Repeater {
        model: note.kind === "link" ? 1 : 0
        TextLink {
            leftPadding: 0
            width: Math.min(implicitWidth, note.width)
            text: note.block.text + " ↗"
            url: note.block.url ?? ""
        }
    }
    Repeater {
        model: note.kind === "picture" ? 1 : 0
        NotePicture {
            width: note.width
            missing: note.reading.missing.includes(note.block.url)
            art: note.reading.pictures[note.block.url] ?? null
        }
    }
    Repeater {
        model: note.kind === "table" ? 1 : 0
        NoteTable {
            width: note.width
            table: note.block
            whole: note.reading.tables.includes(note.path)
            onShowAll: note.showAll()
        }
    }
}
