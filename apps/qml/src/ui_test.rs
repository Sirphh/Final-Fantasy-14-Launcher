//! Run a real QML engine on an isolated Qt platform, with no player data.
use aethergate_core::interface::SWITCHED;
use std::{
    env, fs,
    io::{BufRead, BufReader, ErrorKind},
    os::unix::{fs::PermissionsExt, process::CommandExt},
    path::Path,
    process::{Child, Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    time::UNIX_EPOCH,
};

unsafe extern "C" {
    /// Stands in for the desktop portal as soon as Qt has started. See tests/portal.cpp.
    safe fn aethergate_test_portal();
}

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

/// The companion can't remove an account, so the launcher has to remember to ask.
#[test]
fn close_while_signing_out() {
    scenario(
        "close_while_signing_out",
        include_str!("../tests/SignOut.qml"),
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
fn steam_setup_and_news_recovery() {
    scenario(
        "steam_setup_and_news_recovery",
        include_str!("../tests/Steam.qml"),
        true,
    );
}

#[test]
fn sign_out_and_switch() {
    scenario(
        "sign_out_and_switch",
        include_str!("../tests/Account.qml"),
        true,
    );
}

#[test]
fn every_page_at_every_size() {
    scenario(
        "every_page_at_every_size",
        include_str!("../tests/Pages.qml"),
        true,
    );
}

#[test]
fn pages_on_a_scaled_display() {
    scenario(
        "pages_on_a_scaled_display",
        &include_str!("../tests/Pages.qml").replace("[100, 70]", "[85]"),
        true,
    );
}

#[test]
fn resized_pages() {
    scenario("resized_pages", include_str!("../tests/Resize.qml"), true);
}

#[test]
fn controls_and_menus() {
    scenario(
        "controls_and_menus",
        include_str!("../tests/Controls.qml"),
        true,
    );
}

/// Only the portal may answer for a file chooser.
#[test]
fn file_chooser() {
    scenario("file_chooser", include_str!("../tests/Chooser.qml"), true);
}

#[test]
fn layout_drafts() {
    scenario("layout_drafts", include_str!("../tests/Drafts.qml"), true);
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
    let live = name == "live_public_content";
    let steam = name == "steam_setup_and_news_recovery";
    // These scenarios need Worlds, which are never saved.
    let content = matches!(
        name,
        "every_page_at_every_size"
            | "pages_on_a_scaled_display"
            | "controls_and_menus"
            | "resized_pages"
    );
    let offline = !live && !steam && !content;
    if env::var_os("AETHERGATE_TEST_CHILD").is_some() {
        cxx_qt::init_crate!(aethergate_qml);
        if name == "file_chooser" {
            aethergate_test_portal();
        }
        if steam || content {
            public_services(steam);
        }
        let root = script
            .replace("@TOOLS@", include_str!("../tests/tools.js"))
            .replace(
                "@ROOT@",
                &serde_json::to_string(&env::var("HOME").unwrap()).unwrap(),
            );
        // Exit the isolated harness on the same thread that initialized Qt.
        std::process::exit(super::bridge::ffi::run(
            offline,
            name == "layout_drafts",
            &root.as_str().into(),
        ));
    }
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path();
    let bus = home.join("bus");
    let _bus = if name == "file_chooser" {
        let Some(running) = Bus::start(&bus) else {
            eprintln!("Skipped: this test needs dbus-daemon.");
            return;
        };
        Some(running)
    } else {
        None
    };
    let companion = if name == "offline_window" && cfg!(target_arch = "x86_64") {
        let publish = home.join("Publish");
        fs::create_dir(&publish).unwrap();
        fs::write(publish.join("libskeychain.so"), []).unwrap();
        fs::write(publish.join("libsteam_api64.so"), []).unwrap();
        publish.join("XIVLauncher.Core")
    } else {
        home.join("xivlauncher-core-aethergate")
    };
    fs::write(
        &companion,
        include_str!("../../../crates/aethergate-core/tests/companion.sh"),
    )
    .unwrap();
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
    if steam {
        steam_fixture(home, &dir);
    } else if content {
        fs::write(dir.join("news/patches.html"), PATCH_NOTES).unwrap();
    } else if offline {
        fs::write(
            dir.join("news/headlines.json"),
            r#"{"news":[{"id":"1111111111111111111111111111111111111111","title":"Offline headline"}]}"#,
        )
        .unwrap();
    }
    if saved && !steam {
        let more = if content {
            // The name of this World ends within a pixel, so rounding shows in the layout.
            "automatic_update_checks = false\npinned_world = \"Gilgamesh\"\n"
        } else {
            ""
        };
        fs::write(
            dir.join("config.toml"),
            format!(
                r#"edition = "Windows"
native_backend = true
integrated_login = true
close_on_game_start = true
{more}[characters]
saved = [42]
show_on_home = true
"#
            ),
        )
        .unwrap();
        fs::create_dir_all(dir.join("characters/v1")).unwrap();
        // A profile that was just saved is not asked for again.
        let mut profile: serde_json::Value =
            serde_json::from_slice(include_bytes!("../tests/profile.json")).unwrap();
        profile["updated"] = UNIX_EPOCH.elapsed().unwrap().as_secs().into();
        fs::write(dir.join("characters/v1/42.json"), profile.to_string()).unwrap();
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
    let switches = name == "sign_out_and_switch";
    if switches {
        // An installation has the standard interface beside this one.
        let bin = home.join("bin");
        fs::create_dir(&bin).unwrap();
        fs::write(bin.join("ffxiv-native-launcher"), []).unwrap();
        child.arg0(bin.join("aethergate-qml"));
        let config = dir.join("config.toml");
        let saved = fs::read_to_string(&config).unwrap();
        fs::write(
            config,
            format!("interface = \"Qt\"\nfuture_setting = 7\n{saved}")
                .replace("close_on_game_start = true", "close_on_game_start = false"),
        )
        .unwrap();
    }
    if !live {
        // Nothing listens there. Only the ignored scenario may reach the internet.
        child.env("HTTPS_PROXY", "http://127.0.0.1:9");
    }
    if env::var_os("AETHERGATE_TEST_PLATFORM").is_none() {
        child.env("QT_QUICK_BACKEND", "software");
    }
    if name == "pages_on_a_scaled_display" {
        child.env("QT_SCALE_FACTOR", "1.25");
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
        // Nothing may open on the desktop of whoever runs this.
        .env(
            "DBUS_SESSION_BUS_ADDRESS",
            format!("unix:path={}", bus.display()),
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
                fs::copy(file.path(), Path::new(&path).join(file.file_name())).unwrap();
            }
        }
    }
    let status = if switches { SWITCHED.into() } else { 0 };
    assert!(
        output.status.code() == Some(status)
            && stderr.contains("scenario passed")
            && !stderr.contains("qrc:/ui/")
    );
    // Qt keeps its compiled pages here.
    let pages = fs::metadata(home.join("aethergate")).unwrap();
    assert_eq!(pages.permissions().mode() & 0o777, 0o700);
    if name == "cancel_and_retry_externally" {
        assert_eq!(fs::read(home.join("handoff")).unwrap(), b"ok");
    }
    let settings = fs::read_to_string(home.join("ffxiv-native-launcher/config.toml")).unwrap();
    if name == "installer_and_preferences" {
        assert_eq!(fs::read(home.join("installer")).unwrap(), b"ok");
        assert!(settings.contains("theme = \"OledBlack\""));
        assert!(settings.contains("art.png") && !settings.contains("bad.png"));
    } else if steam {
        assert!(settings.contains("steam_trial = true"));
        assert!(!settings.contains("integrated_login = true"));
    } else {
        assert!(settings.contains("integrated_login = true"));
    }
    if switches {
        assert!(home.join("asked").exists() && home.join("signed-out").exists());
        assert!(!settings.contains("interface =") && !settings.contains("ask_for_account"));
        assert!(settings.contains("future_setting = 7"));
    }
    if name == "offline_window" && cfg!(target_arch = "x86_64") {
        assert!(settings.contains("/ffxiv-native-launcher/companions/xlcore-"));
    }
    assert!(!settings.contains("fixture") && !settings.contains("123456"));
}

/// A session bus of its own.
struct Bus(Child);

impl Bus {
    fn start(path: &Path) -> Option<Self> {
        let child = Command::new("dbus-daemon")
            .args(["--session", "--nofork", "--nopidfile", "--print-address"])
            .arg(format!("--address=unix:path={}", path.display()))
            .stdout(Stdio::piped())
            .spawn();
        let mut bus = match child {
            Ok(child) => Self(child),
            Err(error) if error.kind() == ErrorKind::NotFound && env::var_os("CI").is_none() => {
                return None;
            }
            Err(error) => panic!("dbus-daemon: {error}"),
        };
        // It prints this once it accepts connections.
        let mut address = String::new();
        BufReader::new(bus.0.stdout.take().unwrap())
            .read_line(&mut address)
            .unwrap();
        assert!(address.starts_with("unix:"));
        Some(bus)
    }
}

impl Drop for Bus {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

const PATCH_NOTES: &str = r#"<ul><li class="major_patch"><a href="/lodestone/topics/detail/0000000000000000000000000000000000000000/">Patch 7.5 Notes</a></li></ul>"#;

/// Answers for public requests: headlines and, except for Steam, the World status and
/// patch notes, of which one picture is missing. Steam's
/// first request for headlines fails, and so does every other request.
fn public_services(steam: bool) {
    let fails = AtomicBool::new(steam);
    aethergate_core::stand_in(move |url| {
        let answer: &[u8] = if url.starts_with("https://frontier.ffxiv.com/news/headline.json") {
            if fails.swap(false, Ordering::Relaxed) {
                return None;
            }
            if steam {
                br#"{"news":[{"id":"1111111111111111111111111111111111111111","title":"Recovered headline"}]}"#
            } else {
                include_bytes!("../tests/headlines.json")
            }
        } else if !steam && url.ends_with("/lodestone/worldstatus/") {
            include_bytes!("../tests/worlds.html")
        } else if !steam && url.contains("/lodestone/topics/detail/") {
            include_bytes!(
                "../../../crates/aethergate-core/tests/fixtures/lodestone/patch_notes.html"
            )
        } else if !steam && url.contains("/t/0000_0.png") {
            include_bytes!("../../../assets/crystal.png")
        } else {
            return None;
        };
        Some(answer.to_vec())
    });
}

/// The free trial is installed while the full game is selected, and XLM lacks hook support.
fn steam_fixture(home: &Path, config: &Path) {
    let steam = home.join("steam");
    fs::write(&steam, "#!/bin/sh\n").unwrap();
    fs::set_permissions(steam, fs::Permissions::from_mode(0o700)).unwrap();
    let root = home.join(".steam/root");
    let library = root.join("steamapps");
    let game = library.join("common/FINAL FANTASY XIV - Free Trial/game");
    let xlm = root.join("compatibilitytools.d/XLM");
    for path in [&game, &xlm, &config.join("news")] {
        fs::create_dir_all(path).unwrap();
    }
    fs::write(game.join("ffxiv_dx11.exe"), b"MZ").unwrap();
    fs::write(
        library.join("libraryfolders.vdf"),
        r#""libraryfolders" { }"#,
    )
    .unwrap();
    fs::write(
        library.join("appmanifest_312060.acf"),
        r#""AppState" { "appid" "312060" "installdir" "FINAL FANTASY XIV - Free Trial" }"#,
    )
    .unwrap();
    for file in ["xlm", "xlm.sh"] {
        fs::write(xlm.join(file), "# No pre-launch hooks").unwrap();
    }
    fs::write(config.join("news/patches.html"), PATCH_NOTES).unwrap();
    fs::write(
        config.join("config.toml"),
        "edition = \"Steam\"\nautomatic_update_checks = false\n",
    )
    .unwrap();
}
