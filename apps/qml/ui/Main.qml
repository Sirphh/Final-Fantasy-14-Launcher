import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Dialogs
import QtQuick.Window
import Aethergate.Native 1.0

ApplicationWindow {
    id: window
    readonly property alias currentPage: page.item
    readonly property alias shell: shellLayout
    title: "Aethergate · FINAL FANTASY XIV Launcher"
    visible: true
    minimumWidth: 620
    minimumHeight: 440
    width: Math.min(1280, Screen.desktopAvailableWidth * 0.94)
    height: Math.min(800, Screen.desktopAvailableHeight * 0.9)
    color: App.theme.canvas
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
    readonly property bool rail: !App.wizard && (width >= 920 || (App.page === "Home" && width >= App.homeRailWidth))
    readonly property bool prompt: !!App.state.play.prompt || signOut.visible
    onClosing: event => {
        if (!allowClose) {
            event.accepted = false
            App.send("requestClose")
        }
    }
    Connections {
        target: Backend
        function onEffect(action, value) {
            switch (action) {
            case "navigate": App.go(value); break
            case "minimize": window.showMinimized(); break
            case "restore": window.restore(); break
            case "close": window.allowClose = true; window.close(); break
            case "exit": Qt.exit(Number(value)); break
            case "copied": copied.restart(); break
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
        function onSignOut() { signOut.open() }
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
        enabled: !window.prompt && (App.wizard || App.page !== "Character")
        onActivated: {
            if (App.wizard) App.send("setup.dismiss")
            else if (App.state.cancel) App.send("cancel")
            else App.go("Home")
        }
    }
    Shortcut { sequence: "Ctrl+,"; enabled: !window.prompt; onActivated: App.go("Settings") }
    Shortcut { sequence: "Ctrl+Return"; enabled: !window.prompt && !App.wizard && !App.blocked; onActivated: App.send("play") }
    Shortcut { sequence: "Ctrl+Q"; onActivated: window.close() }
    Timer { id: copied; interval: 2800 }

    ColumnLayout {
        id: shellLayout
        anchors.fill: parent
        spacing: 0
        Header { Layout.fillWidth: true; enabled: !window.prompt }
        RowLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.minimumHeight: 0
            spacing: 0
            Loader {
                id: page
                Layout.fillWidth: true
                Layout.fillHeight: true
                Layout.minimumWidth: 0
                Layout.minimumHeight: 0
                focus: true
                source: (App.wizard ? "Wizard" : App.page === "Patches" ? "News" : App.page === "GameSettings" ? "Settings" : App.page) + ".qml"
                onLoaded: enter.restart()
                NumberAnimation {
                    id: enter
                    target: page
                    property: "opacity"
                    from: 0.55
                    to: 1
                    duration: 145
                }
            }
            Rectangle { visible: window.rail; Layout.fillHeight: true; implicitWidth: 1; color: App.theme.rule }
            LaunchPanel {
                visible: window.rail
                Layout.preferredWidth: Math.min(360, Math.max(262, window.width * 0.25))
                Layout.fillHeight: true
                Layout.minimumHeight: 0
            }
        }
        CompactPlay { Layout.fillWidth: true; visible: !App.wizard && !window.rail }
        Rectangle {
            Layout.fillWidth: true
            implicitHeight: Math.max(34, feedback.implicitHeight + 12)
            color: App.error ? App.theme.alertFill : App.theme.surface
            Rectangle { width: parent.width; height: 1; color: App.theme.rule }
            RowLayout {
                id: feedback
                anchors.centerIn: parent
                width: parent.width - 36
                spacing: 10
                Rectangle {
                    color: App.error ? App.theme.alert : App.offline ? App.theme.caution : App.theme.online
                    implicitWidth: 7; implicitHeight: 7; radius: 4
                }
                LabelText {
                    size: 12
                    muted: true
                    text: App.offline ? "Offline" : "English (NA)"
                }
                LabelText {
                    Layout.fillWidth: true
                    size: 13
                    color: App.error ? App.theme.alert : App.theme.muted
                    text: copied.running ? "Launch report copied" : App.state.closing ? "Finishing changes…" :
                        App.message || (App.state.saving ? "Saving…" : App.state.stage)
                    wrapMode: Text.Wrap
                    maximumLineCount: 4
                    elide: Text.ElideRight
                }
                ActionButton {
                    visible: App.error || App.state.retry
                    quiet: true
                    text: "Copy report"
                    padding: 3
                    onClicked: App.send("report")
                }
                ActionButton {
                    quiet: true
                    padding: 3
                    text: "Activity"
                    visible: !App.wizard
                    onClicked: App.go("Activity")
                }
                LabelText {
                    visible: window.width > 800
                    muted: true
                    size: 12
                    text: "v" + App.updates.version
                }
            }
        }
    }
    SignIn { }
    SignOut { id: signOut }
}
