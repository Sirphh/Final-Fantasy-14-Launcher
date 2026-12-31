import QtQuick
import QtQuick.Layouts

ContentPanel {
    title: "Square Enix Windows edition"
    about: App.linux ? "Use the same Wine prefix for installation and play."
        : "Use the official installer or select an existing boot executable."
    ColumnLayout {
        enabled: App.canEdit
        spacing: 12
        PathRow { visible: App.linux; field: "prefix"; title: "Wine prefix"; hint: "Wine default ($WINEPREFIX or ~/.wine)" }
        PathRow { field: "boot"; title: "Installed boot executable"; hint: "Detect in the standard install folder" }
        PathRow { field: "installer"; title: "Website installer"; hint: "Select your downloaded ffxivsetup.exe" }
    }
    RowLayout {
        spacing: 8
        ActionButton {
            objectName: "runInstaller"
            text: "Run installer"
            enabled: !App.blocked && !!App.cfg.installer
            onClicked: App.send("installer")
        }
        TextLink { text: "Official download  ↗"; url: "https://na.finalfantasyxiv.com/windows/download/" }
    }
}
