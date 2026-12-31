import QtQuick
import QtQuick.Layouts

// What the companion's installation will do, before it happens.
ColumnLayout {
    id: step
    required property var request
    spacing: 12
    LabelText { Layout.fillWidth: true; text: "Install companion components?"; size: 24; font.family: App.serif; wrapMode: Text.Wrap }
    SetupText {
        visible: !!step.request.source
        text: (step.request.destination || step.request.error ? "Publish folder · " : "Installed companion · ") + (step.request.source ?? "")
        muted: false
    }
    SetupText { visible: !!step.request.destination; text: "A private copy will be installed under " + step.request.destination + "." }
    SetupText { visible: !!text; text: step.request.error ?? ""; color: App.theme.alert }
    SetupText {
        visible: !!step.request.replaces
        text: step.request.steam ? "It replaces the companion in XLCore [XLM]. One that you installed by hand is kept beside it as xlcore-previous."
            : "It replaces the companion Aethergate uses now. One that you installed by hand stays on your disk."
    }
    SetupText {
        visible: !!step.request.steam
        text: "The Aethergate bridge and pre-launch hook will be placed under " + step.request.steam + ". Choose XLCore [XLM] for the entry in Steam."
    }
    SetupText { text: "Aethergate runs the selected companion to check compatibility before enabling it, so only install a build you trust. The install uses your Linux user folders and needs no administrator approval." }
}
