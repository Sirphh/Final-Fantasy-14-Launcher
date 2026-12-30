//! Run a real QML engine on an isolated Qt platform, with no player data.
use std::{env, fs, os::unix::fs::PermissionsExt, process::Command};

#[test]
fn offline_window() {
    scenario(
        "offline_window",
        include_str!("../tests/Scenario.qml"),
        false,
    );
}

#[test]
fn close_after_game_started() {
    scenario(
        "close_after_game_started",
        include_str!("../tests/Close.qml"),
        true,
    );
}

#[test]
fn cancel_and_retry_externally() {
    scenario(
        "cancel_and_retry_externally",
        include_str!("../tests/Recovery.qml"),
        true,
    );
}

#[test]
fn installer_and_preferences() {
    scenario(
        "installer_and_preferences",
        include_str!("../tests/Installation.qml"),
        true,
    );
}

#[test]
fn trial_setup_and_portrait_artwork() {
    scenario(
        "trial_setup_and_portrait_artwork",
        include_str!("../tests/Trial.qml"),
        true,
    );
}

#[test]
#[ignore = "contacts the public Lodestone and GitHub release services"]
fn live_public_content() {
    scenario(
        "live_public_content",
        include_str!("../tests/Public.qml"),
        true,
    );
}

fn scenario(name: &str, script: &str, saved: bool) {
    let offline = name != "live_public_content";
    if env::var_os("AETHERGATE_TEST_CHILD").is_some() {
        cxx_qt::init_crate!(aethergate_qml);
        let root = script.replace(
            "@ROOT@",
            &serde_json::to_string(&env::var("HOME").unwrap()).unwrap(),
        );
        // Exit the isolated harness on the same thread that initialized Qt.
        std::process::exit(super::bridge::ffi::run(
            offline,
            false,
            &root.as_str().into(),
        ));
    }
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path();
    let companion = if name == "offline_window" && cfg!(target_arch = "x86_64") {
        let publish = home.join("Publish");
        fs::create_dir(&publish).unwrap();
        fs::write(publish.join("XIVLauncher.Core.dll"), []).unwrap();
        fs::write(publish.join("XIVLauncher.Core.runtimeconfig.json"), b"{}").unwrap();
        publish.join("XIVLauncher.Core")
    } else {
        home.join("xivlauncher-core-aethergate")
    };
    fs::write(&companion, include_str!("../tests/companion.sh")).unwrap();
    fs::set_permissions(&companion, fs::Permissions::from_mode(0o700)).unwrap();
    let external = home.join("xivlauncher-core");
    fs::write(
        &external,
        "#!/bin/sh\n[ \"$#\" = 0 ] && printf ok > \"$HOME/handoff\"\n",
    )
    .unwrap();
    fs::set_permissions(&external, fs::Permissions::from_mode(0o700)).unwrap();
    let dir = home.join("ffxiv-native-launcher");
    fs::create_dir_all(dir.join("news")).unwrap();
    if offline {
        fs::write(
            dir.join("news/headlines.json"),
            r#"{"news":[{"id":"1111111111111111111111111111111111111111","title":"Offline headline"}]}"#,
        )
        .unwrap();
    } else {
        // The Unix Lodestone client uses curl. Keep game launchers off PATH.
        let curl = env::split_paths(&env::var_os("PATH").unwrap())
            .map(|path| path.join("curl"))
            .find(|path| path.is_file())
            .expect("live_public_content requires curl");
        std::os::unix::fs::symlink(curl.canonicalize().unwrap(), home.join("curl")).unwrap();
    }
    if saved {
        fs::write(
            dir.join("config.toml"),
            r#"edition = "Windows"
native_backend = true
integrated_login = true
close_on_game_start = true
[characters]
saved = [42]
show_on_home = true
"#,
        )
        .unwrap();
        fs::create_dir_all(dir.join("characters/v1")).unwrap();
        fs::write(
            dir.join("characters/v1/42.json"),
            include_bytes!("../tests/profile.json"),
        )
        .unwrap();
    }
    fs::write(
        home.join("art.png"),
        include_bytes!("../../../assets/crystal.png"),
    )
    .unwrap();
    if name == "installer_and_preferences" {
        fs::create_dir_all(home.join("Client files/game")).unwrap();
        fs::write(home.join("Client files/game/ffxivgame.ver"), "2026.01.02").unwrap();
        fs::write(home.join("Client files/ffxivsetup.exe"), b"MZ").unwrap();
        fs::create_dir(home.join("Wine prefix")).unwrap();
        let runner = home.join("wine runner");
        fs::write(
            &runner,
            r#"#!/bin/sh
set -eu
[ "$#" = 1 ]
[ "$1" = "$HOME/Client files/ffxivsetup.exe" ]
[ "$PWD" = "$HOME/Client files" ]
[ "$WINEPREFIX" = "$HOME/Wine prefix" ]
printf ok > "$HOME/installer"
"#,
        )
        .unwrap();
        fs::set_permissions(runner, fs::Permissions::from_mode(0o700)).unwrap();
    }
    let mut child = Command::new(env::current_exe().unwrap());
    if env::var_os("AETHERGATE_TEST_PLATFORM").is_none() {
        child.env("QT_QUICK_BACKEND", "software");
    }
    let output = child
        .args([
            "--exact",
            &format!("ui_test::{name}"),
            "--nocapture",
            "--include-ignored",
        ])
        .env("AETHERGATE_TEST_CHILD", "1")
        .env("AETHERGATE_TEST_CASE", name)
        .env("HOME", home)
        .env("PATH", home)
        .env("XDG_CONFIG_HOME", home)
        .env("XDG_CACHE_HOME", home)
        .env("XDG_DATA_HOME", home)
        .env(
            "QT_QPA_PLATFORM",
            env::var("AETHERGATE_TEST_PLATFORM").unwrap_or_else(|_| "offscreen".into()),
        )
        .env("QT_FORCE_STDERR_LOGGING", "1")
        .env_remove("QT_QPA_PLATFORMTHEME")
        .env_remove("QT_STYLE_OVERRIDE")
        .env_remove("WINEPREFIX")
        .env_remove("APPDIR")
        .env_remove("APPIMAGE")
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    eprintln!("{stderr}");
    if let Some(path) = env::var_os("AETHERGATE_TEST_SHOTS") {
        fs::create_dir_all(&path).unwrap();
        for file in fs::read_dir(home).unwrap().flatten() {
            if file.file_name() != "art.png" && file.path().extension().is_some_and(|e| e == "png")
            {
                fs::copy(
                    file.path(),
                    std::path::Path::new(&path).join(file.file_name()),
                )
                .unwrap();
            }
        }
    }
    assert!(
        output.status.success()
            && stderr.contains("scenario passed")
            && !stderr.contains("qrc:/ui/")
    );
    if name == "cancel_and_retry_externally" {
        assert_eq!(fs::read(home.join("handoff")).unwrap(), b"ok");
    }
    let settings = fs::read_to_string(home.join("ffxiv-native-launcher/config.toml")).unwrap();
    if name == "installer_and_preferences" {
        assert_eq!(fs::read(home.join("installer")).unwrap(), b"ok");
        assert!(settings.contains("theme = \"Amethyst\""));
        assert!(settings.contains("art.png") && !settings.contains("bad.png"));
    } else {
        assert!(settings.contains("integrated_login = true"));
    }
    if name == "offline_window" && cfg!(target_arch = "x86_64") {
        assert!(settings.contains("/ffxiv-native-launcher/companions/xlcore-"));
    }
    assert!(!settings.contains("fixture") && !settings.contains("123456"));
}
