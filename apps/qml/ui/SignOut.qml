import QtQuick
import QtQuick.Layouts

// The question before the companion forgets the account.
ColumnLayout {
    id: form
    readonly property bool working: App.state.play.signingOut
    /// Whether there is something to show, even while a parent is hidden.
    readonly property bool needed: working || App.askSignOut
    objectName: "signOutForm"
    visible: needed
    spacing: 8
    onVisibleChanged: if (visible && !working) cancel.forceActiveFocus()
    LabelText {
        text: form.working ? "Signing out…" : "Sign out?"
        size: 20
        font.family: App.serif
    }
    SetupText {
        text: form.working ? "Unlock your keyring if your desktop asks for it."
            : "XIVLauncher.Core forgets your saved account and password. Enter them again the next time you play, or use another account."
    }
    RowLayout {
        visible: !form.working
        spacing: 8
        ActionButton {
            objectName: "confirmSignOut"
            Layout.fillWidth: true
            Layout.preferredWidth: 1
            text: "Sign out"
            onClicked: {
                App.askSignOut = false
                App.send("signOut")
            }
        }
        ActionButton {
            id: cancel
            objectName: "cancelSignOut"
            Layout.fillWidth: true
            Layout.preferredWidth: 1
            text: "Cancel"
            onClicked: App.askSignOut = false
        }
    }
}
