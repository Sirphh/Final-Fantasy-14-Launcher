import QtQuick
import QtQuick.Controls

Label {
    property int size: 14
    property bool muted: false
    textFormat: Text.PlainText
    font.pixelSize: size
    color: muted ? App.theme.muted : App.theme.ink
}
