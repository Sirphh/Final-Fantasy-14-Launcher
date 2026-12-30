import QtQuick
import QtQuick.Layouts

Card {
    id: panel
    default property alias items: stack.data
    property int inset: 18
    property alias spacing: stack.spacing

    Layout.fillWidth: true
    implicitHeight: stack.implicitHeight + 2 * inset

    ColumnLayout {
        id: stack
        x: panel.inset
        y: panel.inset
        width: Math.max(0, panel.width - 2 * panel.inset)
        spacing: 12
    }
}
