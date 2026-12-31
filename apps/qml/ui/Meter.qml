import QtQuick
import QtQuick.Layouts

// The progress of a download.
ColumnLayout {
    id: meter
    property var reading: null
    readonly property var fraction: reading?.fraction ?? null
    Layout.fillWidth: true
    visible: !!reading
    spacing: 4
    Rectangle {
        id: track
        Layout.fillWidth: true
        implicitHeight: 4
        color: App.theme.rule
        clip: true
        Rectangle {
            id: bar
            height: parent.height
            width: track.width * (meter.fraction ?? 0.3)
            gradient: Gradient {
                orientation: Gradient.Horizontal
                GradientStop { position: 0; color: App.theme.primaryBottom }
                GradientStop { position: 1; color: App.theme.primaryTop }
            }
            NumberAnimation on x {
                running: meter.visible && meter.fraction === null
                from: -bar.width
                to: track.width
                duration: 1400
                loops: Animation.Infinite
                onRunningChanged: if (!running) bar.x = 0
            }
        }
    }
    SetupText {
        size: 12
        visible: !!text
        text: {
            const r = meter.reading
            if (!r) return ""
            const pieces = []
            if (r.fraction !== null) pieces.push(Math.round(r.fraction * 100) + "%")
            if (r.remaining) pieces.push(App.bytes(r.remaining) + " remaining")
            if (r.speed) pieces.push(App.bytes(r.speed) + "/s")
            if (r.eta) pieces.push("ETA " + App.eta(r.eta))
            return pieces.join("  ·  ")
        }
    }
}
