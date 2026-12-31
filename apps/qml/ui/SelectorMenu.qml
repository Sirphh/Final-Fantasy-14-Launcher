pragma ComponentBehavior: Bound
import QtQuick

// The open menu, above everything else in the window.
Item {
    id: menu
    readonly property Selector trigger: App.menu as Selector
    readonly property bool account: trigger?.account ?? false
    readonly property bool busy: App.state.busy
    readonly property var versions: [
        { label: "Steam · Full Game", game: "Steam", trial: false },
        { label: "Steam · Free Trial", game: "Steam", trial: true }
    ].concat(App.integrated ? [
        { label: "Windows · Full Game", game: "Windows", trial: false },
        { label: "Windows · Free Trial", game: "Windows", trial: true }
    ] : [{ label: "Windows Edition", game: "Windows" }])
    readonly property var accounts: [
        { label: "Steam", game: "Steam" },
        { label: "Square Enix Windows", game: "Windows" }
    ].concat(App.integrated ? [{ label: "Sign out…", line: true }] : [],
        [{ label: "Mog Station  ↗", link: "https://www.mogstation.com/", line: !App.integrated }])
    readonly property var options: !trigger ? [] : account ? accounts : versions
    // Show the focus outline only to those who use the keyboard.
    property int reason: Qt.OtherFocusReason
    visible: !!trigger

    function close() {
        const button = trigger
        App.menu = null
        button?.forceActiveFocus(reason)
    }
    function choose(option) {
        close()
        if (option.link)
            App.open(option.link)
        else if (!option.game)
            App.signOut()
        else if (!chosen(option))
            App.send("game", option.game + (option.trial === undefined ? "" : "/" + option.trial))
    }
    function chosen(option) {
        return option.game === App.cfg.edition && (option.trial ?? App.cfg.trial) === App.cfg.trial
    }
    function entry(index) {
        return list.itemAt(index) as Entry
    }
    function step(from, backwards) {
        reason = Qt.TabFocusReason
        entry((from + (backwards ? list.count - 1 : 1)) % list.count)?.button.forceActiveFocus(reason)
    }
    function place() {
        if (!trigger)
            return
        const start = trigger.mapToItem(menu, 0, 0)
        const end = trigger.mapToItem(menu, trigger.width, trigger.height)
        card.width = account ? 228 * App.frame.scale : end.x - start.x
        card.x = end.x - card.width
        card.y = trigger.above ? start.y - 4 - card.height : end.y + 4
    }
    onTriggerChanged: {
        if (!trigger)
            return
        reason = trigger.visualFocus ? Qt.TabFocusReason : Qt.OtherFocusReason
        Qt.callLater(() => {
            place()
            entry(0)?.button.forceActiveFocus(reason)
        })
    }
    onBusyChanged: App.menu = null
    onWidthChanged: App.menu = null
    onHeightChanged: App.menu = null

    // A press outside closes the menu and still reaches what is below it. On the
    // button that opened the menu it only closes.
    MouseArea {
        anchors.fill: parent
        acceptedButtons: Qt.AllButtons
        onPressed: mouse => {
            mouse.accepted = !!menu.trigger?.contains(mapToItem(menu.trigger, mouse.x, mouse.y))
            App.menu = null
        }
        onWheel: wheel => {
            wheel.accepted = false
            App.menu = null
        }
    }

    // A soft shadow.
    Repeater {
        model: 5
        Rectangle {
            required property int index
            x: card.x - 2 * index - 1
            y: card.y - 2 * index + 3
            width: card.width + 4 * index + 2
            height: card.height + 4 * index + 2
            radius: 8 + 2 * index
            color: Qt.rgba(0, 0, 0, 0.055)
        }
    }
    component Entry: Column {
        id: entry
        required property int index
        required property var modelData
        readonly property alias button: option
        readonly property bool chosen: menu.chosen(modelData)
        spacing: 4
        Rectangle {
            visible: !!entry.modelData.line
            width: parent.width
            height: App.hair
            color: App.theme.rule
        }
        PressButton {
            id: option
            width: parent.width
            text: entry.modelData.label
            padding: 9
            fill: entry.chosen ? App.theme.selected : "transparent"
            hoverFill: App.theme.hover
            Accessible.role: Accessible.MenuItem
            contentItem: Item {
                implicitHeight: label.implicitHeight
                LabelText {
                    id: label
                    width: parent.width - 16
                    text: option.text
                    size: 13
                    color: entry.modelData.link ? App.theme.link : App.theme.ink
                    elide: Text.ElideRight
                }
                LabelText {
                    visible: entry.chosen
                    anchors.right: parent.right
                    text: "✓"
                    size: 13
                    color: App.theme.link
                }
            }
            Keys.onUpPressed: menu.step(entry.index, true)
            Keys.onDownPressed: menu.step(entry.index, false)
            Keys.onTabPressed: menu.close()
            Keys.onBacktabPressed: menu.close()
            onClicked: menu.choose(entry.modelData)
        }
    }
    Card {
        id: card
        height: rows.height + 10
        onHeightChanged: menu.place()
        // Keep presses between the rows from closing the menu.
        MouseArea { anchors.fill: parent; acceptedButtons: Qt.AllButtons }
        Column {
            id: rows
            x: 5
            y: 5
            width: parent.width - 10
            spacing: 4
            Repeater {
                id: list
                model: menu.options
                Entry { width: rows.width }
            }
        }
    }
}
