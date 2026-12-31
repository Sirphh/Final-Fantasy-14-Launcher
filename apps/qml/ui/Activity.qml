import QtQuick

Sheet {
    limit: 760
    PageHeading {
        title: "Activity"
        ActionButton { text: "Back to Settings"; onClicked: App.go("Settings") }
    }
    ContentPanel {
        title: "Launch report"
        actions: ReportButton { }
        SetupText { visible: !!text; text: App.message; size: 14; color: App.error ? App.theme.alert : App.theme.ink }
        SetupText { text: "The report includes the version, package, Steam client, edition and launch stage. Credentials and raw errors stay out of it." }
    }
    ContentPanel {
        title: "Session log"
        about: "Time since launch. This history clears when Aethergate closes."
        SetupText { visible: !!text; text: App.state.history.join("\n"); muted: false }
    }
}
