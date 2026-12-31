pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts

// The launch controls beside every page but Home and Character.
PageScroll {
    id: rail
    readonly property alias slot: slot
    readonly property bool compact: App.frame.height < 620
    readonly property real factor: App.frame.clamp(width / 295, 1, 1.22)
    readonly property real large: compact ? 1.1 : App.frame.clamp(width / 218, 1.22, 1.6)
    readonly property bool signingIn: App.state.play.active
    readonly property bool busy: signingIn || out.needed
    readonly property string updates: App.integrated ? "Checks for updates on sign-in"
        : App.cfg.engine === "External" && App.linux ? "Updates via XIVLauncher.Core"
        : App.cfg.engine === "External" && App.cfg.edition === "Windows" ? "Updates via XIVLauncher"
        : "Updates via official launcher"
    contentHeight: panel.height + 2 * App.frame.gap

    function sized(size) {
        return Math.round(size * factor)
    }

    ContentPanel {
        id: panel
        y: App.frame.gap
        width: rail.availableWidth
        height: App.frame.whole(implicitHeight)
        inset: rail.compact ? 12 : App.frame.whole(16 * rail.factor)
        spacing: rail.compact ? 7 : 13 * rail.factor
        gradient: Gradient {
            GradientStop { position: 0; color: App.theme.raised }
            GradientStop { position: 0.6; color: App.theme.surface }
        }

        Item {
            id: slot
            Layout.fillWidth: true
            visible: !!App.state.play.prompt
            implicitHeight: children[0]?.implicitHeight ?? 0
        }
        LaunchStatus { visible: rail.signingIn && !slot.visible }
        CancelButton { }
        SignOut { id: out; Layout.fillWidth: true }

        ColumnLayout {
            visible: !rail.busy
            spacing: 4
            LabelText { text: "Game Version"; size: rail.sized(14); font.weight: Font.Medium; color: App.theme.link }
            Selector {
                objectName: "railVersion"
                Layout.fillWidth: true
                implicitHeight: 38 * rail.factor
                boxed: true
                size: rail.sized(15)
            }
        }
        PlayButton {
            objectName: "railPlay"
            visible: !rail.busy
            Layout.fillWidth: true
            Layout.topMargin: ready && !rail.compact ? 6 : 0
            implicitHeight: (ready || steam ? 44 : 47) * rail.large
            size: Math.round(18 * rail.large)
            quietSize: Math.round((steam ? 15 : 13) * rail.large)
        }
        LaunchStatus { visible: !rail.busy && !App.state.ready }
        ColumnLayout {
            visible: !rail.busy
            Layout.leftMargin: 4
            Layout.rightMargin: 4
            spacing: 3
            LabelText {
                visible: !!App.setup.version
                Layout.fillWidth: true
                text: "Build " + App.setup.version
                size: rail.sized(14)
                elide: Text.ElideRight
            }
            SteamHint { id: hint }
            SetupText { visible: !hint.needed; text: App.setup.state; size: rail.sized(13); muted: false }
            SetupText { visible: App.setup.inspected; text: rail.updates; size: rail.sized(12) }
            SetupText {
                visible: App.state.ready && !!App.message && !App.error && App.message !== "Settings saved."
                text: App.message
                size: 12
            }
        }
        LaunchError { }
        ColumnLayout {
            visible: !rail.busy
            spacing: 0
            Line { Layout.bottomMargin: 4 }
            LaunchLinks { id: places }
            Repeater {
                model: places.all
                PressButton {
                    id: row
                    required property var modelData
                    objectName: "rail" + modelData.label.replace(" ", "")
                    Layout.fillWidth: true
                    implicitHeight: whole(rail.compact ? 31 : 36 * rail.factor)
                    padding: 0
                    leftPadding: 9
                    rightPadding: 9
                    text: modelData.label
                    hoverFill: App.theme.hover
                    contentItem: Row {
                        spacing: 12
                        Glyph {
                            y: row.whole((parent.height - height) / 2)
                            path: row.modelData.icon
                            size: 18 * rail.factor
                            color: App.theme.muted
                        }
                        LabelText { anchors.verticalCenter: parent.verticalCenter; text: row.text; size: rail.sized(14) }
                    }
                    onClicked: places.open(modelData)
                }
            }
        }
    }
}
