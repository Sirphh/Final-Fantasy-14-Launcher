import QtQuick

ActionButton {
    id: button
    text: App.reported && App.reporter === button ? "Launch report copied" : "Copy launch report"
    onClicked: {
        App.reporter = button
        App.send("report")
    }
}
