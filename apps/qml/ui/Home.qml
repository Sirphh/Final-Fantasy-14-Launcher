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
        /// Where the panels start and end.
        readonly property real start: whole(32)
        readonly property real end: whole(width - 32)
        /// How wide an event tile is.
        readonly property real share: whole(wide ? Math.max(200, (width - 384) * 0.3237) : (end - start - 12) / 2)
        // Outlines are only sharp on whole pixels of the window.
        function whole(length) {
            return page.frame.whole(length, scale)
        }
        width: page.width / scale
        height: Math.max(room, wide ? Math.max(panels + 12 + title.implicitHeight, launch.height) + 32
            : 16 + Math.max(title.implicitHeight, launch.height + 3) + 31 + panels + 32)
        scale: page.frame.scale
        transformOrigin: Item.TopLeft

        HomeTitle {
            id: title
            factor: page.frame.title
            room: (body.wide ? launch.x : launch.x - 8) - x - 12
            x: body.whole(44)
            y: body.whole(body.wide ? (body.height - 32 - body.panels - 12 - height) / 2 : body.height - 32 - body.panels - 31 - height)
        }
        NewsPanel {
            id: news
            x: body.start
            y: body.whole(body.wide ? body.height - 32 - height : tiles.y - 16 - height)
            width: body.whole(body.wide ? tiles.x - 16 : body.end) - x
            rows: page.frame.newsRows
        }
        Grid {
            id: tiles
            x: body.wide ? body.whole(launch.x - 20 - body.share) : body.start
            y: body.whole(body.height - 32 - height)
            columns: body.wide ? 1 : 2
            rowSpacing: body.whole(14)
            columnSpacing: body.end - body.start - 2 * body.share
            EventTile {
                objectName: "firstTile"
                width: body.share
                height: body.whole(page.frame.tile)
                feature: page.events[0] ?? null
                label: feature ? "Event" : "Patch 7.1"
                text: feature?.title ?? "Crossroads"
                art: feature?.image ?? "qrc:/art/crossroads.jpg"
                url: feature?.url ?? "https://na.finalfantasyxiv.com/dawntrail/patch_7_1/"
            }
            EventTile {
                objectName: "secondTile"
                width: body.share
                height: body.whole(page.frame.tile)
                feature: page.events[1] ?? null
                label: feature ? "Event" : "Job Guide"
                text: feature?.title ?? "Pictomancer"
                art: feature?.image ?? "qrc:/art/pictomancer.jpg"
                url: feature?.url ?? "https://na.finalfantasyxiv.com/jobguide/pictomancer/"
            }
        }
        LaunchBlock {
            id: launch
            x: body.end - width
            y: body.whole(body.wide ? body.height - 32 - height : body.height - 32 - body.panels - 31 - 3 - height)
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
