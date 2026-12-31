import QtQuick
import QtQuick.Layouts
import Aethergate.Native 1.0

// Asks for the account, or for its one-time password. Main moves this one form
// between Home and the launch panel, so what the player typed stays.
ColumnLayout {
    id: form
    readonly property string prompt: App.state.play.prompt
    readonly property bool account: prompt === "account"
    visible: !!prompt
    spacing: 8

    component Toggle: Choice {
        property string label: ""
        text: label + (selected ? " ✓" : "")
        Accessible.role: Accessible.CheckBox
        Accessible.name: label
        onClicked: selected = !selected
    }
    /// Copied text often ends with a line break, and some apps group the digits of a code.
    function tidy(field, code) {
        const text = code ? field.text.replace(/\D/g, "").slice(0, 6) : field.text.replace(/[\r\n]+$/, "")
        if (field.text !== text) field.text = text
    }
    function clearFields() {
        username.text = ""
        secret.text = ""
    }
    function submit() {
        if (Backend.submit(username.text, secret.text, otp.selected, trial.selected, stay.selected))
            clearFields()
    }
    onPromptChanged: {
        clearFields()
        otp.selected = false
        trial.selected = App.cfg.trial
        stay.selected = false
        if (prompt) Qt.callLater(() => (account ? username : secret).forceActiveFocus())
    }

    LabelText {
        Layout.fillWidth: true
        text: form.account ? "Sign in to Square Enix" : "One-time password"
        size: 20
        font.family: App.serif
        wrapMode: Text.Wrap
    }
    SetupText { visible: !form.account; text: "Enter the six-digit code from your authenticator." }
    LabelText { visible: form.account; text: "Square Enix ID"; size: 12; muted: true; Layout.bottomMargin: -4 }
    Field {
        id: username
        objectName: "username"
        visible: form.account
        Layout.fillWidth: true
        Accessible.name: "Square Enix ID"
        inputMethodHints: Qt.ImhNoPredictiveText | Qt.ImhSensitiveData
        onTextEdited: form.tidy(username, false)
        onAccepted: secret.forceActiveFocus()
    }
    LabelText { text: form.account ? "Password" : "Authenticator code"; size: 12; muted: true; Layout.bottomMargin: -4 }
    Field {
        id: secret
        objectName: "secret"
        Layout.fillWidth: true
        Accessible.name: form.account ? "Password" : "Authenticator code"
        echoMode: TextInput.Password
        inputMethodHints: Qt.ImhHiddenText | Qt.ImhNoPredictiveText | Qt.ImhSensitiveData | (form.account ? 0 : Qt.ImhDigitsOnly)
        maximumLength: 1024
        onTextEdited: form.tidy(secret, !form.account)
        onAccepted: form.submit()
    }
    Toggle { id: otp; objectName: "otp"; visible: form.account; label: "One-time password" }
    Toggle { id: trial; visible: form.account && App.cfg.edition === "Windows"; label: "Windows Free Trial" }
    Toggle { id: stay; objectName: "stay"; visible: App.state.play.canSave; label: "Stay signed in" }
    ActionButton {
        objectName: "submit"
        Layout.fillWidth: true
        primary: true
        size: 17
        text: form.account ? "Sign in" : "Continue"
        onClicked: form.submit()
    }
}
