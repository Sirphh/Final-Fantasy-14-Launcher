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
    function focusEntry(index) {
        (list.itemAt(index) as MenuEntry)?.button.forceActiveFocus(reason)
    }
    function step(from, backwards) {
        reason = Qt.TabFocusReason
        focusEntry((from + (backwards ? list.count - 1 : 1)) % list.count)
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
            focusEntry(0)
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
                MenuEntry {
                    width: rows.width
                    font.family: menu.trigger?.font.family ?? App.sans
                    chosen: menu.chosen(modelData)
                    onPicked: menu.choose(modelData)
                    onStepped: backwards => menu.step(index, backwards)
                    onDismissed: menu.close()
                }
            }
        }
    }
}
