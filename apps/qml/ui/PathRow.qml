import QtQuick
import QtQuick.Layouts

// A file or folder the player can choose.
RowLayout {
    id: row
    required property string field
    required property string title
    property string hint: ""
    readonly property string value: App.cfg[field]
    readonly property string action: field.endsWith("Command") ? field : "path." + field
    Layout.fillWidth: true
    Layout.topMargin: 8
    Layout.bottomMargin: 8
    spacing: 8
    ColumnLayout {
        spacing: 0
        LabelText { Layout.fillWidth: true; text: row.title; elide: Text.ElideRight }
        SetupText { text: row.value || row.hint; size: 12; wrapMode: Text.NoWrap; elide: Text.ElideRight }
    }
    TextLink {
        visible: !!row.value
        text: "Reset"
        size: 12
        Accessible.name: "Reset " + row.title
        onClicked: App.send(row.action)
    }
    ActionButton {
        text: "Browse…"
        Accessible.name: "Browse for " + row.title
        onClicked: App.pick(row.action, row.field === "prefix")
    }
}
