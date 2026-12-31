pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts

// Chooses how to play, on the first start or again from Settings. It edits a
// draft, and only its last step saves.
Rectangle {
    id: wizard
    readonly property var draft: App.setup.wizard ?? ({})
    readonly property var request: draft.approval ?? null
    readonly property bool account: draft.step === "Account"
    readonly property bool review: draft.step === "Review"
    readonly property bool last: !App.linux || review
    readonly property bool working: App.setup.busy || !!draft.validating
    readonly property bool ready: !working && !draft.scanning && !!draft.accountConfirmed
        && (!request || !App.blocked && !request.error) && (!last || !draft.waiting)
    readonly property string section: request ? "Approval" : draft.step ?? ""
    readonly property string progress: draft.installing ? "Installing companion components…"
        : draft.saving ? "Saving the reviewed settings…"
        : draft.validating ? "Checking the selected path…"
        : draft.waiting ? "Waiting for the external launcher to finish…"
        : request && App.state.busy ? "Close the game before you install the components." : ""
    color: App.theme.canvas
    onSectionChanged: (page.contentItem as Flickable).contentY = 0

    Rectangle {
        id: bar
        width: parent.width
        height: 64
        color: App.theme.surface
        DragArea { anchors.fill: parent }
        Image {
            id: crystal
            x: 20
            anchors.verticalCenter: parent.verticalCenter
            width: 45
            height: 45
            source: "qrc:/art/crystal.png"
            fillMode: Image.PreserveAspectFit
            mipmap: true
        }
        Column {
            id: brand
            anchors.left: crystal.right
            anchors.leftMargin: 8
            anchors.verticalCenter: parent.verticalCenter
            LabelText { text: "Aethergate"; size: 25; line: 27; font.family: App.serif }
            LabelText { text: "Unofficial FFXIV launcher"; size: 11; muted: true }
        }
        LabelText {
            anchors.left: brand.right
            anchors.leftMargin: 12
            anchors.verticalCenter: parent.verticalCenter
            text: "Setup wizard"
            muted: true
        }
        WindowButtons { anchors.right: parent.right; anchors.rightMargin: 20; anchors.verticalCenter: parent.verticalCenter }
        Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: App.hair; color: App.theme.rule }
    }

    PageScroll {
        id: page
        y: bar.height
        width: parent.width
        height: foot.y - y
        contentHeight: steps.height + 40
        ColumnLayout {
            id: steps
            x: (page.availableWidth - width) / 2
            y: 20
            width: Math.min(880, page.availableWidth) - 40
            height: implicitHeight
            spacing: 12
            Cap {
                visible: App.linux
                text: wizard.account ? "Account · 1 of 3" : wizard.review ? "Review · 3 of 3" : "Launcher · 2 of 3"
            }
            LabelText {
                Layout.fillWidth: true
                text: wizard.account ? "Choose your FFXIV account" : wizard.review ? "Review your launch settings" : "Choose a launcher"
                size: 30
                font.family: App.serif
                wrapMode: Text.Wrap
            }
            SetupAccount { visible: wizard.account; draft: wizard.draft }
            ContentPanel {
                visible: !wizard.account && (!!wizard.draft.scanning || !!wizard.draft.installing)
                SetupText { text: wizard.draft.installing ? "Preparing the selected companion files…" : "Looking for launchers and game files…"; size: 14 }
            }
            SetupApproval { visible: !!wizard.request; request: wizard.request ?? ({}) }
            Loader {
                Layout.fillWidth: true
                active: wizard.section === "Launcher" && !!wizard.draft.detected && !wizard.draft.installing
                visible: active
                enabled: !wizard.working
                source: "SetupLauncher.qml"
            }
            SetupReview { visible: wizard.review && !wizard.draft.scanning; draft: wizard.draft }
        }
    }

    Rectangle {
        id: foot
        y: parent.height - height
        width: parent.width
        height: controls.implicitHeight + 24
        color: App.theme.surface
        Rectangle { width: parent.width; height: App.hair; color: App.theme.rule }
        ColumnLayout {
            id: controls
            x: (parent.width - width) / 2
            y: 12
            width: Math.min(880, parent.width) - 40
            spacing: 8
            SetupText { visible: !!text; text: wizard.progress }
            SetupText {
                objectName: "wizardError"
                visible: !!text
                text: wizard.draft.error || (App.error ? App.message : "")
                color: App.theme.alert
            }
            SetupText { visible: !!text && !wizard.draft.error; text: wizard.draft.notice ?? ""; muted: false }
            RowLayout {
                spacing: 8
                ActionButton {
                    objectName: "dismissSetup"
                    visible: !App.setup.busy
                    text: wizard.request ? "Cancel install" : wizard.draft.firstRun ? "Skip setup" : "Close wizard"
                    onClicked: App.send("setup.dismiss")
                }
                Item { Layout.fillWidth: true }
                ActionButton {
                    objectName: "backSetup"
                    visible: !wizard.account && !wizard.request && !wizard.working
                    text: "Back"
                    onClicked: App.send("setup.back")
                }
                ActionButton {
                    objectName: "nextSetup"
                    primary: wizard.ready
                    size: wizard.ready ? 15 : 13
                    implicitHeight: 44
                    horizontalPadding: 17
                    enabled: wizard.ready
                    text: wizard.request ? "Install components" : wizard.draft.saving ? "Saving…"
                        : wizard.draft.needsSettings ? "Save and open Game Settings"
                        : !wizard.last ? (wizard.account ? "Continue" : "Review settings")
                        : wizard.draft.unchanged ? "Done" : wizard.draft.existing ? "Apply launch changes" : "Save and finish"
                    onClicked: App.send(wizard.request ? "setup.install" : wizard.last ? "setup.save" : "setup.next")
                }
            }
        }
    }
}
