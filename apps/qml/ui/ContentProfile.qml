pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts

ColumnLayout {
    id: profile
    readonly property var directory: App.content.character
    readonly property var person: directory.profile || ({})
    readonly property var details: person.details || ({})
    readonly property var history: details.history || ({})
    property string section: "Overview"
    property string category: "Combat"
    property int selectedSlot: -1
    readonly property var item: details.equipment?.[selectedSlot]
    spacing: 14
    function pair(p) {
        return p ? Number(p[0]).toLocaleString(Qt.locale(), "f", 0) + " / " + Number(p[1]).toLocaleString(Qt.locale(), "f", 0) : ""
    }

    ContentPanel {
        RowLayout {
            spacing: 15
            Image {
                source: profile.person.image || ""
                visible: !!source.toString()
                asynchronous: true
                Layout.preferredWidth: 70
                Layout.preferredHeight: 70
            }
            ColumnLayout {
                SetupText { text: profile.person.title || ""; visible: !!text }
                SetupText { text: profile.person.name || ""; muted: false; size: 23; font.weight: Font.DemiBold }
                SetupText { text: profile.person.world || "" }
                RowLayout {
                    Image {
                        source: profile.person.activeIcon || ""
                        visible: !!source.toString()
                        Layout.preferredWidth: 25; Layout.preferredHeight: 25
                    }
                    SetupText { text: (profile.person.job || "") + (profile.details.average ? "   ·   iLvl " + profile.details.average : ""); color: App.theme.accent }
                }
                SetupText { visible: !!profile.details.experience; text: "EXP  " + profile.pair(profile.details.experience) }
            }
        }
        RowLayout {
            visible: profile.directory.discovering
            ActionButton {
                text: "Save character"
                primary: true
                enabled: App.canEdit && !App.offline && !profile.directory.loading
                onClicked: App.send("content.save", profile.person.id)
            }
            ActionButton { text: "Lodestone  ↗"; onClicked: Qt.openUrlExternally(profile.person.url) }
        }
        SetupText {
            visible: !!profile.details.updated
            text: (profile.directory.cached ? "Saved snapshot  ·  " : "Updated  ·  ") + (profile.details.updated || "")
                + (profile.details.incomplete ? "  ·  Some details are unavailable" : "")
        }
    }
    Flow {
        Layout.fillWidth: true
        spacing: 5
        visible: !!profile.person.details
        Repeater {
            model: ["Overview","Equipment","Jobs","Achievements"]
            ActionButton {
                required property string modelData
                text: modelData
                selected: profile.section === text
                onClicked: profile.section = text
            }
        }
    }
    ContentPanel {
        visible: profile.section === "Overview"
        Image {
            visible: !!source.toString()
            Layout.fillWidth: true
            Layout.preferredHeight: Math.min(520,profile.width)
            source: profile.person.portrait || ""
            fillMode: Image.PreserveAspectFit
            asynchronous: true
        }
        SetupText { text: profile.details.race || ""; visible: !!text; muted: false }
        RowLayout {
            visible: !!profile.details.company
            Image { Layout.preferredWidth: 28; Layout.preferredHeight: 28; visible: !!source.toString(); source: profile.details.insignia || "" }
            SetupText { text: profile.details.company || "" }
        }
        RowLayout {
            visible: !!profile.details.guild
            Item {
                Layout.preferredWidth: 40
                Layout.preferredHeight: 40
                visible: !!profile.details.crest?.length
                Repeater {
                    model: profile.details.crest || []
                    Image { required property string modelData; anchors.fill: parent; source: modelData }
                }
            }
            SetupText { text: profile.details.guild || "" }
        }
        Repeater {
            model: profile.details.fields || []
            RowLayout {
                id: fieldRow
                required property var modelData
                SetupText { text: fieldRow.modelData[0] }
                SetupText { text: fieldRow.modelData[1]; muted: false }
            }
        }
    }
    ColumnLayout {
        visible: profile.section === "Equipment"
        GridLayout {
            columns: profile.width > 545 ? 2 : 1
            Layout.fillWidth: true
            columnSpacing: 8; rowSpacing: 8
            Repeater {
                model: profile.details.equipment || []
                ActionButton {
                    id: gear
                    required property var modelData
                    required property int index
                    Layout.fillWidth: true
                    Layout.preferredWidth: 1
                    Layout.fillHeight: true
                    selected: profile.selectedSlot === index
                    enabled: !modelData.empty
                    text: modelData.slot + " · " + modelData.name
                    onClicked: profile.selectedSlot = selected ? -1 : index
                    contentItem: RowLayout {
                        Image {
                            visible: !!source.toString()
                            source: gear.modelData.image
                            Layout.preferredWidth: 36; Layout.preferredHeight: 36
                        }
                        ColumnLayout {
                            SetupText { size: 12; text: gear.modelData.slot + (gear.modelData.level ? " · iLvl " + gear.modelData.level : "") }
                            SetupText { text: gear.modelData.name; muted: false }
                        }
                    }
                }
            }
        }
        ContentPanel {
            visible: !!profile.item
            SetupText { text: profile.item?.name || ""; size: 17; muted: false }
            SetupText { text: [profile.item?.rarity, profile.item?.category].filter(Boolean).join(" · ") }
            SetupText { text: (profile.item?.attributes || []).join("\n"); visible: !!text }
            SetupText { text: (profile.item?.materia || []).join("\n"); visible: !!text; color: App.theme.online }
            ActionButton { visible: !!profile.item?.url; text: "Item database  ↗"; onClicked: Qt.openUrlExternally(profile.item.url) }
        }
    }
    ContentPanel {
        visible: profile.section === "Jobs"
        SetupText { visible: !!text; text: profile.details.jobNotice || "" }
        RowLayout {
            visible: !profile.details.jobNotice
            Repeater {
                model: ["Combat", "Crafting", "Gathering"]
                ActionButton {
                    required property string modelData
                    selected: profile.category === modelData
                    text: modelData
                    onClicked: profile.category = text
                }
            }
        }
        Repeater {
            model: profile.details.roles || []
            ColumnLayout {
                id: role
                required property var modelData
                visible: modelData.category === profile.category
                SetupText { text: role.modelData.name; color: App.theme.accent; size: 16; font.weight: Font.DemiBold }
                Repeater {
                    model: role.modelData.jobs
                    RowLayout {
                        id: job
                        required property var modelData
                        Image { source: job.modelData.image; Layout.preferredWidth: 30; Layout.preferredHeight: 30 }
                        SetupText { text: job.modelData.name; muted: false }
                        LabelText { text: profile.pair(job.modelData.experience); muted: true; size: 12 }
                        LabelText { text: "Lv. " + (job.modelData.level || "–") }
                    }
                }
            }
        }
    }
    ContentPanel {
        visible: profile.section === "Achievements"
        SetupText {
            text: profile.history.notice || (profile.pair(profile.history.progress) || String(profile.history.completed ?? "–"))
                + " completed   ·   " + (profile.history.points ?? "–") + " points"
            color: App.theme.link
        }
        Repeater {
            model: profile.history.categories || []
            RowLayout {
                id: categoryRow
                required property var modelData
                SetupText { text: categoryRow.modelData.name; muted: false }
                LabelText { text: profile.pair(categoryRow.modelData.progress); muted: true }
            }
        }
        SetupText { visible: !!profile.history.recent?.length; text: "Recent achievements"; size: 17; color: App.theme.accent }
        Repeater {
            model: profile.history.recent || []
            ColumnLayout {
                id: achievement
                required property var modelData
                SetupText { text: achievement.modelData.name; muted: false }
                SetupText { text: [achievement.modelData.category,achievement.modelData.date].filter(Boolean).join("  ·  "); size: 12 }
            }
        }
    }
}
