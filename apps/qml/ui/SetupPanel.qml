import QtQuick
import QtQuick.Layouts

Card {
    id: panel
    default property alias items: body.data
    property string title: ""

    Layout.fillWidth: true
    implicitHeight: body.implicitHeight + 36

    ColumnLayout {
        id: body
        x: 18
        y: 18
        width: Math.max(0, panel.width - 36)
        spacing: 12

        LabelText {
            Layout.fillWidth: true
            visible: panel.title.length > 0
            text: panel.title
            size: 20
            font.weight: Font.DemiBold
            wrapMode: Text.Wrap
        }
    }
}
