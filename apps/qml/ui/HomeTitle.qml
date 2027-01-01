pragma ComponentBehavior: Bound
import QtQuick

// The name of the picture, on top of it. `factor` shrinks it in short windows.
Column {
    id: title
    property real factor: 1
    /// The room beside the launch block.
    property real room: 600
    readonly property real density: App.zoom * App.frame.scale
    readonly property var picture: App.picture(App.shown)
    readonly property bool custom: App.shown === "Custom"
    readonly property bool wordmark: picture.wordmark ?? false

    // Bright art needs a soft shadow under text, so spread faint copies around.
    component Shaded: Item {
        id: shaded
        property alias text: label.text
        property alias size: label.size
        property alias line: label.line
        implicitWidth: Math.min(natural.implicitWidth, title.room / title.factor)
        implicitHeight: label.implicitHeight
        // Qt 6.4 measures a wrapped text again when its width changes, which would go
        // in circles. This one never wraps.
        LabelText {
            id: natural
            visible: false
            text: label.text
            size: label.size
            font.family: App.homeSerif
        }
        Repeater {
            model: 8
            LabelText {
                required property int index
                readonly property real reach: index % 2 ? 1.5 : 3
                x: Math.cos(index * Math.PI / 4) * reach
                y: Math.sin(index * Math.PI / 4) * reach + 1
                width: shaded.width
                wrapMode: Text.Wrap
                text: shaded.text
                size: shaded.size
                line: shaded.line
                font.family: App.homeSerif
                color: App.scene
                opacity: 0.13
                Accessible.ignored: true
            }
        }
        LabelText { id: label; width: parent.width; font.family: App.homeSerif; color: "white"; wrapMode: Text.Wrap }
    }

    Zoomed {
        id: heading
        factor: title.factor
        Column {
            // The wordmarks have transparent margins, so pull their neighbors in.
            Item {
                visible: title.wordmark
                width: 380 - 26
                height: 190 - 33.5 - 18.5
                Image {
                    x: -26
                    y: -33.5
                    width: 380
                    height: 190
                    source: parent.visible ? "qrc:/art/dawntrail.png" : ""
                    fillMode: Image.PreserveAspectFit
                    mipmap: true
                    asynchronous: true
                }
            }
            Item {
                visible: title.custom
                width: 286
                height: 98
                Image {
                    x: -2
                    width: 288
                    height: 90
                    source: "qrc:/art/logo.png"
                    fillMode: Image.PreserveAspectFit
                    mipmap: true
                }
            }
            Shaded {
                visible: !title.custom && !title.wordmark
                text: title.picture.title
                size: 46
                line: 58
            }
            Shaded {
                text: title.picture.subtitle
                size: 30
                line: 40
            }
        }
    }
    Item { width: 1; height: App.frame.whole(heading.height + 9 * title.factor, App.frame.scale) - heading.height }
    Zoomed {
        id: controls
        // The button stays large enough to read and to press, and the dots keep
        // their size.
        readonly property real unit: 1 / App.frame.scale / factor
        readonly property real density: title.density * factor
        factor: Math.max(title.factor, 13 / 16 / App.frame.scale)
        Row {
            spacing: 10
            PressButton {
                id: more
                text: "Learn More"
                width: App.frame.whole(implicitWidth, 1 / controls.unit)
                height: App.frame.whole(Math.max(44, 32 * controls.unit), 1 / controls.unit)
                density: controls.density
                leftPadding: 25
                rightPadding: 25
                radius: 8
                fill: "#b30a0a0c"
                hoverFill: App.palettes.colors.Dark.hover
                edge: "#b3ffffff"
                focusEdge: App.artAccent
                contentItem: LabelText {
                    text: more.text
                    size: 16
                    color: "white"
                    verticalAlignment: Text.AlignVCenter
                }
                onClicked: App.open(title.picture.url)
            }
            Grid {
                anchors.verticalCenter: parent.verticalCenter
                columns: Math.max(1, Math.floor((title.room / controls.factor - more.width - parent.spacing) / (20 * controls.unit)))
                Repeater {
                    model: App.slides
                    PressButton {
                        id: dot
                        required property string modelData
                        objectName: "slide" + modelData
                        width: 20 * controls.unit
                        height: width
                        density: controls.density
                        text: App.picture(modelData).title
                        hint: text
                        hoverFill: "#33ffffff"
                        focusEdge: App.artAccent
                        contentItem: Item {
                            Dot {
                                anchors.centerIn: parent
                                size: 9 * controls.unit
                                color: dot.modelData === App.shown ? "white" : "#8b8d95"
                                rim: Qt.alpha(App.scene, 0.35)
                                rimWidth: 1 / title.density
                            }
                        }
                        onClicked: App.slide = modelData
                    }
                }
            }
        }
    }
}
