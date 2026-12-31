import QtQuick
import QtQuick.Layouts

// A setting with its control across from it, or below it in a narrow card.
GridLayout {
    id: row
    default property alias control: place.data
    property string label: ""
    property string about: ""
    /// How wide the control is.
    property real room: 240
    Layout.fillWidth: true
    columns: width >= 168 + room ? 2 : 1
    columnSpacing: 8
    rowSpacing: 8
    ColumnLayout {
        spacing: 0
        LabelText { Layout.fillWidth: true; text: row.label; wrapMode: Text.Wrap }
        SetupText { visible: !!text; text: row.about; size: 12 }
    }
    RowLayout { id: place; Layout.fillWidth: row.columns === 1; Layout.preferredWidth: row.room; spacing: 4 }
}
