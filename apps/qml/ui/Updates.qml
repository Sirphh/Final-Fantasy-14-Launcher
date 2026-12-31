import QtQuick
import QtQuick.Layouts

// Updates of Aethergate itself.
ContentPanel {
    id: section
    readonly property var u: App.updates
    readonly property var release: u.release ?? ({})
    readonly property var action: u.action ?? ({})
    readonly property bool available: !!u.release && ["idle", "error"].includes(u.state)
    readonly property bool held: App.blocked && (u.state === "ready" || (available && !!action.download))
    property bool expanded: false
    title: "Aethergate updates"
    actions: ActionButton {
        objectName: "checkUpdates"
        text: "Check for Updates"
        enabled: section.u.canCheck
        onClicked: {
            section.expanded = false
            App.send("update.check")
        }
    }
    LabelText { text: "Running version " + section.u.version }
    Preference { key: "automatic"; label: "Check on startup" }
    SetupText {
        visible: !!text
        text: section.u.message
        color: section.u.state === "error" ? App.theme.alert
            : ["current", "ready", "installed"].includes(section.u.state) ? App.theme.online : App.theme.muted
    }
    ColumnLayout {
        visible: !!section.u.release
        spacing: 8
        Line { }
        LabelText {
            Layout.fillWidth: true
            text: (section.u.state === "installed" ? "Installed version " : "Available version ") + (section.release.version ?? "")
                + (section.release.bytes ? " · " + App.bytes(section.release.bytes) : "")
            size: 15
            wrapMode: Text.Wrap
        }
        Cap { visible: notes.visible; text: "RELEASE NOTES" }
        SetupText {
            id: notes
            visible: !!text
            text: (section.release.notes ?? "").trim()
            muted: false
            maximumLineCount: section.expanded ? 2147483647 : 8
            elide: Text.ElideRight
        }
        ActionButton {
            visible: notes.visible && (notes.truncated || section.expanded)
            text: section.expanded ? "Show fewer notes" : "Show full release notes"
            onClicked: section.expanded = !section.expanded
        }
        Meter { reading: section.u.progress ?? null }
        SetupText { visible: section.available && !!text; text: section.action.info ?? "" }
        SetupText { visible: section.held; text: "Finish the active game or launcher session before continuing." }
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
                visible: section.u.state === "ready"
                enabled: !App.blocked
                text: "Replace AppImage"
                onClicked: App.send("update.install")
            }
            ActionButton { visible: section.u.state === "ready"; text: "Discard download"; onClicked: App.send("update.discard") }
            TextLink { visible: section.available && !!section.action.url; text: "Download Windows .exe ↗"; url: section.action.url ?? "" }
        }
        TextLink { text: "View release on GitHub ↗"; url: section.release.page ?? "" }
    }
}
