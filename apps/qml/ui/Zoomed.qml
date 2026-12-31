import QtQuick

// Lays out one item at another scale and takes up the room this leaves.
Item {
    id: zoomed
    default property alias body: page.data
    property real factor: 1
    readonly property Item content: page.children[0] ?? null
    implicitWidth: (content?.implicitWidth ?? 0) * factor
    implicitHeight: (content?.implicitHeight ?? 0) * factor
    Item {
        id: page
        width: zoomed.width / zoomed.factor
        height: zoomed.height / zoomed.factor
        scale: zoomed.factor
        transformOrigin: Item.TopLeft
    }
}
