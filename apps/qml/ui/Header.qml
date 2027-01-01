pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls

// The wordmarks over the tabs, with the account menu and the window buttons in
// the corner. Its sizes are those of the mockups.
Control {
    id: header
    readonly property real unit: App.frame.scale
    readonly property real density: App.zoom * unit
    // The artwork stays dark in the Light theme.
    readonly property color ink: App.palettes.colors.Dark.ink
    // The wordmarks give way to the account menu in the narrowest windows.
    readonly property real brand: App.frame.width < 820 ? 0.76 : 1
    readonly property var tabs: [["Home", "Home"], ["News", "News"], ["Patches", "Patch Notes"], ["Worlds", "Worlds"], ["Character", "Character"], ["Settings", "Settings"]]
    implicitHeight: App.frame.header
    padding: 0
    font.family: App.homeSans
    contentItem: Zoomed {
        factor: header.unit
        Item {
            anchors.fill: parent
            DragArea { anchors.fill: parent }
            Item {
                id: brand
                x: 32
                y: 16
                scale: header.brand
                transformOrigin: Item.Left
                // The wordmarks shrink towards the middle of their own line.
                width: 440
                height: 66
                Image {
                    width: 232
                    height: 72.5
                    source: "qrc:/art/logo.png"
                    fillMode: Image.PreserveAspectFit
                    mipmap: true
                }
                Rectangle {
                    // A line between two pixels of the window would be soft.
                    x: (App.frame.whole(32 + 254 * header.brand, header.unit) - 32) / header.brand
                    y: 12
                    width: 1 / (header.density * header.brand)
                    height: 44
                    color: "#38ffffff"
                }
                Image {
                    x: 279.5
                    y: 19.5
                    width: 27
                    height: 27
                    source: "qrc:/art/crystal.png"
                    fillMode: Image.PreserveAspectFit
                    mipmap: true
                }
                LabelText {
                    x: 319
                    y: 18
                    text: "Aethergate"
                    font.family: App.homeSerif
                    size: 23
                    line: 32
                    color: header.ink
                }
            }
            Row {
                x: 32
                anchors.bottom: parent.bottom
                Repeater {
                    model: header.tabs
                    PressButton {
                        id: tab
                        required property var modelData
                        readonly property string page: modelData[0]
                        readonly property bool chosen: App.page === page || (page === "Settings" && ["Manage", "GameSettings", "Activity"].includes(App.page))
                        readonly property bool update: page === "Settings" && App.updates.waiting
                        objectName: "nav" + page
                        text: modelData[1]
                        enabled: !(App.state.play.active && page === "Character")
                        padding: 0
                        topPadding: 2
                        leftPadding: 22
                        rightPadding: 22
                        height: 48
                        density: header.density
                        hoverFill: "#16ffffff"
                        focusEdge: App.artAccent
                        Accessible.role: Accessible.PageTab
                        contentItem: Item {
                            implicitWidth: regular.implicitWidth
                            // The regular label sets the width, so the bold one
                            // doesn't move the other tabs.
                            LabelText {
                                id: regular
                                anchors.centerIn: parent
                                visible: !tab.chosen
                                text: tab.text
                                size: 17
                                color: header.ink
                            }
                            LabelText {
                                anchors.centerIn: parent
                                visible: tab.chosen
                                text: tab.text
                                size: 17
                                font.weight: Font.Bold
                                color: header.ink
                            }
                            Dot {
                                visible: tab.update
                                x: parent.width + 5
                                y: parent.height / 2 - 12
                                color: App.palettes.colors.Dark.caution
                            }
                        }
                        Rectangle {
                            parent: tab.background
                            visible: tab.chosen
                            anchors.bottom: parent.bottom
                            width: parent.width
                            height: 3
                            color: App.artAccent
                        }
                        onClicked: App.go(page)
                    }
                }
            }
            Rectangle {
                id: plate
                readonly property real cell: App.frame.whole(44, header.unit)
                anchors.right: parent.right
                anchors.top: parent.top
                anchors.margins: App.frame.whole(16, header.unit)
                width: corner.width
                height: cell
                radius: 8
                color: Qt.alpha(App.scene, 0.78)
                Row {
                    id: corner
                    Selector {
                        objectName: "account"
                        account: true
                        height: plate.cell
                        color: header.ink
                        density: header.density
                    }
                    WindowButtons {
                        cell: plate.cell
                        size: 23
                        minimize: "M6.5 11.5h11"
                        color: header.ink
                        focusEdge: App.artAccent
                        density: header.density
                    }
                }
            }
        }
    }
}
