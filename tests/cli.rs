#![cfg(feature = "gui")]
use std::process::Command;

#[test]
fn help_works_without_a_display_or_network() {
    let out = Command::new(env!("CARGO_BIN_EXE_ffxiv-native-launcher"))
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("DISPLAY")
        .arg("--help")
        .output()
        .unwrap();
    assert!(out.status.success());
    assert!(String::from_utf8(out.stdout).unwrap().contains("--offline"));
}

#[test]
fn invalid_flag_does_not_open_a_window() {
    let out = Command::new(env!("CARGO_BIN_EXE_ffxiv-native-launcher"))
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("DISPLAY")
        .arg("--made-up")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
}
