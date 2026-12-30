import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import Aethergate.Native 1.0

Popup {
    id: dialog
    anchors.centerIn: Overlay.overlay
    parent: Overlay.overlay
    width: 414
    padding: 22
    modal: true
    focus: true
    closePolicy: Popup.NoAutoClose
    readonly property string prompt: App.state.play.prompt
    readonly property bool account: prompt === "account"
    visible: !!prompt
    background: Card { }
    function clearFields() {
        username.text = ""
        secret.text = ""
    }
    function submit() {
        if (Backend.submit(username.text, secret.text, useOtp.checked, trial.checked, stay.checked))
            clearFields()
    }
    function cancel() {
        clearFields()
        App.send("cancel")
    }
    onPromptChanged: {
        clearFields()
        useOtp.checked = false
        trial.checked = App.cfg.trial
        stay.checked = false
        if (visible) Qt.callLater(() => (account ? username : secret).forceActiveFocus())
    }
    onOpened: (account ? username : secret).forceActiveFocus()
    onClosed: clearFields()
    contentItem: ColumnLayout {
        spacing: 11
        Keys.onEscapePressed: dialog.cancel()
        LabelText {
            size: 22
            font.weight: Font.DemiBold
            text: dialog.account ? "Square Enix sign-in" : "One-time password"
        }
        Field {
            id: username
            objectName: "username"
            visible: dialog.account
            Layout.fillWidth: true
            placeholderText: "Square Enix ID"
            Accessible.name: placeholderText
            inputMethodHints: Qt.ImhNoPredictiveText | Qt.ImhSensitiveData
            onAccepted: secret.forceActiveFocus()
        }
        Field {
            id: secret
            objectName: "secret"
            Layout.fillWidth: true
            placeholderText: dialog.account ? "Password" : "Six-digit code"
            Accessible.name: placeholderText
            echoMode: TextInput.Password
            inputMethodHints: Qt.ImhHiddenText | Qt.ImhNoPredictiveText | Qt.ImhSensitiveData | (dialog.account ? 0 : Qt.ImhDigitsOnly)
            maximumLength: dialog.account ? 1024 : 6
            onAccepted: dialog.submit()
        }
        CheckBox { id: useOtp; visible: dialog.account; text: "Use a one-time password" }
        CheckBox { id: trial; visible: dialog.account && App.cfg.edition === "Windows"; text: "Free trial account" }
        CheckBox { id: stay; objectName: "stay"; visible: App.state.play.canSave; text: "Stay signed in" }
        SetupText {
            visible: App.error
            color: App.theme.alert
            text: App.message
        }
        RowLayout {
            ActionButton { text: "Cancel"; enabled: App.state.cancel; onClicked: dialog.cancel() }
            Item { Layout.fillWidth: true }
            ActionButton { primary: true; text: dialog.account ? "Sign in" : "Verify"; onClicked: dialog.submit() }
        }
    }
}
