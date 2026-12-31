pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts

// Other arrangements of Home, to compare with --layout-drafts. The launch panel
// stands beside them. "Play First" and "Compact Console" put it on the left.
Sheet {
    id: page
    readonly property list<Component> parts: App.draft === 3 ? [status, headlines, feature] : [feature, headlines, status]
    Component {
        id: feature
        Promotions {
            implicitHeight: App.draft === 2 ? App.frame.clamp(App.frame.height * 0.31, 200, 300) : 182
        }
    }
    Component { id: headlines; NewsPanel { rows: 7; hair: App.hair } }
    Component {
        id: status
        GridLayout {
            columns: page.span >= 640 ? 2 : 1
            columnSpacing: 12
            rowSpacing: 12
            Installation { Layout.preferredWidth: 1; Layout.fillHeight: true }
            WorldSummary { Layout.preferredWidth: 1; Layout.fillHeight: true }
        }
    }
    Repeater {
        model: page.parts
        Loader {
            required property Component modelData
            Layout.fillWidth: true
            visible: modelData !== feature || App.content.features.length > 0
            sourceComponent: modelData
        }
    }
}
