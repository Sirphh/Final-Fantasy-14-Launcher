pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts

ContentPanel {
    id: appearance
    title: "Appearance"
    OptionGrid {
        columns: 3
        Repeater {
            model: Object.keys(App.palettes.colors)
            Choice {
                required property string modelData
                objectName: "theme" + modelData
                text: App.palettes.colors[modelData].name
                swatch: App.palettes.colors[modelData].canvas
                selected: App.cfg.theme === modelData
                onClicked: App.send("theme", modelData)
            }
        }
    }
    Line { }
    ColumnLayout {
        spacing: 8
        RowLayout {
            spacing: 12
            ColumnLayout {
                spacing: 0
                LabelText { text: "Interface size" }
                SetupText { text: "Every page changes when you let go of the bar."; size: 12 }
            }
            LabelText { text: size_.size + "%"; size: 16; font.weight: App.strong }
            ActionButton {
                objectName: "resetSize"
                text: "Reset to default"
                enabled: App.canEdit && size_.size !== size_.standard
                onClicked: size_.choose(size_.standard)
            }
        }
        SizeBar { id: size_; objectName: "interfaceSize"; Layout.fillWidth: true }
    }
    Line { }
    Preference { key: "content.showOnHome"; label: "Show primary character on Home" }
    Line { visible: App.state.standard }
    SettingRow {
        visible: App.state.standard
        enabled: App.state.canSwitch && App.canEdit
        room: 300
        label: "Interface"
        about: App.state.canSwitch ? "Aethergate reopens with the same settings and login."
            : "Finish the active game, launcher or update before switching."
        Choice {
            objectName: "interfaceStandard"
            text: "Standard (GPUI)"
            selected: App.cfg.interface === "Standard"
            onClicked: App.send("interface", "Standard")
        }
        Choice {
            objectName: "interfaceQt"
            text: "Qt (experimental)"
            selected: App.cfg.interface === "Qt"
            onClicked: App.send("interface", "Qt")
        }
    }
}
