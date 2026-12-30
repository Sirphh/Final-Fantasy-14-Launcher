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
    assert!(help.contains("--interface"));
}

/// The Qt interface is a stub. Without a display, the standard one only prints a message.
#[cfg(unix)]
#[test]
fn opens_the_saved_interface_and_falls_back_to_the_standard_one() {
    use std::{fs, os::unix::fs::PermissionsExt};

    let temp = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let root = temp.path();
    let program = env!("CARGO_BIN_EXE_ffxiv-native-launcher");
    let launcher = root.join("ffxiv-native-launcher");
    if fs::hard_link(program, &launcher).is_err() {
        fs::copy(program, &launcher).unwrap();
    }
    let config = root.join("config/ffxiv-native-launcher");
    fs::create_dir_all(&config).unwrap();
    let qt = root.join("aethergate-qml");
    let log = root.join("started");
    let run = |saved: &str, args: &[&str]| {
        fs::write(config.join("config.toml"), saved).unwrap();
        let _ = fs::remove_file(&log);
        let out = Command::new(&launcher)
            .env_remove("WAYLAND_DISPLAY")
            .env_remove("DISPLAY")
            .env_remove("APPDIR")
            .env("XDG_CONFIG_HOME", root.join("config"))
            .args(args)
            .output()
            .unwrap();
        let stderr = String::from_utf8(out.stderr).unwrap();
        let standard = stderr.contains("No graphical session");
        assert_eq!(out.status.code(), Some(standard.into()), "{stderr}");
        (standard, fs::read_to_string(&log).ok(), stderr)
    };
    const QT: &str = "interface = \"Qt\"\n";

    let (standard, started, stderr) = run(QT, &["--offline"]);
    assert!(standard && started.is_none() && !stderr.contains("aethergate-qml"));
    for (status, returns, failed) in [(0, false, false), (75, true, false), (3, true, true)] {
        fs::write(
            &qt,
            format!(
                "#!/bin/sh\nprintf '%s ' \"$@\" > '{}'\nexit {status}\n",
                log.display()
            ),
        )
        .unwrap();
        fs::set_permissions(&qt, fs::Permissions::from_mode(0o700)).unwrap();
        let (standard, started, stderr) = run(QT, &["--offline", "--layout-drafts"]);
        assert_eq!(standard, returns);
        assert_eq!(
            started.as_deref(),
            Some("--supervised --offline --layout-drafts ")
        );
        assert_eq!(stderr.contains("aethergate-qml stopped"), failed);
    }
    let (standard, started, _) = run("", &[]);
    assert!(standard && started.is_none());
    let (standard, started, _) = run(QT, &["--interface", "standard"]);
    assert!(standard && started.is_none());
    let (_, started, _) = run("", &["--interface", "qt"]);
    assert_eq!(started.as_deref(), Some("--supervised "));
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

#[cfg(unix)]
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

#[cfg(unix)]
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

#[cfg(windows)]
#[test]
fn windows_quick_launch_waits_for_the_selected_launcher() {
    use aethergate_core::{Edition, LauncherConfig};
    use std::fs;
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    let config = root.join("ffxiv-native-launcher");
    let game = root.join("Games & Apps");
    fs::create_dir(&config).unwrap();
    fs::create_dir(&game).unwrap();
    let boot = game.join("ffxivboot.exe");
    let steam = game.join("steam.exe");
    let source = root.join("runner.rs");
    fs::write(
        &source,
        r#"
        fn main() {
            let args: Vec<_> = std::env::args().skip(1).collect();
            if args.is_empty() {
                std::fs::write("boot-started", b"ok").unwrap();
            } else {
                assert_eq!(args, ["-applaunch", "312060"]);
                std::process::exit(7);
            }
        }
    "#,
    )
    .unwrap();
    assert!(
        Command::new("rustc")
            .arg(source)
            .arg("-o")
            .arg(&boot)
            .status()
            .unwrap()
            .success()
    );
    fs::copy(&boot, &steam).unwrap();
    let launch = |edition| {
        let cfg = LauncherConfig {
            edition,
            official_launcher: Some(boot.clone()),
            steam_command: steam.clone(),
            steam_trial: true,
            ..Default::default()
        };
        fs::write(config.join("config.toml"), toml::to_string(&cfg).unwrap()).unwrap();
        Command::new(env!("CARGO_BIN_EXE_ffxiv-native-launcher"))
            .env("APPDATA", root)
            .current_dir(root)
            .arg("--launch")
            .output()
            .unwrap()
    };
    let result = launch(Edition::Windows);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(fs::read(game.join("boot-started")).unwrap(), b"ok");
    let failed = launch(Edition::Steam);
    assert!(!failed.status.success());
    assert!(String::from_utf8_lossy(&failed.stderr).contains('7'));
}
