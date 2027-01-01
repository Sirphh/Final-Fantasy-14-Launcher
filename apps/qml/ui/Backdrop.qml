pragma ComponentBehavior: Bound
import QtQuick

// The artwork behind the header and the top of every page. The picture has the
// same place on each, so it stays put when the player changes tabs.
Item {
    id: backdrop
    readonly property Geometry frame: App.frame
    readonly property bool home: App.home
    readonly property string wanted: App.picture(App.slide).file
    height: home ? frame.art : frame.pageEnd
    clip: true

    component Slide: Rectangle {
        id: slide
        property var picture: null
        property string file: ""
        readonly property bool custom: picture?.name === "Custom"
        readonly property bool portrait: custom && art.implicitHeight >= art.implicitWidth
        // A tall picture can't span a wide window. It sits beside the title there
        // and blends into the scene.
        readonly property real share: portrait && App.frame.wide ? 0.55 : 1
        // The part to keep in view where the window cuts the picture.
        readonly property point keep: !picture || custom ? Qt.point(0.5, portrait ? 0.15 : 0.5)
            : Qt.point(App.frame.wide ? picture.x : picture.narrowX, picture.y)
        readonly property bool ready: !!file && art.status === Image.Ready
        anchors.fill: parent
        color: App.scene
        Item {
            id: place
            anchors.right: parent.right
            width: parent.width * slide.share
            height: parent.height
            clip: slide.share < 1
            Image {
                id: art
                readonly property real factor: implicitWidth > 0 && implicitHeight > 0 ? Math.max(place.width / implicitWidth, place.height / implicitHeight) : 0
                objectName: slide.z === 1 ? "artwork" : ""
                asynchronous: true
                source: slide.file
                width: implicitWidth * factor
                height: implicitHeight * factor
                x: (place.width - width) * slide.keep.x
                y: (place.height - height) * slide.keep.y
            }
            Rectangle {
                visible: slide.share < 1
                width: parent.width * 0.45
                height: parent.height
                gradient: Gradient {
                    orientation: Gradient.Horizontal
                    GradientStop { position: 0; color: App.scene }
                    GradientStop { position: 1; color: Qt.alpha(App.scene, 0) }
                }
            }
        }
        onReadyChanged: if (ready) backdrop.present(slide)
    }

    // Decode the next picture behind the current one, and fade it in on top.
    property Slide front: first
    readonly property Slide back: front === first ? second : first
    onWantedChanged: load()
    Component.onCompleted: load()
    function load() {
        fade.complete()
        const next = front.file ? back : front
        if (front.file === wanted) {
            back.file = ""
            return
        }
        next.file = ""
        next.picture = App.picture(App.slide)
        next.file = wanted
    }
    function present(slide) {
        App.shown = slide.picture.name
        if (slide === front) {
            App.look = slide.picture.look
            App.oldLook = App.look
            return
        }
        App.oldLook = App.look
        slide.opacity = 0
        slide.z = 1
        front.z = 0
        front = slide
        App.look = slide.picture.look
        fade.target = slide
        fade.restart()
    }
    Binding { target: App; property: "change"; value: backdrop.front.opacity }
    NumberAnimation {
        id: fade
        property: "opacity"
        to: 1
        duration: 700
        easing.type: Easing.InOutQuad
        onFinished: backdrop.back.file = ""
    }
    // Nothing draws a hidden window, so the picture it has is enough.
    property bool seen: true
    Connections {
        target: backdrop.Window.window
        enabled: !backdrop.seen
        function onFrameSwapped() { backdrop.seen = true }
    }
    Timer {
        interval: 30000
        running: App.cfg.rotate && !App.cfg.art && App.shown === App.slide && backdrop.seen
        onTriggered: {
            backdrop.seen = false
            App.slide = App.slides[(App.slides.indexOf(App.slide) + 1) % App.slides.length]
        }
    }

    Item {
        width: parent.width
        height: backdrop.frame.picture
        Slide { id: first; z: 1 }
        Slide { id: second }
    }

    // Home darkens the picture behind the tabs, then lets it be.
    Rectangle {
        id: top
        readonly property int hold: Math.round(Math.max(backdrop.frame.height * 0.19, 148 * backdrop.frame.scale))
        visible: backdrop.home
        width: parent.width
        height: Math.round(hold + backdrop.frame.height * (App.scrim("end") - 0.19))
        gradient: Gradient {
            GradientStop { position: 0; color: Qt.alpha(App.scene, App.scrim("top")) }
            GradientStop { position: top.hold / top.height; color: Qt.alpha(App.scene, App.scrim("middle")) }
            GradientStop { position: 1; color: Qt.alpha(App.scene, 0) }
        }
    }
    // The other pages darken it on the left, behind the wordmarks and tabs. That
    // reaches well past the tabs, or a bright picture swallows the last ones.
    Rectangle {
        visible: !backdrop.home
        width: Math.max(backdrop.frame.width * 0.8, 1070 * backdrop.frame.scale)
        height: parent.height
        gradient: Gradient {
            orientation: Gradient.Horizontal
            GradientStop { position: 0.125; color: Qt.alpha(App.scene, 0.9) }
            GradientStop { position: 1; color: Qt.alpha(App.scene, 0) }
        }
    }
    Rectangle {
        visible: !backdrop.home
        anchors.fill: parent
        color: Qt.alpha(App.scene, App.light ? 0.45 : 0.3)
    }
    Rectangle {
        y: backdrop.home ? backdrop.frame.fade : backdrop.frame.pageFade
        width: parent.width
        height: parent.height - y
        gradient: Gradient {
            GradientStop { position: 0; color: Qt.alpha(App.theme.canvas, 0) }
            GradientStop { position: 1; color: App.theme.canvas }
        }
    }
}
