pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts

ColumnLayout {
    id: picker
    property string prefix: ""
    property var selection: App.cfg
    Layout.fillWidth: true
    spacing: 7
    RowLayout {
        spacing: 5
        Repeater {
            model: ["Steam","Windows"]
            ActionButton {
                required property string modelData
                Layout.fillWidth: true
                Layout.preferredWidth: 1
                text: modelData
                selected: picker.selection.edition === modelData
                onClicked: App.send(picker.prefix + "edition", modelData)
            }
        }
    }
    RowLayout {
        spacing: 5
        visible: picker.selection.edition === "Steam" || picker.selection.engine === "Integrated"
        Repeater {
            model: ["Full game","Free trial"]
            ActionButton {
                required property int index
                required property string modelData
                Layout.fillWidth: true
                Layout.preferredWidth: 1
                text: modelData
                selected: picker.selection.trial === (index === 1)
                onClicked: App.send(picker.prefix + "trial", index === 1)
            }
        }
    }
}
