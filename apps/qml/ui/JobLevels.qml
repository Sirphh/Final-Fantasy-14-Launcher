pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts

ProfilePanel {
    id: levels
    property var roles: []
    property string notice: ""
    property real room: 600
    property string category: "Combat"
    readonly property bool narrow: room < 540
    readonly property bool tight: room < 600
    readonly property var shown: roles.filter(role => role.category === category)
    readonly property var jobs: shown.reduce((jobs, role) => jobs.concat(role.jobs), [])
    side: narrow ? 10 : 16
    inset: 8

    component Job: Explained {
        id: job
        required property var modelData
        property bool named: false
        Layout.fillWidth: true
        Layout.preferredHeight: 23
        radius: 3
        hoverFill: App.theme.hover
        title: modelData.name
        lines: (modelData.level ? "Level " + modelData.level : "Not learned or unavailable")
            + (modelData.experience ? "\nEXP  " + modelData.experience.join(" / ") : "")
        contentItem: RowLayout {
            spacing: 8
            Symbol { source: job.modelData.image }
            LabelText { visible: job.named; Layout.fillWidth: true; text: job.modelData.name; size: 13; elide: Text.ElideRight }
            LabelText { text: job.modelData.level ?? "—"; size: 15; muted: !job.modelData.level }
            Item { visible: !job.named; Layout.fillWidth: true }
        }
    }

    GridLayout {
        columns: levels.room < 380 ? 1 : 2
        LabelText { Layout.fillWidth: true; text: "Job Levels"; size: 17; font.weight: Font.Medium }
        RowLayout {
            spacing: 4
            Repeater {
                model: ["Combat", "Crafting", "Gathering"]
                PressButton {
                    id: tab
                    required property string modelData
                    readonly property bool chosen: levels.category === modelData
                    objectName: "jobs" + modelData
                    padding: 5
                    leftPadding: levels.narrow ? 10 : 16
                    rightPadding: leftPadding
                    radius: 5
                    text: modelData
                    fill: chosen ? App.theme.hover : "transparent"
                    hoverFill: App.theme.selected
                    edge: Qt.alpha(App.theme.accent, chosen ? 0.48 : 0)
                    Accessible.role: Accessible.PageTab
                    contentItem: LabelText { text: tab.text; size: 13; muted: !tab.chosen }
                    onClicked: levels.category = modelData
                }
            }
        }
    }
    Line { opacity: 0.5 }
    SetupText {
        visible: !!text
        Layout.topMargin: levels.notice ? 16 : 0
        Layout.bottomMargin: Layout.topMargin
        text: levels.notice || (levels.shown.length ? "" : "No job levels available in this category.")
        size: 14
    }
    GridLayout {
        visible: !levels.notice && levels.category === "Combat" && levels.shown.length > 0
        columns: levels.room < 455 ? 3 : 5
        columnSpacing: 0
        rowSpacing: 16
        Repeater {
            model: levels.category === "Combat" ? levels.shown : []
            Item {
                id: role
                required property var modelData
                required property int index
                readonly property bool first: index % (levels.room < 455 ? 3 : 5) === 0
                // The names of the ranged roles need more room.
                readonly property real share: modelData.name.includes("Ranged") ? 1.35 : 1
                Layout.fillWidth: true
                Layout.fillHeight: true
                Layout.preferredWidth: 100 * share
                implicitHeight: column.implicitHeight
                Rectangle { visible: !role.first; width: App.hair; height: parent.height; color: Qt.alpha(App.theme.muted, 0.14) }
                ColumnLayout {
                    id: column
                    x: role.first ? 0 : levels.room < 550 ? 7 : 13
                    width: parent.width - x
                    spacing: levels.tight ? 0 : 1
                    Explained {
                        Layout.fillWidth: true
                        Layout.preferredHeight: 20
                        Layout.bottomMargin: 4
                        title: role.modelData.name
                        contentItem: RowLayout {
                            spacing: 4
                            Symbol { source: role.modelData.image; size: 16 }
                            LabelText {
                                Layout.fillWidth: true
                                text: levels.tight ? role.modelData.name.replace("Physical", "Phys.").replace("Magical", "Mag.").replace(" DPS", "")
                                    : role.modelData.name.replace("Ranged DPS", "Ranged")
                                size: levels.tight ? 11 : 12
                                elide: Text.ElideRight
                            }
                        }
                    }
                    Repeater { model: role.modelData.jobs; Job { } }
                }
            }
        }
    }
    GridLayout {
        visible: !levels.notice && levels.category !== "Combat" && levels.jobs.length > 0
        columns: levels.room < 580 ? 2 : 3
        columnSpacing: 16
        rowSpacing: 12
        Repeater {
            model: levels.category === "Combat" ? [] : levels.jobs
            Job { named: true; Layout.preferredWidth: 1 }
        }
    }
    Item { Layout.fillHeight: true; Layout.topMargin: -levels.spacing; Layout.bottomMargin: 4 }
}
