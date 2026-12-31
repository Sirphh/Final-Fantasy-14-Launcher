use cxx_qt_build::CxxQtBuilder;

fn main() {
    println!("cargo::rerun-if-changed=ui");
    println!("cargo::rerun-if-changed=src/align.h");
    println!("cargo::rerun-if-changed=src/chooser.h");
    println!("cargo::rerun-if-changed=src/host.h");
    println!("cargo::rerun-if-changed=src/paint.h");
    let mut ui: Vec<_> = std::fs::read_dir("ui")
        .unwrap()
        .map(|entry| format!("ui/{}", entry.unwrap().file_name().to_string_lossy()))
        .filter(|file| file.ends_with(".qml") || file == "ui/qmldir")
        .collect();
    ui.sort();
    CxxQtBuilder::new()
        .file("src/bridge.rs")
        .cpp_file("src/align.cpp")
        .cpp_file("src/chooser.cpp")
        .cpp_file("src/host.cpp")
        .cpp_file("src/paint.cpp")
        // Qt's meta-object compiler reads these headers.
        .cpp_file("src/chooser.h")
        .cpp_file("src/paint.h")
        // Only the tests refer to this, so the launcher is linked without it.
        .cpp_file("tests/portal.cpp")
        .qt_module("DBus")
        .qt_module("Quick")
        .qt_module("Qml")
        .qt_module("QuickControls2")
        .qrc("assets.qrc")
        .qrc_resources(ui)
        .build();
    // cxx-qt names the Qt libraries in a random order. The last mention of each one counts,
    // so this order makes builds of the same source identical.
    for library in ["DBus", "QuickControls2", "Quick", "Qml", "Gui", "Core"] {
        println!("cargo::rustc-link-lib=Qt6{library}");
    }
}
