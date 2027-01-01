import QtQuick

// The neutral colors of each theme, from the GPUI palette. Translucent ones begin with
// their opacity. The accent comes from the picture on screen.
QtObject {
    readonly property var colors: ({
        "Dark": {
            name: "Dark",
            canvas: "#111113",
            surface: "#18181b",
            raised: "#232327",
            hover: "#2c2c31",
            ink: "#f4f4f5",
            muted: "#bcbcc2",
            rule: "#323234",
            panel: "#e0111113",
            panelLine: "#24ffffff",
            chip: "#1affffff",
            online: "#91d6b9",
            caution: "#e8bc84",
            alert: "#ffbaa7",
            alertFill: "#3c232a",
        },
        "Light": {
            name: "Light",
            canvas: "#f0efe9",
            surface: "#f9f8f3",
            raised: "#ecece7",
            hover: "#e3ebef",
            ink: "#152639",
            muted: "#4c5d70",
            rule: "#a9afb1",
            panel: "#ebf6f5f0",
            panelLine: "#baa9afb1",
            chip: "#2a3c5a",
            online: "#27684d",
            caution: "#86543b",
            alert: "#852f27",
            alertFill: "#f7e4e0",
        },
        "OledBlack": {
            name: "OLED Black",
            canvas: "#000000",
            surface: "#000000",
            raised: "#161616",
            hover: "#272727",
            ink: "#f4f4f4",
            muted: "#b8b8be",
            rule: "#414147",
            panel: "#eb000000",
            panelLine: "#ba414147",
            chip: "#1affffff",
            online: "#91d6b9",
            caution: "#e8bc84",
            alert: "#ffbaa7",
            alertFill: "#29181d",
        },
    })
}
