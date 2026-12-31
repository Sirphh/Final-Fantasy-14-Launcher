import QtQuick

// The three places that manage the game. Integrity Check has no page of its own
// and runs on Manage Game.
QtObject {
    readonly property var all: [
        { label: "Manage Game", page: "Manage", icon: "M21 7v12a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l3 4h8zM3 10h18" },
        { label: "Integrity Check", page: "Manage", check: true, icon: "M12 2l8 3v6c0 5-4 9-8 11-4-2-8-6-8-11V5zM8 11l3 3 5-5" },
        { label: "Game Settings", page: "GameSettings", icon: "M3 6h5m4 0h9M3 12h10m4 0h4M3 18h3m4 0h11M8 4h4v4H8zM13 10h4v4h-4zM6 16h4v4H6z" }
    ]
    function open(link) {
        App.go(link.page)
        if (link.check)
            App.send("setup.check")
    }
}
