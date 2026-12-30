pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls

Rectangle {
    id: hero
    color: "#0b111e"
    clip: true
    readonly property var slides: (App.cfg.custom ? ["Custom"] : []).concat(["Dawntrail", "Endwalker", "Shadowbringers"])
    readonly property string initial: App.cfg.custom ? "Custom" : App.cfg.artwork || App.theme.artwork
    property string slide: initial
    readonly property bool custom: slide === "Custom" && !!App.cfg.custom
    readonly property string picture: custom ? App.cfg.custom : "qrc:/art/" + (slide === "Custom" ? initial : slide) + ".jpg"
    readonly property var titles: ({
        "Dawntrail": ["Journey to Tural","https://na.finalfantasyxiv.com/dawntrail/"],
        "Endwalker": ["Beyond the Final Days","https://na.finalfantasyxiv.com/endwalker/"],
        "Shadowbringers": ["Become the Warrior of Darkness","https://na.finalfantasyxiv.com/shadowbringers/"],
        "Custom": ["Explore Eorzea","https://na.finalfantasyxiv.com/game_manual/"]
    })
    onInitialChanged: slide = initial
    function advance(delta) {
        slide = slides[(slides.indexOf(slide) + delta + slides.length) % slides.length]
        if (rotationTimer.running) rotationTimer.restart()
    }
    Timer {
        id: rotationTimer
        interval: 30000
        running: hero.visible && App.cfg.rotate && !App.cfg.art && !hover.hovered
        repeat: true
        onTriggered: hero.advance(1)
    }
    HoverHandler { id: hover }
    // Decode only the next slide. Retain the previous texture until the new
    // image is ready, then let the scene graph animate just the opacity.
    property int front: 0
    onPictureChanged: Qt.callLater(showSlide)
    Component.onCompleted: first.source = picture
    function showSlide() {
        const next = front === 0 ? back : first
        const current = front === 0 ? first : back
        if (!next || !picture || current.source.toString() === picture) return
        if (next.source.toString() !== picture)
            next.source = picture
        else if (next.status === Image.Ready)
            front = next.number
    }
    component Layer: Image {
        required property int number
        asynchronous: true
        fillMode: Image.PreserveAspectCrop
        horizontalAlignment: Image.AlignRight
        anchors.fill: parent
        opacity: hero.front === number ? 1 : 0
        sourceClipRect: source.toString().endsWith("Endwalker.jpg") ? Qt.rect(1088,0,1472,1440) :
             source.toString().endsWith("Shadowbringers.jpg") ? Qt.rect(1040,0,1520,1440) : Qt.rect(0,0,0,0)
        onStatusChanged: if (status === Image.Ready && source.toString() === hero.picture) hero.front = number
        Behavior on opacity { NumberAnimation { duration: 520; easing.type: Easing.InOutQuad } }
    }
    Layer { id: first; number: 0 }
    Layer { id: back; number: 1 }
    Rectangle { anchors.fill: parent; color: hero.custom ? "transparent" : App.theme.artworkTint }
    Rectangle {
        anchors.fill: parent
        gradient: Gradient {
            orientation: Gradient.Horizontal
            GradientStop { position: 0; color: "#f5070e1e" }
            GradientStop { position: 0.36; color: "#b1091629" }
            GradientStop { position: 0.73; color: "#00091220" }
        }
    }
    Rectangle {
        anchors.fill: parent
        gradient: Gradient {
            GradientStop { position: 0.5; color: "#00081121" }
            GradientStop { position: 1; color: "#ce07111f" }
        }
    }
    Column {
        x: Math.max(30, parent.width * 0.067)
        anchors.verticalCenter: parent.verticalCenter
        anchors.verticalCenterOffset: -9
        width: Math.min(parent.width * 0.46, parent.height * 1.24)
        spacing: Math.max(8, hero.height * 0.036)
        Image {
            source: "qrc:/art/logo.png"
            width: parent.width
            height: width * 0.3125
            fillMode: Image.PreserveAspectFit
            mipmap: true
        }
        LabelText {
            anchors.horizontalCenter: parent.horizontalCenter
            text: hero.slide.toUpperCase()
            font.letterSpacing: 3.2
            size: Math.min(17, Math.max(11, hero.width * 0.017))
            color: "#f5d6a1"
            visible: !hero.custom
        }
        Button {
            id: more
            anchors.horizontalCenter: parent.horizontalCenter
            text: hero.titles[hero.slide][0] + "   ↗"
            padding: 9
            horizontalPadding: 14
            width: Math.min(implicitWidth, parent.width + 18)
            contentItem: LabelText {
                text: more.text
                size: hero.width < 670 ? 13 : 15
                color: "white"
                elide: Text.ElideRight
                horizontalAlignment: Text.AlignHCenter
            }
            background: Rectangle {
                color: more.hovered ? "#c5324761" : "#99091020"
                border.color: more.visualFocus ? "white" : "#bcecd3ab"
                radius: 6
            }
            onClicked: Qt.openUrlExternally(hero.titles[hero.slide][1])
        }
    }
    Row {
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 8
        anchors.horizontalCenter: parent.horizontalCenter
        spacing: 2
        Repeater {
            model: hero.slides
            AbstractButton {
                id: dot
                required property string modelData
                width: 30
                height: 28
                hoverEnabled: true
                Accessible.name: modelData
                ToolTip.visible: hovered || visualFocus
                ToolTip.text: modelData
                background: Rectangle {
                    anchors.centerIn: parent
                    width: dot.modelData === hero.slide ? 24 : 9
                    height: 7
                    radius: 5
                    color: dot.modelData === hero.slide || dot.hovered || dot.visualFocus ? "white" : "#9affffff"
                    Behavior on width { NumberAnimation { duration: 180 } }
                }
                onClicked: hero.slide = modelData
            }
        }
    }
    LabelText {
        anchors.bottom: parent.bottom
        anchors.right: parent.right
        anchors.margins: 13
        color: "#e0ffffff"
        text: "© SQUARE ENIX"
        size: 10
        visible: !hero.custom
    }
    Row {
        anchors.right: parent.right
        anchors.margins: 18
        anchors.top: parent.top
        spacing: 5
        Repeater {
            model: ["‹", "›"]
            Button {
                id: arrow
                required property string modelData
                required property int index
                width: 34; height: 34
                text: modelData
                Accessible.name: index ? "Next artwork" : "Previous artwork"
                contentItem: LabelText {
                    text: arrow.text
                    color: "white"
                    horizontalAlignment: Text.AlignHCenter
                    verticalAlignment: Text.AlignVCenter
                    size: 24
                }
                background: Rectangle { radius: 7; color: arrow.hovered || arrow.visualFocus ? "#e72e4760" : "#9a091522" }
                onClicked: hero.advance(index ? 1 : -1)
            }
        }
    }
}
