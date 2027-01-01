pragma ComponentBehavior: Bound
import QtQuick

ContentPanel {
    title: "Home artwork"
    OptionGrid {
        Repeater {
            model: [""].concat(App.pictures.map(picture => picture.name))
            Choice {
                required property string modelData
                objectName: "artwork" + modelData
                text: modelData ? App.picture(modelData).title : "Theme default"
                selected: (App.cfg.artwork ?? "") === modelData
                onClicked: App.send("artwork", modelData)
            }
        }
    }
    Preference { visible: !App.cfg.art; key: "rotate"; label: "Rotate every 30 seconds" }
    Line { }
    PathRow { enabled: App.canEdit; field: "art"; title: "Custom artwork"; hint: "Choose a local PNG or JPEG" }
    SetupText { visible: !!App.cfg.art; text: "Custom artwork overrides the built-in selection and pauses rotation." }
    SetupText { visible: !!App.cfg.artError; text: "Showing built-in artwork. " + App.cfg.artError; color: App.theme.alert }
}
