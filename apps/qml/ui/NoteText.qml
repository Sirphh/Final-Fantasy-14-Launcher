import QtQuick

// A paragraph or title of the patch notes.
Item {
    id: paragraph
    required property var block
    readonly property bool heading: block.kind === "heading"
    readonly property bool title: block.kind !== "text"
    readonly property bool bullet: block.bullet ?? false
    readonly property real inset: 18 * (block.level ?? 0)
    implicitHeight: says.y + says.height + (needs.visible ? needs.height : 0)
    LabelText { visible: paragraph.bullet; x: paragraph.inset; text: "•"; size: 13; line: 20; muted: true }
    LabelText {
        id: says
        x: paragraph.inset + (paragraph.bullet ? 18 : 0)
        y: paragraph.heading ? 12 : paragraph.title ? 4 : 0
        width: parent.width - x
        text: paragraph.block.text ?? ""
        size: paragraph.heading ? 15 : muted ? 12 : 13
        line: paragraph.heading ? 22 : 20
        muted: paragraph.block.aside ?? false
        font.weight: paragraph.title ? App.strong : Font.Normal
        wrapMode: Text.Wrap
    }
    LabelText {
        id: needs
        visible: !!paragraph.block.needs
        y: says.y + says.height
        text: "Requires " + paragraph.block.needs
        size: 11
        muted: true
    }
}
