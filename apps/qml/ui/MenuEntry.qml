import QtQuick

// One of the choices in a menu.
Column {
    id: entry
    required property int index
    required property var modelData
    property bool chosen: false
    readonly property alias button: option
    property alias font: option.font
    signal picked()
    signal stepped(bool backwards)
    signal dismissed()
    spacing: 4
    Rectangle {
        visible: !!entry.modelData.line
        width: parent.width
        height: App.hair
        color: App.theme.rule
    }
    PressButton {
        id: option
        width: parent.width
        text: entry.modelData.label
        padding: 9
        fill: entry.chosen ? App.theme.selected : "transparent"
        hoverFill: App.theme.hover
        Accessible.role: Accessible.MenuItem
        contentItem: Item {
            implicitHeight: label.implicitHeight
            LabelText {
                id: label
                width: parent.width - 16
                text: option.text
                size: 13
                color: entry.modelData.link ? App.theme.link : App.theme.ink
                elide: Text.ElideRight
            }
            LabelText {
                visible: entry.chosen
                anchors.right: parent.right
                text: "✓"
                size: 13
                color: App.theme.link
            }
        }
        Keys.onUpPressed: entry.stepped(true)
        Keys.onDownPressed: entry.stepped(false)
        Keys.onTabPressed: entry.dismissed()
        Keys.onBacktabPressed: entry.dismissed()
        onClicked: entry.picked()
    }
}
