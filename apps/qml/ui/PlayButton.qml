import QtQuick

// Play, or what keeps it from starting the game. While Steam prepares the game
// it opens Steam instead.
PressButton {
    id: play
    /// Home's Play is flat and stands on the artwork.
    property bool flat: false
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
    fill: ready && flat ? App.theme.play : App.theme.raised
    hoverFill: ready ? App.theme.primaryTop : steam ? App.theme.hover : fill
    edge: !ready ? App.theme.rule : flat ? App.theme.playEdge : App.theme.accent
    focusEdge: ready ? App.theme.primaryInk : App.theme.focus
    contentItem: LabelText {
        text: play.text
        size: play.ready ? play.size : play.quietSize
        font.weight: !play.ready ? Font.Normal : play.flat ? Font.Bold : App.strong
        color: play.ready ? App.theme.primaryInk : App.theme.ink
        horizontalAlignment: Text.AlignHCenter
        verticalAlignment: Text.AlignVCenter
        elide: Text.ElideRight
    }
    Rectangle {
        parent: play.background
        visible: play.ready && !play.flat && !play.hovered
        anchors.fill: parent
        anchors.margins: App.hair
        radius: play.radius - 1
        gradient: Gradient {
            GradientStop { position: 0; color: App.theme.primaryTop }
            GradientStop { position: 1; color: App.theme.primaryBottom }
        }
    }
    onClicked: App.send(steam ? "steam" : "play")
}
