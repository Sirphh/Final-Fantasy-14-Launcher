// Link the dependencies of the CXX-Qt resource initializer in this test executable.
use cxx_qt_lib as _;
use std::process::Command;

fn launcher() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_aethergate-qml"));
    command
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("WAYLAND_SOCKET")
        .env_remove("QT_QPA_PLATFORM");
    command
}

#[test]
fn cli_never_needs_a_window() {
    let help = launcher().arg("--help").output().unwrap();
    assert!(help.status.success());
    assert!(String::from_utf8_lossy(&help.stdout).contains("--launch"));
    let version = launcher().arg("--version").output().unwrap();
    assert!(String::from_utf8_lossy(&version.stdout).contains(env!("CARGO_PKG_VERSION")));
    for args in [
        ["--offline", "--launch"],
        ["--offline", "--offline"],
        ["--offline", "--supervised"],
        ["--unsupported", "--help"],
    ] {
        assert_eq!(
            launcher().args(args).output().unwrap().status.code(),
            Some(2)
        );
    }
    let supervised = launcher()
        .args(["--supervised", "--offline"])
        .output()
        .unwrap();
    assert_eq!(supervised.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&supervised.stderr).contains("No graphical session"));
}

#[cfg(unix)]
#[test]
fn quick_launch_uses_the_saved_steam_entry_and_reports_failures() {
    use std::{fs, os::unix::fs::PermissionsExt};
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let config = root.join("ffxiv-native-launcher");
    fs::create_dir(&config).unwrap();
    let script = root.join("custom steam");
    fs::write(
        &script,
        r#"#!/bin/sh
[ "$#" = 2 ] && [ "$1" = -applaunch ] || exit 1
printf '%s' "$2"
[ "$2" != 312060 ] || exit 7
"#,
    )
    .unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o700)).unwrap();
    for (trial, app_id) in [(false, "39210"), (true, "312060")] {
        fs::write(config.join("config.toml"),format!("steam_trial = {trial}\nsteam_command = '{}'\nnative_backend = true\nintegrated_login = true\n",script.display())).unwrap();
        let out = launcher()
            .env("HOME", root)
            .env("XDG_CONFIG_HOME", root)
            .env("PATH", root)
            .arg("--launch")
            .output()
            .unwrap();
        assert_eq!(out.stdout, app_id.as_bytes());
        assert_eq!(out.status.success(), !trial);
        if trial {
            assert!(String::from_utf8_lossy(&out.stderr).contains('7'));
        }
    }
}

#[cfg(unix)]
#[test]
fn steam_bridge_uses_the_private_socket_without_qt() {
    use std::{
        io::Read,
        os::unix::net::UnixListener,
        time::{Duration, Instant},
    };
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("bridge");
    let listener = UnixListener::bind(&path).unwrap();
    listener.set_nonblocking(true).unwrap();
    let mut child = launcher()
        .env("STEAM_COMPAT_APP_ID", "39210")
        .arg("--steam-bridge")
        .arg(&path)
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut stream = loop {
        match listener.accept() {
            Ok((s, _)) => break s,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock && Instant::now() < deadline => {
                assert!(child.try_wait().unwrap().is_none());
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(e) => panic!("Steam bridge: {e}"),
        }
    };
    stream
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    let mut id = [0; 4];
    stream.read_exact(&mut id).unwrap();
    assert_eq!(u32::from_be_bytes(id), 39210);
    assert!(child.try_wait().unwrap().is_none());
    drop(stream);
    assert!(child.wait().unwrap().success());
}
