import QtQuick

// A small picture from the Lodestone.
Item {
    property string source: ""
    property real size: 23
    implicitWidth: size
    implicitHeight: size
    Image {
        anchors.fill: parent
        visible: !!parent.source
        source: parent.source
        fillMode: Image.PreserveAspectFit
        mipmap: true
    }
    LabelText { anchors.centerIn: parent; visible: !parent.source; text: "–"; size: 12; muted: true }
}
