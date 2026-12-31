import QtQuick
import QtQuick.Controls
import QtQuick.Dialogs
import QtQuick.Window
import Aethergate.Native 1.0

ApplicationWindow {
    id: window
    readonly property alias currentPage: page.item
    readonly property alias shell: stage
    title: "Aethergate · FINAL FANTASY XIV Launcher"
    visible: true
    // The header doubles as the title bar on Linux.
    flags: App.linux ? Qt.Window | Qt.FramelessWindowHint : Qt.Window
    minimumWidth: 760
    minimumHeight: 470
    width: Math.max(minimumWidth, Math.min(1280, Screen.desktopAvailableWidth * 0.96))
    height: Math.max(minimumHeight, Math.min(800, Screen.desktopAvailableHeight * 0.92))
    color: App.theme.canvas
    font.family: App.sans
    palette.window: App.theme.canvas
    palette.text: App.theme.ink
    palette.windowText: App.theme.ink
    palette.base: App.theme.surface
    palette.button: App.theme.raised
    palette.buttonText: App.theme.ink
    palette.highlight: App.theme.selected
    palette.highlightedText: App.theme.ink
    property bool allowClose: false
    property string pickerAction
    // The state to return to after the launcher minimizes itself for a game.
    property int restingState: Window.Windowed
    onVisibilityChanged: state => {
        if (state === Window.Windowed || state === Window.Maximized || state === Window.FullScreen)
            restingState = state
    }
    function restore() {
        if (visibility === Window.Minimized)
            visibility = restingState
        raise()
        requestActivate()
    }
    readonly property bool rail: !App.wizard && !App.home && App.page !== "Character"
    readonly property bool leftRail: App.page === "Home" && App.draft !== 2
    readonly property bool prompt: !!App.state.play.prompt || App.askSignOut
    // Home and the launch panel take turns showing the sign-in form.
    readonly property Item slot: rail ? panel.slot : (page.item as Home)?.slot ?? null
    onClosing: event => {
        if (!allowClose) {
            event.accepted = false
            App.send("requestClose")
        }
    }
    Binding { target: App; property: "window"; value: Qt.size(window.width, window.height) }
    Connections {
        target: Backend
        function onEffect(action, value) {
            switch (action) {
            case "navigate": App.go(value); break
            // The Character page has no room for the sign-in form.
            case "signIn": if (App.page === "Character") App.page = "Home"; break
            case "minimize": window.showMinimized(); break
            case "restore": window.restore(); break
            case "close": window.allowClose = true; window.close(); break
            case "exit": Qt.exit(Number(value)); break
            case "copied": App.reported = true; copied.restart(); break
            }
        }
    }
    Connections {
        target: App
        function onPick(action, folder) {
            window.pickerAction = action
            if (folder) folders.open()
            else files.open()
        }
    }
    FileDialog {
        id: files
        title: window.pickerAction === "path.art" ? "Choose Home artwork" : "Choose an executable"
        nameFilters: window.pickerAction === "path.art" ? ["Pictures (*.png *.jpg *.jpeg *.PNG *.JPG *.JPEG)", "All files (*)"]
            : window.pickerAction.endsWith("Command") ? ["All files (*)"] : ["Windows programs (*.exe *.EXE)", "All files (*)"]
        onAccepted: Backend.pick(window.pickerAction, selectedFile)
    }
    FolderDialog {
        id: folders
        title: "Choose a folder"
        onAccepted: Backend.pick(window.pickerAction, selectedFolder)
    }
    Shortcut {
        sequence: "Escape"
        onActivated: {
            if (App.menu) menu.close()
            else if ((page.item as Character)?.back()) return
            else if (App.state.cancel) App.send("cancel")
            else if (App.askSignOut) App.askSignOut = false
            else if (App.wizard) App.send("setup.dismiss")
            else App.go("Home")
        }
    }
    Shortcut { sequence: "Ctrl+,"; enabled: !window.prompt; onActivated: App.go("Settings") }
    Shortcut { sequence: "Ctrl+Return"; enabled: !window.prompt && !App.wizard && !App.blocked; onActivated: App.send("play") }
    Shortcut { sequence: "Ctrl+Q"; onActivated: window.close() }
    Timer { id: copied; interval: 3000; onTriggered: App.reported = false }

    // The interface size setting scales everything in the window. Pages lay out
    // in the room that is left at that size.
    Item {
        id: stage
        width: App.frame.width
        height: App.frame.height
        scale: App.zoom
        transformOrigin: Item.TopLeft

        Backdrop { width: parent.width; visible: !App.wizard }
        Header { id: header; width: parent.width; visible: !App.wizard; z: 1 }
        DraftPicker { id: drafts; y: header.height; width: parent.width; visible: App.state.drafts && !App.wizard }
        Loader {
            id: page
            readonly property real start: header.height + (drafts.visible ? drafts.height : 0)
            x: !window.rail ? 0 : App.frame.padding + (window.leftRail ? App.frame.rail + App.frame.gap : 0)
            y: App.wizard ? 0 : start
            width: window.rail ? App.frame.content : parent.width
            height: parent.height - y
            focus: true
            source: (App.wizard ? "Wizard" : App.page === "GameSettings" ? "Settings" : App.page === "Home" && App.draft ? "Drafts" : App.page) + ".qml"
        }
        LaunchPanel {
            id: panel
            visible: window.rail
            x: window.leftRail ? App.frame.padding : parent.width - App.frame.padding - width
            y: page.start
            width: App.frame.rail
            height: parent.height - y
        }
        Item {
            visible: false
            // As a control it passes on the typeface of its place, which differs on Home.
            Control {
                parent: window.slot ?? stage
                visible: !!App.state.play.prompt && !!window.slot
                width: window.slot?.width ?? 0
                implicitHeight: implicitContentHeight
                contentItem: SignIn { }
            }
        }
        SelectorMenu { id: menu; anchors.fill: parent; z: 2 }
        Hint { anchors.fill: parent; z: 3 }
    }
    ResizeGrips { anchors.fill: parent }
}
