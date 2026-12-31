import QtQuick
import QtQuick.Layouts

// How far a launch has come.
ColumnLayout {
    Layout.fillWidth: true
    spacing: 2
    LabelText { objectName: "stage"; Layout.fillWidth: true; text: App.state.stage; wrapMode: Text.Wrap }
    SetupText { size: 12; text: App.state.route }
    ReportButton { visible: App.state.retry && !App.error; Layout.topMargin: 2 }
    Meter { reading: App.state.play.patch; Layout.topMargin: 2 }
    SetupText { visible: !!text && !App.error; size: 12; text: App.message; maximumLineCount: 2; elide: Text.ElideRight }
}
