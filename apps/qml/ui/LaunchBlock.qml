pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts

// Home's launch block in mockup pixels: notices, the version, Play and three
// links. Signing in or out replaces all but the notices.
Column {
    id: block
    readonly property alias slot: slot
    readonly property bool wide: App.frame.wide
    readonly property real density: App.zoom * App.frame.scale
    readonly property bool form: !!App.state.play.prompt || out.needed
    // Notices and forms don't grow with the window. In return a smaller
    // interface only shrinks them once Home is below its own size.
    readonly property real small: Math.min(1, density) / density
    function whole(length) {
        return App.frame.whole(length, App.frame.scale)
    }
    width: whole(300)

    Zoomed {
        width: parent.width
        height: block.whole(implicitHeight)
        factor: block.small
        HomeNotices { width: parent.width; form: block.form }
    }
    Item { width: 1; height: block.whole(block.form ? 8 * block.small : 8 / App.frame.scale) }

    Zoomed {
        visible: block.form
        anchors.right: parent.right
        width: Math.min(parent.width, 352 * factor)
        factor: block.small
        Rectangle {
            width: parent.width
            implicitHeight: forms.implicitHeight + 32
            radius: 8
            color: App.plate
            ColumnLayout {
                id: forms
                x: 16
                y: 16
                width: parent.width - 32
                spacing: 8
                Item {
                    id: slot
                    Layout.fillWidth: true
                    visible: !!App.state.play.prompt
                    implicitHeight: children[0]?.implicitHeight ?? 0
                }
                SignOut { id: out; Layout.fillWidth: true }
                CancelButton { }
            }
        }
    }

    Selector {
        objectName: "version"
        visible: !block.form
        width: parent.width
        height: block.whole(block.wide ? 30 : 44)
        above: block.wide
        fill: block.wide ? "transparent" : App.plate
        hoverFill: block.wide ? Qt.alpha(App.theme.ink, 0.11) : App.theme.raised
        density: block.density
    }
    Item { visible: !block.form; width: 1; height: block.whole(block.wide ? 8 : 6) }
    PlayButton {
        visible: !block.form
        width: parent.width
        height: block.whole(88)
        density: block.density
        weight: Font.Bold
        size: 34
        topPadding: ready ? 4 : 1
    }
    Item {
        id: tools
        readonly property bool plated: App.light && !block.wide
        visible: !block.form
        width: parent.width
        height: block.whole(block.wide ? 44 : 46)
        Rectangle {
            visible: tools.plated && links.visible
            y: 6
            width: parent.width
            height: 40
            radius: 8
            color: App.plate
        }
        // Settings are read-only during integrated sign-in. Hold the row's place
        // so Play doesn't move.
        Item {
            id: links
            visible: !App.state.play.active
            x: tools.plated ? 8 : -1
            width: parent.width - 2 * x
            y: tools.plated ? 6 : 0
            height: tools.plated ? 40 : parent.height
            LaunchLinks { id: places }
            component Place: TextLink {
                required property var place
                objectName: "link" + place.label.replace(" ", "")
                anchors.verticalCenter: parent?.verticalCenter
                height: 28
                density: block.density
                padding: 1
                text: place.label
                color: Qt.tint(App.theme.ink, Qt.alpha(App.theme.muted, 0.4))
                onClicked: places.open(place)
            }
            Place { id: manage; place: places.all[0] }
            Place { place: places.all[1]; x: (manage.width + settings.x - width) / 2 }
            Place { id: settings; place: places.all[2]; x: parent.width - width }
        }
    }
}
