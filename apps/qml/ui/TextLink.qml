import QtQuick

// A text link, underlined under the pointer.
PressButton {
    id: link
    property string url: ""
    property int size: 13
    property color color: App.theme.link
    /// A smaller sign after the text.
    property string suffix: ""
    Accessible.role: Accessible.Link
    padding: 5
    opacity: enabled && down ? 0.8 : 1
    contentItem: Item {
        implicitWidth: label.implicitWidth + (link.suffix ? 4 + sign.implicitWidth : 0)
        implicitHeight: label.implicitHeight
        LabelText {
            id: label
            width: Math.min(implicitWidth, parent.width)
            anchors.verticalCenter: parent.verticalCenter
            text: link.text
            size: link.size
            color: link.color
            elide: Text.ElideRight
            Rectangle {
                visible: link.hovered
                width: parent.width
                height: 1 / link.density
                y: Math.round(parent.height - link.size * 0.2)
                color: link.color
            }
        }
        LabelText {
            id: sign
            visible: !!link.suffix
            anchors.left: label.right
            anchors.leftMargin: 4
            anchors.verticalCenter: parent.verticalCenter
            text: link.suffix
            size: Math.round(link.size * 0.77)
            color: link.color
        }
    }
    onClicked: if (url) App.open(url)
}
