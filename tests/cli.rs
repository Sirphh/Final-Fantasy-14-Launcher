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

#[test]
fn steam_bridge_reports_the_library_entry_and_holds_it_open_without_a_window() {
    use std::{io::Read, os::unix::net::UnixListener, time::Duration};

    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("entry");
    let listener = UnixListener::bind(&path).unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_ffxiv-native-launcher"))
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("DISPLAY")
        .env("STEAM_COMPAT_APP_ID", "312060")
        .arg("--steam-bridge")
        .arg(&path)
        .spawn()
        .unwrap();

    listener.set_nonblocking(true).unwrap();
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    let mut stream = loop {
        match listener.accept() {
            Ok((stream, _)) => break stream,
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                assert!(
                    std::time::Instant::now() < deadline,
                    "Steam bridge did not connect"
                );
                assert!(child.try_wait().unwrap().is_none(), "Steam bridge exited");
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(error) => panic!("could not accept the Steam bridge: {error}"),
        }
    };
    stream
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    let mut bytes = [0; 4];
    stream.read_exact(&mut bytes).unwrap();
    assert_eq!(u32::from_be_bytes(bytes), 312060);
    assert!(child.try_wait().unwrap().is_none());
    drop(stream);
    assert!(child.wait().unwrap().success());
}
