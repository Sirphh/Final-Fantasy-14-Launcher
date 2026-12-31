import QtQuick
import Aethergate.Native 1.0

// The stub in portal.cpp answers each chooser as its title says. Another program always
// answers as well.
Main {
    id: win
    width: 980
    height: 680
    property var answers: []
    readonly property var expected: ["early file:///early", "error", "failed", "last file:///early", "old file:///old"]
    Connections {
        target: Chooser
        function onChosen(action, url) { win.answers.push(action + " " + url) }
        function onUnavailable(action) { win.answers.push(action) }
    }
    Timer {
        property int step: -1
        readonly property var titles: ["early", "closed", "failed", "error", "old"]
        interval: 200
        running: true
        repeat: true
        onTriggered: {
            if (++step < titles.length) {
                Chooser.open(titles[step], titles[step], step % 2 ? [] : ["All files (*)"])
            } else if (step === titles.length) {
                Chooser.open("last", "early", [])
            } else if (win.answers.length >= win.expected.length || step > 50) {
                const passed = JSON.stringify(win.answers.sort()) === JSON.stringify(win.expected)
                if (passed) console.info("scenario passed")
                else console.error("Unexpected answers: " + win.answers)
                Qt.exit(passed ? 0 : 1)
            }
        }
    }
}
