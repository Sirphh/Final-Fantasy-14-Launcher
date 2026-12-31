import QtQuick
import Aethergate.Native 1.0

// A character's face.
Rectangle {
    id: avatar
    property string source: ""
    property real size: 44
    property real density: App.zoom
    implicitWidth: size
    implicitHeight: size
    radius: 4
    color: App.theme.raised
    border.width: App.hair
    border.color: Qt.alpha(App.theme.muted, 0.32)
    border.pixelAligned: false
    Picture {
        anchors.fill: parent
        anchors.margins: App.hair
        source: avatar.source
        radius: 3
        density: avatar.density
    }
    LabelText { anchors.centerIn: parent; visible: !avatar.source; text: "—"; muted: true }
}
