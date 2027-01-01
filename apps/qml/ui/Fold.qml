import QtQuick

// A row that opens what is under it.
PressButton {
    id: fold
    property bool open: false
    /// What the title belongs to.
    property string group: ""
    property int size: 14
    horizontalPadding: 10
    fill: open ? App.selected : "transparent"
    hoverFill: App.theme.hover
    Accessible.role: Accessible.Button
    Accessible.checkable: true
    Accessible.checked: open
    contentItem: Item {
        LabelText {
            id: title
            width: Math.min(implicitWidth, parent.width - 22)
            anchors.verticalCenter: parent.verticalCenter
            text: fold.text
            size: fold.size
            font.weight: App.strong
            elide: Text.ElideRight
        }
        LabelText {
            anchors.left: title.right
            anchors.leftMargin: 10
            anchors.right: sign.left
            anchors.rightMargin: 10
            anchors.verticalCenter: parent.verticalCenter
            text: fold.group
            size: 12
            muted: true
            elide: Text.ElideRight
        }
        Glyph {
            id: sign
            anchors.right: parent.right
            y: fold.whole((parent.height - height) / 2)
            size: 14
            color: App.accent
            path: fold.open ? "M5 9l7 7 7-7" : "M9 5l7 7-7 7"
        }
    }
}
