pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts

// The programs behind each launcher. Most players never need these.
ContentPanel {
    title: "Runtime"
    about: "Choose other programs only if the detected ones don’t work."
    ColumnLayout {
        enabled: App.canEdit
        spacing: 12
        Cap { visible: App.linux; text: "STEAM CLIENT" }
        RowLayout {
            visible: App.linux
            spacing: 4
            Repeater {
                model: [["Auto", "Automatic"], ["Native", "Native Steam"], ["Flatpak", "Flatpak Steam"]]
                Choice {
                    required property var modelData
                    text: modelData[1]
                    selected: App.cfg.steamClient === modelData[0]
                    onClicked: App.send("steamClient", modelData[0])
                }
            }
        }
        SetupText {
            visible: App.linux
            text: "Automatic uses a custom Steam executable if you choose one. Otherwise it prefers native Steam and then looks for Flatpak."
        }
        PathRow { field: "steamCommand"; title: "Steam executable" }
        PathRow { visible: App.linux; field: "wineCommand"; title: "Wine executable" }
        PathRow { visible: App.linux; field: "companionCommand"; title: "Sign-in companion" }
    }
    ActionButton {
        visible: App.linux && App.integrated && App.cfg.edition === "Windows"
        text: "Configure companion"
        enabled: !App.blocked
        onClicked: App.send("companion")
    }
}
