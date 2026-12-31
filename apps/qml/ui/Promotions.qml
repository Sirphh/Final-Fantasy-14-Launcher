import QtQuick
import Aethergate.Native 1.0

// What the game's site promotes at the moment, one at a time.
Rectangle {
    id: hero
    readonly property var features: App.content.features
    readonly property var feature: features[current] ?? null
    readonly property string art: feature?.image ?? ""
    readonly property bool bleed: feature?.fullBleed ?? false
    property int current: 0
    property bool paused: false
    radius: 9
    color: App.theme.surface
    gradient: bleed ? null : ground
    onFeaturesChanged: if (current >= features.length) current = 0
    onFeatureChanged: if (feature?.url !== shown) {
        shown = feature?.url
        appear.restart()
    }
    property var shown

    function change(step) {
        current = (current + features.length + step) % features.length
    }

    property Gradient ground: Gradient {
        orientation: Gradient.Horizontal
        GradientStop { position: 0; color: App.theme.canvas }
        GradientStop { position: 1; color: App.theme.surface }
    }
    HoverHandler { id: pointer }
    Timer {
        interval: 9000
        repeat: true
        running: hero.visible && hero.features.length > 1 && !hero.paused && !pointer.hovered
        onTriggered: hero.change(1)
    }

    Item {
        id: visual
        anchors.right: parent.right
        width: parent.width * (hero.bleed ? 0.69 : 0.63)
        height: parent.height
        NumberAnimation { id: appear; target: visual; property: "opacity"; from: 0; to: 1; duration: 330 }
        Picture {
            anchors.fill: parent
            visible: hero.bleed
            source: hero.bleed ? hero.art : ""
            keep: Qt.point(0.5, 0)
            radius: hero.radius
            density: App.zoom
        }
        Image {
            anchors.fill: parent
            anchors.leftMargin: 20
            anchors.rightMargin: 20
            anchors.topMargin: 16
            anchors.bottomMargin: 16
            visible: !hero.bleed && !!hero.art
            source: hero.bleed ? "" : hero.art
            fillMode: Image.PreserveAspectFit
            mipmap: true
        }
        Image {
            anchors.centerIn: parent
            visible: !hero.art
            width: parent.height * 0.8
            height: width
            source: "qrc:/art/crystal.png"
            fillMode: Image.PreserveAspectFit
            mipmap: true
        }
    }
    Rectangle {
        visible: hero.bleed
        x: parent.width * 0.3
        width: parent.width * 0.2
        height: parent.height
        gradient: Gradient {
            orientation: Gradient.Horizontal
            GradientStop { position: 0; color: App.theme.surface }
            GradientStop { position: 1; color: Qt.alpha(App.theme.surface, 0) }
        }
    }
    Column {
        x: 28
        y: (parent.height - 50 - height) / 2
        width: parent.width * 0.42 - x
        spacing: 8
        Cap { visible: !!text; text: hero.feature?.category ?? "" }
        LabelText {
            width: parent.width
            text: hero.feature?.title ?? "Final Fantasy XIV"
            size: hero.height < 240 ? 26 : hero.height < 270 ? 35 : 46
            line: size + 1
            font.family: App.serif
            wrapMode: Text.Wrap
            maximumLineCount: 3
            elide: Text.ElideRight
        }
        TextLink {
            objectName: "featureLink"
            topInset: 4
            topPadding: 9
            text: !hero.feature ? "Open the Play Guide ↗" : hero.feature.category === "EXPANSION" ? "Explore expansion ↗"
                : hero.feature.category === "PATCH RELEASE" ? "Explore the release ↗" : "View feature ↗"
            url: hero.feature?.url ?? "https://na.finalfantasyxiv.com/game_manual/"
        }
    }
    Rectangle {
        visible: !!hero.art
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        anchors.rightMargin: 12
        anchors.bottomMargin: 8
        width: rights.width + 16
        height: rights.height
        radius: 2
        color: Qt.alpha(App.theme.canvas, 0.9)
        LabelText { id: rights; x: 8; text: "© SQUARE ENIX"; size: 10 }
    }
    Rectangle {
        anchors.fill: parent
        radius: hero.radius
        color: "transparent"
        border.color: Qt.alpha(App.theme.muted, 0.24)
        border.width: App.hair
        border.pixelAligned: false
    }
    Row {
        visible: hero.features.length > 1
        x: 28
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 16
        spacing: 8
        ActionButton { text: "‹"; Accessible.name: "Previous feature"; onClicked: hero.change(-1) }
        LabelText {
            anchors.verticalCenter: parent.verticalCenter
            text: (hero.current + 1) + " / " + hero.features.length
            size: 11
            muted: true
        }
        ActionButton { text: "›"; Accessible.name: "Next feature"; onClicked: hero.change(1) }
        ActionButton { text: hero.paused ? "Resume" : "Pause"; onClicked: hero.paused = !hero.paused }
    }
}
