import QtQuick

ContentPanel {
    title: "General"
    actions: [
        ActionButton { objectName: "activity"; text: "Activity"; onClicked: App.go("Activity") },
        ReportButton { }
    ]
    Preference { key: "close"; label: "Close launcher when game starts" }
    Line { visible: !App.cfg.close }
    SettingRow {
        visible: !App.cfg.close
        enabled: App.canEdit
        label: "When the game starts"
        Choice { text: "Stay open"; selected: !App.cfg.minimize; onClicked: App.send("minimize", false) }
        Choice { text: "Minimize"; selected: App.cfg.minimize; onClicked: App.send("minimize", true) }
    }
    Line { visible: !App.cfg.close && App.cfg.minimize }
    Preference { visible: !App.cfg.close && App.cfg.minimize; key: "restore"; label: "Restore on game exit" }
}
