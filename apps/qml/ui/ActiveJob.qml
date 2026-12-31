import QtQuick
import QtQuick.Layouts

// The job a character was last seen with.
ProfilePanel {
    id: active
    property var job: ({})
    property string icon: ""
    property var average: null
    property bool roomy: false
    inset: roomy ? 18 : 12
    RowLayout {
        spacing: 16
        Rectangle {
            implicitWidth: symbol.size + 2
            implicitHeight: implicitWidth
            radius: 4
            color: App.theme.raised
            border.color: App.theme.rule
            border.width: App.hair
            border.pixelAligned: false
            Symbol { id: symbol; anchors.centerIn: parent; source: active.icon; size: active.roomy ? 62 : 49 }
        }
        ColumnLayout {
            spacing: 4
            LabelText {
                Layout.fillWidth: true
                text: active.job.name ?? "Job unavailable"
                size: active.roomy ? 24 : 21
                font.family: App.serif
                elide: Text.ElideRight
            }
            RowLayout {
                spacing: 8
                LabelText { visible: !!active.job.level; text: "Lv. " + active.job.level; size: 16; color: App.theme.link }
                Item { Layout.fillWidth: true }
                LabelText { visible: !!active.average; text: "Item Level  " + active.average; size: 15; color: App.theme.link }
            }
            Progress {
                counts: active.job.experience ?? null
                Explained { anchors.fill: parent; title: "EXP  " + (active.job.experience ?? []).join(" / ") }
            }
        }
    }
}
