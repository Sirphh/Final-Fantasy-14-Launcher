import QtQuick
import QtQuick.Layouts

// Other arrangements of Home, to compare with --layout-drafts. The launch panel
// stands beside them. "Play First" and "Compact Console" put it on the left.
Sheet {
    id: page
    /// "Compact Console" starts with the installation and ends with the feature.
    readonly property bool turned: App.draft === 3
    readonly property bool featured: App.content.features.length > 0

    component Feature: Promotions {
        Layout.fillWidth: true
        implicitHeight: App.draft === 2 ? App.frame.clamp(App.frame.height * 0.31, 200, 300) : 182
    }
    component Status: GridLayout {
        columns: width >= 640 ? 2 : 1
        columnSpacing: 12
        rowSpacing: 12
        Installation { Layout.preferredWidth: 1; Layout.fillHeight: true }
        WorldSummary { Layout.preferredWidth: 1; Layout.fillHeight: true }
    }

    Status { visible: page.turned }
    Feature { visible: page.featured && !page.turned }
    NewsPanel { Layout.fillWidth: true; rows: 7; density: App.zoom }
    Feature { visible: page.featured && page.turned }
    Status { visible: !page.turned }
}
