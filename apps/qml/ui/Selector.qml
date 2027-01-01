import QtQuick

// Opens the account or the version menu, which Main shows above the page.
PressButton {
    id: selector
    /// The service account, or else the game's version.
    property bool account: false
    /// Fills the launch panel. Otherwise it sits on the artwork, with the label
    /// in the middle.
    property bool boxed: false
    /// Open the menu upward, for a selector near the foot of the window.
    property bool above: false
    property int size: 14
    property color color: App.theme.ink
    readonly property bool trial: App.cfg.trial
    readonly property bool locked: App.state.busy
    text: account ? (App.cfg.edition === "Steam" ? "Steam Account" : "Square Enix Account")
        : App.cfg.edition === "Steam" ? (trial ? "Steam · Free Trial" : "Steam · Full Game")
        : !App.integrated ? "Windows Edition" : trial ? "Windows · Free Trial" : "Windows · Full Game"
    Accessible.role: Accessible.ButtonMenu
    enabled: !locked
    opacity: down ? 0.8 : 1
    padding: 0
    leftPadding: whole(boxed ? 13 : 16)
    rightPadding: whole(boxed ? 13 : 12)
    radius: boxed ? 6 : 8
    focusEdge: account ? App.artAccent : App.accent
    edge: App.menu === selector ? focusEdge : boxed ? Qt.alpha(App.theme.muted, 0.34) : "transparent"
    fill: boxed ? App.theme.raised : "transparent"
    hoverFill: Qt.alpha(selector.color, 0.11)
    contentItem: Item {
        implicitWidth: label.implicitWidth + (caret.visible ? caret.implicitWidth : 0)
        implicitHeight: label.implicitHeight
        LabelText {
            id: label
            anchors.verticalCenter: parent.verticalCenter
            x: selector.boxed ? 0 : selector.whole((parent.width - width - (caret.visible ? caret.width : 0)) / 2)
            width: Math.min(implicitWidth, parent.width - (caret.visible ? caret.width : 0))
            text: selector.text
            size: selector.size
            color: selector.color
            elide: Text.ElideRight
        }
        Glyph {
            id: caret
            visible: !selector.locked
            x: selector.whole(selector.boxed ? parent.width - width : label.x + label.width)
            y: selector.whole((parent.height - height) / 2)
            size: selector.boxed ? 16 : 12
            color: selector.color
            density: selector.density
            path: selector.boxed ? "M5 9l7 7 7-7" : "M9 11.5h6l-3 4.5zM12 13v0"
        }
    }
    onClicked: App.menu = App.menu === selector ? null : selector
}
