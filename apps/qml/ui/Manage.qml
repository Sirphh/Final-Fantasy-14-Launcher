pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts

Sheet {
    id: page
    readonly property var check: App.setup.check
    readonly property bool steam: App.cfg.edition === "Steam"
    limit: 760
    PageHeading {
        title: "Manage Game"
        size: 26
        ActionButton { text: "Setup wizard"; enabled: App.setup.canOpen; onClicked: App.send("setup.open") }
        ActionButton { visible: page.steam; text: "Open Steam Library"; onClicked: App.send("steam") }
        TextLink { visible: !page.steam; text: "Official download ↗"; url: "https://na.finalfantasyxiv.com/windows/download/" }
    }
    Installation { }
    ContentPanel {
        title: "Integrity Check"
        SetupText { text: "Checks the executable and base archive headers plus the build marker. This read-only check cannot verify every file or repair the game." }
        LabelText { visible: !!page.check.checking; text: "Checking local files…"; color: App.theme.link }
        SetupText { visible: !!text; text: page.check.error ?? ""; size: 14; color: App.theme.caution }
        SetupText { visible: !!text; text: page.check.root ?? ""; color: App.theme.link; wrapMode: Text.WrapAnywhere }
        Repeater {
            model: page.check.files ?? []
            RowLayout {
                id: file
                required property var modelData
                spacing: 4
                SetupText { text: file.modelData[0]; muted: false }
                LabelText {
                    text: file.modelData[1] ? "Detected" : "Missing, unreadable or invalid"
                    size: 13
                    color: file.modelData[1] ? App.theme.online : App.theme.caution
                }
            }
        }
        Flow {
            Layout.fillWidth: true
            visible: !page.check.checking
            spacing: 8
            ActionButton { objectName: "checkFiles"; text: "Check selected game"; onClicked: App.send("setup.check") }
            ActionButton { text: "Choose folder…"; onClicked: App.pick("setup.folder." + App.setup.revision, true) }
        }
    }
}
