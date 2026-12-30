import QtQuick
import QtQuick.Layouts
import QtQuick.Controls

ColumnLayout {
    id: meter
    property var reading
    Layout.fillWidth: true
    visible: !!reading
    ProgressBar {
        Layout.fillWidth: true
        indeterminate: !meter.reading || meter.reading.fraction === null
        value: meter.reading?.fraction ?? 0
        palette.highlight: App.theme.accent
    }
    LabelText {
        Layout.fillWidth: true
        wrapMode: Text.Wrap
        muted: true
        size: 13
        text: {
            const r = meter.reading
            if (!r) return ""
            const pieces = []
            if (r.fraction !== null) pieces.push(Math.round(r.fraction * 100) + "%")
            if (r.remaining !== null) pieces.push(App.bytes(r.remaining) + " remaining")
            if (r.speed) pieces.push(App.bytes(r.speed) + "/s")
            if (r.eta) pieces.push("ETA " + App.eta(r.eta))
            return pieces.join("  ·  ")
        }
    }
}
