import QtQuick
import QtQuick.Layouts

Rectangle {
    implicitHeight: body.implicitHeight + 20
    color: App.theme.raised
    ColumnLayout {
        id: body
        anchors.centerIn: parent
        width: parent.width - 28
        RowLayout {
            ActionButton { text: App.cfg.edition; onClicked: App.go("GameSettings") }
            ColumnLayout {
                Layout.fillWidth: true
                LabelText { text: App.state.stage; font.weight: Font.DemiBold }
                LabelText { text: App.state.route; muted: true; size: 12 }
            }
            ActionButton {
                visible: App.state.cancel || App.state.fallback
                text: App.state.cancel ? "Cancel" : "Open external"
                onClicked: App.send(App.state.cancel ? "cancel" : "fallback")
            }
            PlayButton { Layout.maximumWidth: 164; implicitHeight: 42; font.pixelSize: 17 }
        }
        Meter { reading: App.state.play.patch }
    }
}
