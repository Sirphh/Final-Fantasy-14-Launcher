import QtQuick
import QtQuick.Layouts

RowLayout {
    readonly property bool loading: !!App.content.character.loading
    spacing: 12
    TextLink { text: "Lodestone ↗"; url: App.content.character.url ?? "" }
    ActionButton {
        objectName: "refreshProfile"
        enabled: !App.offline && !parent.loading
        text: parent.loading ? "Refreshing…" : "↻  Refresh"
        onClicked: App.send("content.refresh")
    }
}
