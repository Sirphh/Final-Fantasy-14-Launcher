pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts

// What a character wears, on both sides of the portrait.
ProfilePanel {
    id: gear
    property var pieces: []
    property var average: null
    property string portrait: ""
    property bool roomy: false
    readonly property real size: App.frame.whole(App.frame.clamp(width * 0.132, 38, 54))
    readonly property bool loading: !!App.content.character.loading
    inset: roomy ? 18 : 12
    spacing: 12

    component Slots: Column {
        id: side
        /// Left or right: the pieces take turns.
        property int start: 0
        spacing: 8
        Repeater {
            model: gear.pieces.filter((_, index) => index % 2 === side.start)
            PressButton {
                id: slot
                required property var modelData
                readonly property bool listed: !modelData.empty
                width: gear.size
                height: gear.size
                radius: 4
                padding: 1.5
                fill: App.theme.raised
                edge: ({ epic: "#b48ad7", rare: "#749cd5", uncommon: "#6ab398" })[modelData.rarity] ?? App.theme.rule
                hoverEdge: App.theme.focus
                focusPolicy: modelData.url ? Qt.StrongFocus : Qt.NoFocus
                cursor: modelData.url ? Qt.PointingHandCursor : Qt.ArrowCursor
                text: listed ? modelData.name : modelData.slot
                hint: text
                hintLine: !listed ? modelData.name : [modelData.category || modelData.slot,
                    modelData.level ? "Item Level " + modelData.level : ""].concat(modelData.attributes,
                    modelData.materia.length ? ["Materia"].concat(modelData.materia) : [],
                    modelData.url ? ["Open in the Eorzea Database ↗"] : []).filter(Boolean).join("\n")
                Accessible.name: modelData.slot + ", " + modelData.name
                contentItem: Symbol { source: slot.modelData.image; size: gear.size - 3 }
                onClicked: if (modelData.url) App.open(modelData.url)
            }
        }
    }
    RowLayout {
        spacing: 4
        LabelText { Layout.fillWidth: true; text: "Equipment"; size: 17; font.weight: Font.Medium }
        LabelText { text: "Avg. item level  " + (gear.average ?? "—"); size: 13; muted: true }
    }
    Item {
        Layout.fillWidth: true
        Layout.fillHeight: true
        implicitHeight: gear.size * 6 + 46
        Image {
            id: photo
            anchors.fill: parent
            source: gear.portrait
            fillMode: Image.PreserveAspectFit
            mipmap: true
        }
        // Blend the sides of the picture into the panel.
        Rectangle {
            anchors.fill: parent
            visible: !!gear.portrait
            gradient: Gradient {
                orientation: Gradient.Horizontal
                GradientStop { position: 0.02; color: App.theme.surface }
                GradientStop { position: 0.35; color: Qt.alpha(App.theme.surface, 0) }
                GradientStop { position: 0.65; color: Qt.alpha(App.theme.surface, 0) }
                GradientStop { position: 0.98; color: App.theme.surface }
            }
        }
        LabelText {
            anchors.centerIn: parent
            visible: !gear.portrait
            text: gear.loading ? "Loading…" : "Portrait unavailable"
            size: 13
            muted: true
        }
        Slots { anchors.verticalCenter: parent.verticalCenter }
        Slots { start: 1; anchors.verticalCenter: parent.verticalCenter; anchors.right: parent.right }
    }
}
