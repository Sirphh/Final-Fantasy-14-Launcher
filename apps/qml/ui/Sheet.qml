import QtQuick
import QtQuick.Layouts

// A page beside the launch panel: one column, centered where the page is wider.
PageScroll {
    id: sheet
    default property alias items: column.data
    property real limit: 1200
    readonly property real span: Math.min(limit, availableWidth)
    outside: (App.frame.gap + 6) / 2
    spacing: 12
    contentHeight: column.height + 2 * App.frame.gap
    ColumnLayout {
        id: column
        x: App.frame.whole((sheet.availableWidth - width) / 2)
        y: App.frame.gap
        width: sheet.span
        height: implicitHeight
        spacing: sheet.spacing
    }
}
