import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

Popup {
    id: dialog
    anchors.centerIn: Overlay.overlay
    parent: Overlay.overlay
    width: 414
    padding: 22
    modal: true
    focus: true
    background: Card { }
    onOpened: cancel.forceActiveFocus()
    contentItem: ColumnLayout {
        spacing: 11
        LabelText { size: 22; font.weight: Font.DemiBold; text: "Sign out?" }
        SetupText {
            text: "XIVLauncher.Core forgets your saved account and password. Enter them again the next time you play, or use another account."
        }
        RowLayout {
            ActionButton { id: cancel; text: "Cancel"; onClicked: dialog.close() }
            Item { Layout.fillWidth: true }
            ActionButton {
                objectName: "confirmSignOut"
                primary: true
                text: "Sign out"
                onClicked: {
                    dialog.close()
                    App.send("signOut")
                }
            }
        }
    }
}
