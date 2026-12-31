import QtQuick
import QtQuick.Layouts

// Points and progress. A press lists the recent achievements.
ProfilePanel {
    id: summary
    property var history: ({})
    property bool expanded: false
    readonly property var progress: history.progress ?? null
    signal toggled
    function count(number) {
        return Number(number).toLocaleString(Qt.locale("en_US"), "f", 0)
    }
    inset: 12
    side: 16

    LabelText { visible: !!summary.history.notice; text: "Achievements"; size: 17; font.weight: Font.Medium }
    SetupText { visible: !!text; text: summary.history.notice ?? ""; size: 14 }
    PressButton {
        id: toggle
        objectName: "achievements"
        visible: !summary.history.notice
        Layout.fillWidth: true
        Layout.fillHeight: true
        text: "Achievements"
        hoverFill: App.theme.hover
        Accessible.name: "Recent achievements"
        Accessible.checkable: true
        Accessible.checked: summary.expanded
        contentItem: RowLayout {
            spacing: 16
            ColumnLayout {
                spacing: 4
                LabelText { text: toggle.text; size: 17; font.weight: Font.Medium }
                RowLayout {
                    spacing: 16
                    LabelText {
                        visible: summary.history.points !== undefined && summary.history.points !== null
                        text: summary.count(summary.history.points ?? 0) + " pts"
                        size: 21
                        color: App.theme.link
                    }
                    ColumnLayout {
                        spacing: 4
                        LabelText {
                            Layout.fillWidth: true
                            horizontalAlignment: Text.AlignRight
                            readonly property var reached: summary.progress ?? [0, 1]
                            text: summary.progress ? summary.count(reached[0]) + " / " + summary.count(reached[1])
                                    + "  (" + (reached[0] * 100 / reached[1]).toFixed(1) + "%)"
                                : summary.history.completed ? summary.count(summary.history.completed) + " completed" : ""
                            size: summary.progress ? 13 : 14
                            muted: !summary.progress
                            elide: Text.ElideRight
                        }
                        Progress { counts: summary.progress }
                    }
                }
            }
            LabelText { text: summary.expanded ? "⌄" : "›"; size: 24; color: App.theme.link }
        }
        onClicked: summary.toggled()
    }
}
