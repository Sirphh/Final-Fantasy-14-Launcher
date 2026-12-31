import QtQuick
import QtQuick.Layouts

// A card with a column of settings or text.
Card {
    id: panel
    default property alias items: stack.data
    /// What stands across from the title.
    property alias actions: corner.data
    property string title: ""
    property string about: ""
    property int size: 22
    property real inset: 16
    property alias spacing: stack.spacing

    Layout.fillWidth: true
    implicitHeight: stack.implicitHeight + 2 * inset

    ColumnLayout {
        id: stack
        x: panel.inset
        y: panel.inset
        width: Math.max(0, panel.width - 2 * panel.inset)
        spacing: 12

        RowLayout {
            visible: !!panel.title
            spacing: 8
            ColumnLayout {
                spacing: 4
                LabelText {
                    Layout.fillWidth: true
                    text: panel.title
                    size: panel.size
                    font.family: App.serif
                    wrapMode: Text.Wrap
                }
                SetupText { visible: !!text; text: panel.about }
            }
            RowLayout { id: corner; visible: children.length > 0; spacing: 8 }
        }
    }
}
