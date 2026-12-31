pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import Aethergate.Native 1.0

// A saved character: portrait, jobs, equipment and achievements.
Item {
    id: profile
    property var person: null
    property real stageHeight: 0
    readonly property var details: person?.details ?? ({})

    // The arrangement follows the room that is left beside the list.
    readonly property real inset: App.frame.whole(App.frame.clamp(width * 0.016, 12, 24))
    readonly property real room: Math.min(width, 1560) - 2 * inset
    readonly property real gap: App.frame.whole(App.frame.clamp(room * 0.012, 10, 18))
    readonly property bool stacked: room < 940
    readonly property bool compact: room < 660
    readonly property bool roomy: room >= 1120
    readonly property real photo: App.frame.whole(Math.max(118, room * 0.185))
    readonly property real shift: compact ? 0 : photo + gap
    readonly property real gear: App.frame.whole(stacked ? Math.min(room, 450) : room * 0.305)
    readonly property real jobs: room - shift - (stacked ? 0 : gear + gap)
    readonly property real summary: 94
    property bool expanded: false
    readonly property string chosen: person?.id ?? ""
    onChosenChanged: expanded = false
    implicitHeight: sheet.y + sheet.height + 20

    component Portrait: Rectangle {
        id: frame
        readonly property bool full: !!profile.person?.portrait
        radius: 8
        color: App.theme.raised
        Picture {
            x: App.hair
            y: App.hair
            width: parent.width - 2 * x
            // Only the face is known of some characters. It is too small to fill the frame.
            height: frame.full ? parent.height - 2 * y : Math.min(width, parent.height - 2 * y)
            source: profile.person?.portrait || profile.person?.image || ""
            keep: Qt.point(0.5, 0)
            // Beside the jobs it is tall, so show more of the upper body.
            reach: profile.compact || !frame.full ? 1 : 1.38
            radius: 7
            roundBottom: frame.full
            density: App.zoom
        }
        LabelText { anchors.centerIn: parent; visible: !frame.full && !profile.person?.image; text: "—"; size: 20; muted: true }
        Rectangle {
            anchors.fill: parent
            radius: 8
            color: "transparent"
            border.color: Qt.alpha(App.theme.muted, 0.38)
            border.width: App.hair
            border.pixelAligned: false
        }
    }
    component Attribute: RowLayout {
        id: attribute
        property string text: ""
        default property alias icon: place.data
        property bool pictured: place.children.length > 0
        visible: !!text
        width: profile.compact ? parent.width : profile.roomy ? 305 : 254
        height: Math.max(26, implicitHeight)
        spacing: 8
        Item {
            id: place
            visible: attribute.pictured
            implicitWidth: 28
            implicitHeight: 28
        }
        LabelText { Layout.fillWidth: true; text: attribute.text; size: profile.roomy ? 16 : 14; elide: Text.ElideRight }
    }
    // Moves below the other cards where the page is narrow.
    Equipment {
        id: equipment
        parent: profile.stacked ? below : beside
        width: parent.width
        height: parent.height
        pieces: profile.details.equipment ?? []
        average: profile.details.average ?? null
        portrait: profile.person?.portrait ?? ""
        roomy: profile.roomy
    }

    ColumnLayout {
        id: sheet
        x: App.frame.whole((profile.width - width) / 2)
        y: profile.roomy ? App.frame.clamp(profile.stageHeight - 866, 24, 84) : 20
        width: profile.room
        spacing: profile.gap

        Item {
            Layout.fillWidth: true
            implicitHeight: overview.implicitHeight
            ColumnLayout {
                id: overview
                width: parent.width
                height: parent.height
                spacing: profile.gap
                RowLayout {
                    spacing: profile.gap
                    Portrait { visible: profile.compact; Layout.preferredWidth: profile.photo; Layout.fillHeight: true }
                    ColumnLayout {
                        Layout.leftMargin: profile.compact ? 0 : profile.shift + 10
                        Layout.minimumHeight: profile.compact ? 0 : profile.roomy ? 174 : 136
                        spacing: 0
                        Item { Layout.fillHeight: true }
                        LabelText {
                            objectName: "characterName"
                            Layout.fillWidth: true
                            text: profile.person?.name ?? ""
                            size: profile.roomy ? 45 : profile.compact ? 28 : 36
                            line: size * 1.11
                            font.family: App.serif
                            wrapMode: Text.Wrap
                        }
                        LabelText {
                            visible: !!profile.person?.title
                            Layout.fillWidth: true
                            text: "‹ " + (profile.person?.title ?? "") + " ›"
                            size: profile.roomy ? 23 : 19
                            font.family: App.serif
                            color: App.theme.link
                            wrapMode: Text.Wrap
                        }
                        Flow {
                            Layout.fillWidth: true
                            Layout.topMargin: profile.roomy ? 11 : 6
                            spacing: 4
                            Attribute { text: profile.details.race ?? "" }
                            Attribute { text: profile.person?.world ?? "" }
                        }
                        Flow {
                            visible: !!profile.details.company || !!profile.details.guild
                            Layout.fillWidth: true
                            Layout.topMargin: profile.roomy ? 11 : 6
                            spacing: 4
                            Attribute {
                                text: profile.details.company ?? ""
                                Symbol { source: profile.details.insignia ?? ""; size: 28 }
                            }
                            Attribute {
                                text: profile.details.guild ?? ""
                                pictured: !!profile.details.crest?.length
                                Repeater {
                                    model: profile.details.crest ?? []
                                    Symbol { required property string modelData; source: modelData; size: 28 }
                                }
                            }
                        }
                        Item { Layout.fillHeight: true }
                    }
                }
                RowLayout {
                    spacing: profile.gap
                    ColumnLayout {
                        spacing: profile.gap
                        ActiveJob {
                            Layout.fillWidth: true
                            Layout.leftMargin: profile.shift
                            job: profile.details.active ?? ({})
                            icon: profile.person?.activeIcon ?? ""
                            average: profile.details.average ?? null
                            roomy: profile.roomy
                        }
                        JobLevels {
                            Layout.fillWidth: true
                            Layout.fillHeight: true
                            Layout.leftMargin: profile.shift
                            room: profile.jobs
                            roles: profile.details.roles ?? []
                            notice: profile.details.jobNotice ?? ""
                        }
                        AchievementSummary {
                            Layout.fillWidth: true
                            implicitHeight: profile.summary
                            history: profile.details.history ?? ({})
                            expanded: profile.expanded
                            onToggled: profile.expanded = !profile.expanded
                        }
                    }
                    Item {
                        id: beside
                        visible: !profile.stacked
                        implicitHeight: equipment.implicitHeight
                        Layout.preferredWidth: profile.gear
                        Layout.fillHeight: true
                    }
                }
            }
            Portrait { visible: !profile.compact; width: profile.photo; height: parent.height - profile.summary - profile.gap }
        }
        AchievementHistory {
            visible: profile.expanded && !history.notice
            Layout.fillWidth: true
            history: profile.details.history ?? ({})
        }
        Item {
            id: below
            visible: profile.stacked
            implicitHeight: equipment.implicitHeight
            Layout.alignment: Qt.AlignHCenter
            Layout.preferredWidth: profile.gear
        }
        ProfilePanel {
            Layout.fillWidth: true
            GridLayout {
                id: facts
                // As many next to each other as fit in the card without wrapping their text.
                readonly property real pair: fields.implicitWidth + status.implicitWidth + 2 * columnSpacing
                readonly property bool level: pair + actions.implicitWidth + 2 * columnSpacing <= parent.width
                columns: level ? 5 : pair <= parent.width ? 3 : 1
                columnSpacing: 12
                rowSpacing: 12
                ColumnLayout {
                    id: fields
                    Layout.fillWidth: facts.columns === 1
                    spacing: 4
                    LabelText { text: "Details"; size: 17; font.weight: Font.Medium }
                    Repeater {
                        model: profile.details.fields ?? []
                        RowLayout {
                            id: field
                            required property var modelData
                            spacing: 12
                            LabelText { Layout.preferredWidth: profile.roomy ? 136 : 84; text: field.modelData[0]; size: 13; muted: true; elide: Text.ElideRight }
                            LabelText { Layout.fillWidth: true; text: field.modelData[1]; wrapMode: Text.Wrap }
                        }
                    }
                }
                Item { visible: facts.columns > 1; Layout.fillWidth: true }
                ColumnLayout {
                    id: status
                    readonly property var directory: App.content.character
                    readonly property string problem: directory.notice || (profile.details.incomplete && !directory.loading ? "Some profile details are unavailable." : "")
                    Layout.fillWidth: facts.columns === 1
                    spacing: 4
                    LabelText { text: (App.offline ? "Cached · Offline" : parent.directory.cached ? "Cached" : "Lodestone") + "  ·  Last updated"; size: 13; muted: true }
                    LabelText { text: profile.details.updated ?? ""; visible: !!text }
                    SetupText { visible: !!text; text: parent.directory.loading ?? ""; color: App.theme.link }
                    SetupText { visible: !!text; text: parent.problem; color: App.theme.caution }
                }
                Item { visible: facts.level; Layout.fillWidth: true }
                ProfileActions { id: actions; Layout.fillWidth: false; Layout.columnSpan: facts.columns === 3 ? 3 : 1 }
            }
        }
    }
}
