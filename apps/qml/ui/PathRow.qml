import QtQuick
import QtQuick.Layouts

RowLayout {
    id: row
    required property string field
    required property string title
    property string hint: ""
    readonly property string action: field.endsWith("Command") ? field : "path." + field
    Layout.fillWidth: true
    ColumnLayout {
        Layout.fillWidth: true
        LabelText { text: row.title; font.weight: Font.Medium }
        SetupText { text: App.cfg[row.field] || row.hint; size: 13 }
    }
    ActionButton {
        text: "Browse…"
        Accessible.name: "Browse for " + row.title
        onClicked: App.pick(row.action, row.field === "prefix")
    }
    ActionButton {
        text: "Reset"
        enabled: !!App.cfg[row.field]
        Accessible.name: "Reset " + row.title
        onClicked: App.send(row.action)
    }
}
