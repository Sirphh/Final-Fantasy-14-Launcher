import QtQuick
import QtQuick.Layouts

// Options of the same width, as many next to each other as are easy to read.
GridLayout {
    Layout.fillWidth: true
    columns: width >= 526 ? 4 : 2
    columnSpacing: 8
    rowSpacing: 8
    enabled: App.canEdit
}
