pragma ComponentBehavior: Bound
import QtQuick

// The name of the expansion on the artwork. `factor` shrinks it in short windows.
Column {
    id: title
    property real factor: 1
    /// The room beside the launch block.
    property real room: 600
    readonly property real density: App.zoom * App.frame.scale
    readonly property bool custom: App.shown === "Custom"
    readonly property var text: ({
        Dawntrail: ["Journey to Tural", "https://na.finalfantasyxiv.com/dawntrail/"],
        Endwalker: ["Beyond the Final Days", "https://na.finalfantasyxiv.com/endwalker/"],
        Shadowbringers: ["Become the Warrior of Darkness", "https://na.finalfantasyxiv.com/shadowbringers/"],
        Custom: ["Explore Eorzea", "https://na.finalfantasyxiv.com/game_manual/"]
    })[App.shown]

    // Bright art needs a soft shadow under text, so spread faint copies around.
    component Shaded: Item {
        id: shaded
        property alias text: label.text
        property alias size: label.size
        property alias line: label.line
        property alias color: label.color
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
        LabelText { id: label; width: parent.width; font.family: App.homeSerif; wrapMode: Text.Wrap }
    }

    Zoomed {
        id: heading
        factor: title.factor
        Column {
            // The wordmarks have transparent margins, so pull their neighbors in.
            Item {
                visible: App.shown === "Dawntrail"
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
                visible: !title.custom && App.shown !== "Dawntrail"
                text: App.shown
                size: 46
                line: 58
                color: "#ffebc2"
            }
            Shaded {
                text: title.text[0]
                size: 30
                line: 40
                color: "#f3f5fb"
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
                fill: "#bb141723"
                hoverFill: "#303349"
                edge: "#c7e5cda4"
                contentItem: LabelText {
                    text: more.text
                    size: 16
                    color: "#fff5e2"
                    verticalAlignment: Text.AlignVCenter
                }
                onClicked: App.open(title.text[1])
            }
            Row {
                anchors.verticalCenter: parent.verticalCenter
                Repeater {
                    model: App.slides
                    PressButton {
                        id: dot
                        required property string modelData
                        objectName: "slide" + modelData
                        width: 20 * controls.unit
                        height: width
                        density: controls.density
                        text: modelData === "Custom" ? "Custom artwork" : modelData
                        hint: text
                        hoverFill: "#33ffffff"
                        contentItem: Item {
                            Dot {
                                anchors.centerIn: parent
                                size: 9 * controls.unit
                                color: dot.modelData === App.shown ? "white" : "#878990"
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
