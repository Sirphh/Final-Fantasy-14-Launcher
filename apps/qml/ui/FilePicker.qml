import QtQuick
import QtQuick.Controls
import QtQuick.Dialogs
import Aethergate.Native 1.0

// Asks for a file or folder. The desktop opens its own chooser, and Qt draws one in the
// window where there is none.
Item {
    id: picker
    /// Whether Qt's chooser is open.
    readonly property bool shown: files.visible || folders.visible
    property string action
    property bool folder: false
    // Qt 6.4 leaves the field with the path white.
    onShownChanged: if (shown) Qt.callLater(tint, Overlay.overlay)
    function tint(item) {
        if (item.upButton) item.background.color = App.theme.raised
        else Array.from(item.children).forEach(tint)
    }

    Connections {
        target: App
        function onPick(action, folder) {
            picker.action = action
            picker.folder = folder
            if (folder) Chooser.open(action, folders.title, [])
            else Chooser.open(action, files.title, files.nameFilters)
        }
    }
    Connections {
        target: Chooser
        function onChosen(action, url) { Backend.pick(action, url) }
        function onUnavailable(action) {
            // The player has asked for something else since.
            if (action !== picker.action) return
            if (picker.folder) folders.open()
            else files.open()
        }
    }
    FileDialog {
        id: files
        title: picker.action === "path.art" ? "Choose Home artwork" : "Choose an executable"
        nameFilters: picker.action === "path.art" ? ["Pictures (*.png *.jpg *.jpeg *.PNG *.JPG *.JPEG)", "All files (*)"]
            : picker.action.endsWith("Command") ? ["All files (*)"] : ["Windows programs (*.exe *.EXE)", "All files (*)"]
        onAccepted: Backend.pick(picker.action, selectedFile)
    }
    FolderDialog {
        id: folders
        title: "Choose a folder"
        onAccepted: Backend.pick(picker.action, selectedFolder)
    }
}
