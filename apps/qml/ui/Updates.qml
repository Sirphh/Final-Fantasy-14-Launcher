import QtQuick
import QtQuick.Layouts

SetupPanel {
    id: section
    readonly property var u: App.updates
    readonly property var release: u.release || ({})
    readonly property bool available: !!u.release && ["idle", "error"].includes(u.state)
    readonly property var action: u.action || ({})
    property bool expanded: false
    title: "Aethergate updates"
    RowLayout {
        SetupText { text: "Running version " + section.u.version }
        ActionButton {
            text: "Check for updates"
            enabled: section.u.canCheck
            onClicked: { section.expanded = false; App.send("update.check") }
        }
    }
    Preference { key: "automatic"; label: "Check on startup" }
    SetupText {
        visible: !!text
        text: section.u.message
        color: section.u.state === "error" ? App.theme.alert : App.theme.muted
    }
    Meter { reading: section.u.progress }
    ColumnLayout {
        visible: !!section.u.release
        spacing: 10
        LabelText {
            text: (section.u.state === "installed" ? "Installed " : "Available ") + (section.release.version || "")
                + (section.release.bytes ? "   ·   " + App.bytes(section.release.bytes) : "")
            font.weight: Font.DemiBold
        }
        SetupText {
            id: notes
            visible: !!text
            text: section.release.notes || ""
            maximumLineCount: section.expanded ? 2147483647 : 8
            elide: Text.ElideRight
        }
        ActionButton {
            visible: notes.truncated || section.expanded
            text: section.expanded ? "Show less" : "Read full release notes"
            onClicked: section.expanded = !section.expanded
        }
        SetupText { visible: section.available && !!text; text: section.action.info || "" }
        SetupText {
            visible: App.blocked && (section.u.state === "ready" || (section.available && !!section.action.download))
            text: "Finish the active launch or game session to continue."
        }
        Flow {
            Layout.fillWidth: true
            spacing: 8
            ActionButton {
                visible: section.available && !!section.action.download
                enabled: !App.blocked
                text: "Download AppImage"
                onClicked: App.send("update.download")
            }
            ActionButton {
                visible: section.available && !!section.action.url
                text: "Download Windows executable  ↗"
                onClicked: Qt.openUrlExternally(section.action.url)
            }
            ActionButton {
                visible: section.u.state === "ready"
                enabled: !App.blocked
                primary: true
                text: "Replace AppImage"
                onClicked: App.send("update.install")
            }
            ActionButton {
                visible: section.u.state === "ready"
                text: "Discard download"
                onClicked: App.send("update.discard")
            }
            ActionButton {
                text: "Release on GitHub  ↗"
                onClicked: Qt.openUrlExternally(section.release.page)
            }
        }
    }
}
