use cxx_qt_build::CxxQtBuilder;

fn main() {
    println!("cargo::rerun-if-changed=ui");
    println!("cargo::rerun-if-changed=src/align.h");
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
        .cpp_file("src/host.cpp")
        // Qt's meta-object compiler reads the header.
        .cpp_file("src/paint.h")
        .cpp_file("src/paint.cpp")
        .qt_module("Quick")
        .qt_module("Qml")
        .qt_module("QuickControls2")
        .qrc("assets.qrc")
        .qrc_resources(ui)
        .build();
}
