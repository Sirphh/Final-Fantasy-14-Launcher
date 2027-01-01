import QtQuick

// Play, or what keeps it from starting the game. While Steam prepares the game
// it opens Steam instead.
PressButton {
    id: play
    property int weight: App.strong
    property int size: 27
    property int quietSize: 18
    readonly property bool steam: App.state.waiting
    readonly property bool ready: !App.blocked && !App.wizard && !steam
    objectName: "play"
    text: steam ? "Open Steam" : App.state.retry && ready ? "Retry" : ready ? "Play"
        : App.state.updating ? "Updating Aethergate" : App.state.running ? "Game running"
        : App.state.handedOff ? "Play requested" : App.state.play.active ? "Play in progress"
        : App.state.play.signingOut ? "Signing out…" : App.state.saving ? "Saving…"
        : App.state.opening ? "Opening setup…" : "Launcher active"
    enabled: ready || steam
    opacity: down ? 0.8 : 1
    radius: 8
    fill: ready ? App.accent : App.theme.raised
    hoverFill: ready ? App.accentHover : steam ? App.theme.hover : fill
    edge: ready ? "transparent" : App.theme.rule
    focusEdge: ready ? "transparent" : App.accent
    contentItem: LabelText {
        text: play.text
        size: play.ready ? play.size : play.quietSize
        font.weight: play.ready ? play.weight : Font.Normal
        color: play.ready ? App.accentInk : App.theme.ink
        horizontalAlignment: Text.AlignHCenter
        verticalAlignment: Text.AlignVCenter
        elide: Text.ElideRight
    }
    Ring { around: play; visible: play.ready && play.visualFocus }
    onClicked: App.send(steam ? "steam" : "play")
}
