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
    let help = String::from_utf8(out.stdout).unwrap();
    assert!(help.contains("--offline"));
    assert!(help.contains("--layout-drafts"));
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

#[test]
fn quick_launch_with_integrated_gui_preference_keeps_external_handoff() {
    use std::{fs, os::unix::fs::PermissionsExt};

    let temp = tempfile::tempdir().unwrap();
    let config = temp.path().join("ffxiv-native-launcher");
    fs::create_dir(&config).unwrap();
    fs::write(
        config.join("config.toml"),
        "edition = 'Windows'\nnative_backend = true\nintegrated_login = true\n",
    )
    .unwrap();
    let runner = temp.path().join("xivlauncher-core");
    fs::write(
        &runner,
        "#!/bin/sh\n[ \"$#\" -eq 0 ] && printf 'external handoff'\n",
    )
    .unwrap();
    fs::set_permissions(runner, fs::Permissions::from_mode(0o700)).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_ffxiv-native-launcher"))
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("DISPLAY")
        .env("XDG_CONFIG_HOME", temp.path())
        .env("PATH", temp.path())
        .arg("--launch")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(out.stdout, b"external handoff");
}
