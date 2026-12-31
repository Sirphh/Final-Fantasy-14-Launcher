pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts

// How many Worlds are online at each data center of the region.
ContentPanel {
    id: summary
    property int columns: 1
    readonly property var feed: App.content
    title: "World status"
    size: 23
    spacing: 8
    actions: TextLink { objectName: "allWorlds"; text: "All worlds ›"; onClicked: App.go("Worlds") }
    SetupText { text: summary.feed.worldNotice; size: 11 }
    Cap { visible: !!text; text: summary.feed.region ?? ""; Layout.topMargin: 8 }
    GridLayout {
        Layout.fillWidth: true
        visible: summary.feed.centers.length > 0
        columns: summary.columns
        columnSpacing: 24
        rowSpacing: 8
        Repeater {
            model: summary.feed.centers
            RowLayout {
                id: center
                required property var modelData
                Layout.fillWidth: true
                Layout.preferredWidth: 1
                Layout.preferredHeight: implicitHeight + 8
                spacing: 8
                Dot { color: App.theme[center.modelData.color] }
                LabelText { Layout.fillWidth: true; text: center.modelData.name; elide: Text.ElideRight }
                LabelText { text: center.modelData.summary; size: 12; muted: true }
            }
        }
    }
}
