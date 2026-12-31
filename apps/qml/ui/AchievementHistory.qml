pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts

ProfilePanel {
    id: recent
    property var history: ({})
    property string category: ""
    readonly property var categories: history.categories ?? []
    readonly property var shown: (history.recent ?? []).filter(entry => !category || entry.category === category)
    onCategoriesChanged: if (!categories.some(entry => entry.name === category)) category = ""

    LabelText { text: "Recent achievements"; size: 17; font.weight: Font.Medium }
    Flow {
        Layout.fillWidth: true
        spacing: 8
        Repeater {
            model: [{ name: "", progress: null }].concat(recent.categories)
            ActionButton {
                required property var modelData
                readonly property bool chosen: recent.category === modelData.name
                horizontalPadding: 9
                text: (modelData.name || "All") + (modelData.progress ? "  " + modelData.progress.join("/") : "")
                fill: chosen ? App.theme.selected : App.theme.raised
                edge: chosen ? App.theme.accent : App.theme.rule
                onClicked: recent.category = modelData.name
            }
        }
    }
    Repeater {
        model: recent.shown
        ColumnLayout {
            id: entry
            required property var modelData
            spacing: 8
            Line { opacity: 0.35 }
            RowLayout {
                spacing: 8
                LabelText { Layout.preferredWidth: 110; text: entry.modelData.category; size: 13; color: App.theme.link; elide: Text.ElideRight }
                LabelText { Layout.fillWidth: true; text: entry.modelData.name; wrapMode: Text.Wrap }
                LabelText { visible: !!text; text: entry.modelData.date ?? ""; size: 13; muted: true }
            }
        }
    }
    SetupText { visible: !recent.shown.length; text: "No recent achievements listed for this category."; size: 14 }
}
