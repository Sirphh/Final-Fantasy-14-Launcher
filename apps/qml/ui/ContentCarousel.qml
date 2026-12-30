import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

Card {
    id: hero
    readonly property var slides: App.content.features || []
    readonly property var slide: slides[current] || slides[0] || {}
    property int current: 0
    property bool paused: false

    implicitHeight: Math.max(248, Math.min(336, width * 0.32))
    visible: slides.length > 0
    onSlidesChanged: if (current >= slides.length) current = 0

    function change(step) {
        if (slides.length)
            current = (current + slides.length + step) % slides.length
    }

    HoverHandler { id: pointer }

    Timer {
        interval: 9000
        repeat: true
        running: hero.visible && hero.slides.length > 1 && !hero.paused
                 && !pointer.hovered && !controls.activeFocus && !feature.visualFocus
        onTriggered: hero.change(1)
    }

    Image {
        id: art
        anchors.right: parent.right
        anchors.rightMargin: 10
        anchors.verticalCenter: parent.verticalCenter
        width: parent.width * (hero.slide.fullBleed ? 0.60 : 0.51)
        height: parent.height - 20
        clip: true
        fillMode: hero.slide.fullBleed ? Image.PreserveAspectCrop : Image.PreserveAspectFit
        source: hero.slide.image || ""
        asynchronous: true
        onStatusChanged: if (status === Image.Ready) fade.restart()

        NumberAnimation {
            id: fade
            target: art
            property: "opacity"
            from: 0
            to: 1
            duration: 310
            easing.type: Easing.OutCubic
        }

        Rectangle {
            visible: !!hero.slide.fullBleed
            width: parent.width * 0.28
            height: parent.height
            gradient: Gradient {
                orientation: Gradient.Horizontal
                GradientStop { position: 0; color: App.theme.surface }
                GradientStop { position: 1; color: "transparent" }
            }
        }
    }

    AbstractButton {
        id: feature
        anchors.fill: parent
        hoverEnabled: true
        Accessible.name: (hero.slide.title || "") + " · Open on the Lodestone"
        onClicked: if (hero.slide.url) Qt.openUrlExternally(hero.slide.url)
        background: Rectangle {
            color: "transparent"
            radius: hero.radius
            border.color: feature.visualFocus ? App.theme.focus : App.theme.link
            border.width: feature.visualFocus ? 2 : feature.hovered ? 1 : 0
        }
        contentItem: Item {
            ColumnLayout {
                x: hero.width < 660 ? 16 : 26
                width: hero.width * (hero.slide.image ? 0.47 : 0.92) - x
                anchors.verticalCenter: parent.verticalCenter
                anchors.verticalCenterOffset: controls.visible ? -24 : 0
                spacing: 9

                LabelText {
                    Layout.fillWidth: true
                    size: 12
                    font.letterSpacing: 1.4
                    font.bold: true
                    color: App.theme.accent
                    text: hero.slide.category || ""
                }
                LabelText {
                    Layout.fillWidth: true
                    size: Math.max(22, Math.min(38, hero.width * 0.038))
                    font.weight: Font.DemiBold
                    text: hero.slide.title || ""
                    wrapMode: Text.Wrap
                    maximumLineCount: 3
                    elide: Text.ElideRight
                }
                LabelText {
                    color: App.theme.link
                    text: "View feature  ↗"
                    font.underline: feature.hovered
                }
            }
        }
    }

    RowLayout {
        id: controls
        visible: hero.slides.length > 1
        x: hero.width < 660 ? 16 : 26
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 16
        spacing: 8

        ActionButton {
            Layout.preferredWidth: 38
            text: "‹"
            Accessible.name: "Previous feature"
            onClicked: hero.change(-1)
        }
        LabelText {
            text: (hero.current + 1) + " / " + hero.slides.length
            muted: true
            size: 12
        }
        ActionButton {
            Layout.preferredWidth: 38
            text: "›"
            Accessible.name: "Next feature"
            onClicked: hero.change(1)
        }
        ActionButton {
            text: hero.paused ? "Play" : "Pause"
            Accessible.name: text + " slideshow"
            onClicked: hero.paused = !hero.paused
        }
    }
}
