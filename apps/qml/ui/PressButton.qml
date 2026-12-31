import QtQuick
import QtQuick.Controls

// The base of every control. Its border is always there, so the outline that
// marks keyboard focus doesn't move anything.
AbstractButton {
    id: control
    property real radius: 6
    property color fill: "transparent"
    property color hoverFill: fill
    property color edge: "transparent"
    property color hoverEdge: edge
    property color focusEdge: App.theme.focus
    /// Explains the control after a moment under the pointer, or with Tab.
    property string hint: ""
    property string hintLine: ""
    property int cursor: Qt.PointingHandCursor
    /// Window pixels for each of its own, where a parent is scaled.
    property real density: App.zoom
    readonly property bool lit: hovered || visualFocus
    readonly property bool explain: enabled && lit && !!hint
    padding: 1
    // Rounded up to whole pixels of the window. A text that lacks the smallest part of
    // its width is shortened.
    implicitWidth: Math.ceil((implicitContentWidth + leftPadding + rightPadding) * density) / density
    hoverEnabled: true
    focusPolicy: Qt.StrongFocus
    opacity: !enabled ? 0.55 : down ? 0.8 : 1
    // Platform themes may only map Space to buttons. Accept Enter everywhere.
    Keys.onReturnPressed: event => { if (!event.isAutoRepeat) control.clicked() }
    Keys.onEnterPressed: event => { if (!event.isAutoRepeat) control.clicked() }
    onExplainChanged: {
        if (explain) App.hinted = control
        else if (App.hinted === control) App.hinted = null
    }
    /// The nearest length that is whole pixels of the window, for sharp icons.
    function whole(length) {
        return Math.round(length * density) / density
    }
    HoverHandler { cursorShape: control.enabled ? control.cursor : Qt.ArrowCursor }
    background: Rectangle {
        radius: control.radius
        color: control.hovered ? control.hoverFill : control.fill
        border.width: 1 / control.density
        border.pixelAligned: false
        border.color: control.visualFocus ? control.focusEdge : control.hovered ? control.hoverEdge : control.edge
    }
}
