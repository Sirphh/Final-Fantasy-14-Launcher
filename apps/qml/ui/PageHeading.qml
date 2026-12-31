import QtQuick
import QtQuick.Layouts

// The title of a page, how current it is, and what can be done about that.
RowLayout {
    id: heading
    default property alias actions: corner.data
    property string title: ""
    property string notice: ""
    property int size: 30
    property bool plain: false
    /// Put the notice next to the title where both fit.
    property bool beside: false
    readonly property bool fits: beside && !!notice && name.implicitWidth + note.implicitWidth + corner.implicitWidth + 2 * spacing <= width
    Layout.fillWidth: true
    spacing: 12
    ColumnLayout {
        // The notice beside the title takes the rest of the line.
        Layout.fillWidth: !heading.fits
        spacing: 4
        LabelText {
            id: name
            Layout.fillWidth: true
            text: heading.title
            size: heading.size
            font.family: heading.plain ? App.sans : App.serif
            font.weight: heading.plain ? App.strong : Font.Normal
            elide: Text.ElideRight
        }
        SetupText { visible: !!text && !heading.fits; text: heading.notice }
    }
    LabelText {
        id: note
        visible: heading.fits
        Layout.fillWidth: true
        text: heading.notice
        size: 13
        muted: true
    }
    RowLayout { id: corner; visible: children.length > 0; spacing: 8 }
}
