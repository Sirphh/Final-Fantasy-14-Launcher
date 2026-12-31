import QtQuick

// What a headline is about, on the Lodestone's own colors.
Rectangle {
    property string category: ""
    implicitWidth: 88
    implicitHeight: 22
    radius: 4
    color: ({ Maintenance: "#6e3044", Update: "#305636", Event: "#553b70" })[category] ?? "#2a3c5a"
    LabelText {
        anchors.centerIn: parent
        text: parent.category
        size: 12
        line: 22
        color: "#f3f5fb"
    }
}
