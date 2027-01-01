import QtQuick

// Pins a World to Home, or takes it off again.
PressButton {
    id: pin
    property string world: ""
    readonly property bool pinned: App.cfg.pinnedWorld === world
    visible: !App.state.play.active
    enabled: App.canEdit
    padding: 5
    leftPadding: 9
    rightPadding: 9
    text: pinned ? "Unpin" : "Pin"
    Accessible.name: text + " " + world
    hoverFill: App.theme.hover
    edge: pinned ? App.accent : App.theme.rule
    contentItem: LabelText { text: pin.text; size: 12; color: pin.pinned ? App.theme.ink : App.accent }
    onClicked: App.send("content.pin", pinned ? "" : world)
}
