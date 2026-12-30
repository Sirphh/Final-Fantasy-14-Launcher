import QtQuick
import QtQuick.Layouts

PageScroll {
    id: page
    ColumnLayout {
        width: page.availableWidth
        ColumnLayout {
            Layout.fillWidth: true
            Layout.margins: 24
            spacing: 16
            LabelText { text: "Activity"; size: 28; font.weight: Font.DemiBold }
            SetupPanel {
                title: "Launch diagnostics"
                SetupText {
                    visible: !!App.message
                    text: App.message
                    color: App.error ? App.theme.alert : App.theme.ink
                }
                SetupText { text: "The report includes version, package, Steam client, edition and launch stage. Credentials and raw errors stay out of the report." }
                ActionButton { text: "Copy launch report"; onClicked: App.send("report") }
            }
            SetupPanel {
                title: "Session log"
                SetupText { text: "Time since launch · This history clears when Aethergate closes." }
                Repeater {
                    model: App.state.history
                    LabelText { required property string modelData; Layout.fillWidth: true; text: modelData; wrapMode: Text.Wrap }
                }
            }
        }
    }
}
