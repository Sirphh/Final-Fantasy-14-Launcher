pragma ComponentBehavior: Bound
import QtQuick

PageScroll {
    id: page
    readonly property alias slot: launch.slot
    readonly property Geometry frame: App.frame
    readonly property var events: {
        const items = App.content.features.filter(item => item.category === "EVENT" && item.image)
        // Keep a single seasonal event in the second tile, beside Crossroads.
        return items.length === 1 ? [null, items[0]] : items
    }
    font.family: App.homeSans
    contentHeight: body.height * body.scale

    // Everything here is in mockup pixels.
    Item {
        id: body
        readonly property bool wide: page.frame.wide
        readonly property real panels: wide ? Math.max(news.height, tiles.height) : news.height + 16 + tiles.height
        readonly property real room: page.height / scale
        width: page.width / scale
        height: Math.max(room, wide ? Math.max(panels + 12 + title.implicitHeight, launch.height) + 32
            : 16 + Math.max(title.implicitHeight, launch.height + 3) + 31 + panels + 32)
        scale: page.frame.scale
        transformOrigin: Item.TopLeft

        HomeTitle {
            id: title
            factor: page.frame.title
            room: (body.wide ? launch.x : launch.x - 8) - x - 12
            x: 44
            y: body.wide ? (body.height - 32 - body.panels - 12 - height) / 2 : body.height - 32 - body.panels - 31 - height
        }
        NewsPanel {
            id: news
            x: 32
            y: body.wide ? body.height - 32 - height : tiles.y - 16 - height
            width: body.wide ? tiles.x - 16 - x : body.width - 64
            rows: page.frame.newsRows
        }
        Grid {
            id: tiles
            readonly property real share: Math.max(200, (body.width - 384) * 0.3237)
            x: body.wide ? body.width - 32 - launch.width - 20 - share : 32
            y: body.height - 32 - height
            columns: body.wide ? 1 : 2
            rowSpacing: 14
            columnSpacing: 12
            EventTile {
                objectName: "firstTile"
                width: body.wide ? tiles.share : (body.width - 64 - 12) / 2
                height: page.frame.tile
                feature: page.events[0] ?? null
                label: feature ? "Event" : "Patch 7.1"
                text: feature?.title ?? "Crossroads"
                art: feature?.image ?? "qrc:/art/crossroads.jpg"
                url: feature?.url ?? "https://na.finalfantasyxiv.com/dawntrail/patch_7_1/"
            }
            EventTile {
                objectName: "secondTile"
                width: body.wide ? tiles.share : (body.width - 64 - 12) / 2
                height: page.frame.tile
                feature: page.events[1] ?? null
                label: feature ? "Event" : "Job Guide"
                text: feature?.title ?? "Pictomancer"
                art: feature?.image ?? "qrc:/art/pictomancer.jpg"
                url: feature?.url ?? "https://na.finalfantasyxiv.com/jobguide/pictomancer/"
            }
        }
        LaunchBlock {
            id: launch
            x: body.width - 32 - width
            y: body.wide ? body.height - 32 - height : body.height - 32 - body.panels - 31 - 3 - height
        }
        LabelText {
            anchors.right: parent.right
            anchors.rightMargin: 32
            anchors.bottom: parent.bottom
            anchors.bottomMargin: 8
            text: "© SQUARE ENIX"
            size: 10
            muted: true
        }
    }
}
