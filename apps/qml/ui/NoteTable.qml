pragma ComponentBehavior: Bound
import QtQuick

// A table of the patch notes. A long one shows its first rows and a button for the rest.
Column {
    id: grid
    required property var table
    required property bool whole
    readonly property var head: table.head ?? []
    readonly property var rows: table.rows ?? []
    readonly property var widths: table.widths ?? []
    readonly property bool cut: !whole && rows.length > table.preview
    signal showAll()

    component Cells: Item {
        id: row
        property var cells: []
        property bool head: false
        width: grid.width
        implicitHeight: 10 + contents.childrenRect.height
        Item {
            id: contents
            y: 5
            width: parent.width
            Repeater {
                model: row.cells
                LabelText {
                    required property int index
                    required property string modelData
                    x: contents.width * grid.widths.slice(0, index).reduce((sum, width) => sum + width, 0)
                    width: Math.max(0, contents.width * (grid.widths[index] ?? 0) - 12)
                    text: modelData
                    size: row.head ? 12 : 13
                    line: 19
                    muted: row.head
                    font.weight: row.head ? App.strong : Font.Normal
                    wrapMode: Text.Wrap
                }
            }
        }
        Rectangle { y: parent.height - App.hair; width: parent.width; height: App.hair; color: App.theme.rule }
    }

    Cells { visible: cells.length > 0; cells: grid.head; head: true }
    Repeater {
        model: grid.cut ? grid.table.preview : grid.rows.length
        Cells { required property int index; cells: grid.rows[index] ?? [] }
    }
    Item { visible: grid.cut; width: 1; height: 8 }
    ActionButton {
        visible: grid.cut
        text: "Show all " + grid.rows.length + " rows"
        onClicked: grid.showAll()
    }
}
