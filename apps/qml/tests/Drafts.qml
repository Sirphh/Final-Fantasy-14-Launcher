import QtQuick
import Aethergate.Native 1.0

// The arrangements of Home that --layout-drafts compares.
Main {
    id: win
    width: 1280
    height: 800
    property int draft: 1
    property int elapsed: 0
@TOOLS@
    Timer {
        interval: 80
        running: true
        repeat: true
        onTriggered: {
            if (++win.elapsed > 80) {
                console.error("Timed out on a draft", win.draft)
                Qt.exit(2)
                return
            }
            if (!win.currentPage || !App.content.stories.length) return
            const choice = win.draft % 4
            if (App.draft !== choice) {
                win.find("draft" + choice).clicked()
                return
            }
            const beside = win.find("railPlay")
            if (choice ? !beside || win.find("play") : beside || !win.find("play")) return
            if (choice && beside.mapToItem(win.shell, 0, 0).x > win.shell.width / 2 !== (choice === 2)) { Qt.exit(3); return }
            const cut = win.cut()
            if (cut.length) {
                console.error("Draft", choice, "cuts", cut.join(" · "))
                Qt.exit(4)
                return
            }
            if (choice) {
                ++win.draft
                return
            }
            console.info("scenario passed")
            win.close()
        }
    }
}
