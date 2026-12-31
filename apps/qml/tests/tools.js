    // Shared by the scenarios. The runner copies this into their window.
    property bool capturing: false
    /// The first visible item with this name.
    function find(name, item = shell) {
        if (!item.visible) return null
        if (item.objectName === name) return item
        for (const child of Array.from(item.children)) {
            const match = find(name, child)
            if (match) return match
        }
        return null
    }
    /// The first visible button with this label.
    function button(label, item = shell) {
        if (!item.visible) return null
        if (item.text === label && typeof item.clicked === "function") return item
        for (const child of Array.from(item.children)) {
            const match = button(label, child)
            if (match) return match
        }
        return null
    }
    function shows(text, item = shell) {
        if (!item.visible) return false
        if (typeof item.text === "string" && item.text.includes(text)) return true
        return Array.from(item.children).some(child => shows(text, child))
    }
    /// Texts that a card, a page or the window cuts off at the side.
    function cut(item = shell, left = 0, right = shell.width) {
        if (!item.visible || !item.opacity) return []
        const start = item.mapToItem(shell, 0, 0).x
        const end = item.mapToItem(shell, item.width, 0).x
        const found = []
        if (item.width > 0 && typeof item.text === "string" && item.text && (start < left - 1 || end > right + 1))
            found.push(item.text + " (" + [start, end, left, right].map(Math.round) + ")")
        // Cards and pages end what is inside them.
        if (item.clip || (item.border !== undefined && item.width > 0)) {
            left = Math.max(left, start)
            right = Math.min(right, end)
        }
        return Array.from(item.children).reduce((all, child) => all.concat(cut(child, left, right)), found)
    }
    /// Texts that end with an ellipsis because they lack room.
    function shortened(item = shell) {
        if (!item.visible) return []
        return Array.from(item.children).reduce((all, child) => all.concat(shortened(child)), item.truncated ? [item.text] : [])
    }
    /// Texts that can't be read to their end. One headline is too long for Home, and
    /// other fonts can be wider.
    function lost() {
        return cut().concat(App.families.includes(App.sans) ? shortened().filter(text => !text.startsWith("A topic with")) : [])
    }
    function capture(name) {
        capturing = true
        shell.grabToImage(result => {
            result.saveToFile(@ROOT@ + "/" + name + ".png")
            capturing = false
        })
    }
