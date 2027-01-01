#[cfg(unix)]
use aethergate_core::SteamClient;
use std::{
    env, fs,
    path::Path,
    process::Command,
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
};
#[cfg(unix)]
use std::{os::unix::fs::PermissionsExt, path::PathBuf};

use aethergate_core::{
    Edition, LaunchMode, LauncherConfig, Theme, build_command, config_path, interface::Interface,
};

// Each scenario gets a fresh process: no unsafe HOME/PATH changes or host launches,
// even when libtest runs in parallel.
fn isolated(name: &str, scenario: impl FnOnce(&Path)) {
    isolated_with(name, &[], scenario);
}

fn isolated_with(name: &str, variables: &[(&str, &str)], scenario: impl FnOnce(&Path)) {
    const CHILD: &str = "FFXIV_CORE_TEST_CHILD";
    if env::var(CHILD).as_deref() == Ok(name) {
        scenario(&env::current_dir().unwrap());
        return;
    }
    let root = env::temp_dir().join(format!("ffxiv-backend-{}-{name}", std::process::id()));
    fs::create_dir(&root).unwrap();
    for dir in ["bin", "home", "config"] {
        fs::create_dir(root.join(dir)).unwrap();
    }
    let mut command = Command::new(env::current_exe().unwrap());
    command.env_clear();
    #[cfg(windows)]
    command
        .env("SystemRoot", env::var_os("SystemRoot").unwrap())
        .env("APPDATA", root.join("config"))
        .env("LOCALAPPDATA", root.join("local"))
        .env("ProgramFiles(x86)", root.join("Program Files (x86)"))
        .env("ProgramFiles", root.join("Program Files"));
    let output = command
        .args(["--exact", name, "--nocapture"])
        .env(CHILD, name)
        .env("HOME", root.join("home"))
        .env("PATH", root.join("bin"))
        .env("XDG_CONFIG_HOME", root.join("config"))
        .envs(variables.iter().copied())
        .current_dir(&root)
        .output()
        .unwrap();
    fs::remove_dir_all(root).unwrap();
    assert!(
        output.status.success(),
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

/// Notes that were read once open offline, until their patch is no longer listed.
#[test]
fn patch_notes_are_saved() {
    use aethergate_core::lodestone;
    isolated("patch_notes_are_saved", |_| {
        static ANSWERS: AtomicBool = AtomicBool::new(true);
        const ID: &str = "0000000000000000000000000000000000000000";
        static LISTED: Mutex<&str> = Mutex::new(ID);
        let detail = "https://na.finalfantasyxiv.com/lodestone/topics/detail/";
        aethergate_core::stand_in(move |url| {
            if !ANSWERS.load(Ordering::Relaxed) {
                return None;
            }
            if url == lodestone::PATCHES {
                let id = LISTED.lock().unwrap();
                let link = format!("<a href='/lodestone/topics/detail/{id}/'>Patch 7.5 Notes</a>");
                return Some(format!("<li class='major_patch'>{link}</li>").into_bytes());
            }
            url.starts_with(detail)
                .then(|| include_bytes!("fixtures/lodestone/patch_notes.html").to_vec())
        });
        let listed = lodestone::promotions(false).patches;
        let url = &listed[0].url;
        let load = |offline| {
            let result = lodestone::notes::load(url, offline);
            result.map(|(notes, saved)| (notes.sections.len(), saved))
        };
        assert!(load(true).is_err());
        assert_eq!(load(false), Ok((4, false)));
        assert_eq!(load(true), Ok((4, true)));
        ANSWERS.store(false, Ordering::Relaxed);
        assert_eq!(load(false), Ok((4, true)));
        // A failed refresh forgets nothing.
        assert!(lodestone::promotions(false).cached);
        assert_eq!(load(true), Ok((4, true)));
        ANSWERS.store(true, Ordering::Relaxed);
        *LISTED.lock().unwrap() = "1111111111111111111111111111111111111111";
        assert!(!lodestone::promotions(false).cached);
        assert!(load(true).is_err());
    });
}

#[cfg(unix)]
#[test]
fn empty_and_relative_config_homes_fall_back_to_the_home_directory() {
    for value in ["", "config"] {
        isolated_with(
            "empty_and_relative_config_homes_fall_back_to_the_home_directory",
            &[("XDG_CONFIG_HOME", value)],
            |root| {
                let path = root.join("home/.config/ffxiv-native-launcher/config.toml");
                assert_eq!(config_path().unwrap(), path);
                LauncherConfig::default().save().unwrap();
                assert!(path.is_file());
                assert_eq!(fs::read_dir(root.join("config")).unwrap().count(), 0);
            },
        );
    }
}

/// Also for players whose new files are open to everyone.
#[cfg(unix)]
#[test]
fn settings_are_private_to_the_player() {
    isolated("settings_are_private_to_the_player", |root| {
        rustix::process::umask(rustix::fs::Mode::empty());
        LauncherConfig::default().save().unwrap();
        let folder = root.join("config/ffxiv-native-launcher");
        let others = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o077;
        assert_eq!(others(&folder), 0);
        for file in fs::read_dir(folder).unwrap() {
            assert_eq!(others(&file.unwrap().path()), 0);
        }
    });
}

/// Not every filesystem can sync a folder. By then the settings are already in place, and
/// reporting a failure would make each later save look like a conflict.
#[cfg(unix)]
#[test]
fn a_folder_that_cannot_be_synced_does_not_fail_a_finished_save() {
    isolated(
        "a_folder_that_cannot_be_synced_does_not_fail_a_finished_save",
        |root| {
            let folder = root.join("config/ffxiv-native-launcher");
            fs::create_dir(&folder).unwrap();
            // Files can be created and renamed here, but the folder cannot be opened.
            fs::set_permissions(&folder, fs::Permissions::from_mode(0o300)).unwrap();
            let first = LauncherConfig::default();
            let second = LauncherConfig {
                steam_trial: true,
                ..first.clone()
            };
            let saves = [first.save_setup(None), second.save_setup(Some(&first))];
            fs::set_permissions(&folder, fs::Permissions::from_mode(0o700)).unwrap();
            for save in saves {
                save.unwrap();
            }
            assert_eq!(LauncherConfig::try_load().unwrap(), second);
        },
    );
}

/// Both launchers can be open at once. A save must either build on the latest settings
/// or be refused, so no process can drop a change made by another.
#[test]
fn concurrent_processes_never_lose_each_others_settings() {
    const NAME: &str = "concurrent_processes_never_lose_each_others_settings";
    const WRITER: &str = "FFXIV_CORE_TEST_WRITER";
    const WRITERS: u32 = 4;
    const SAVES: u32 = 12;
    isolated(NAME, |_| {
        if let Ok(writer) = env::var(WRITER) {
            let first = writer.parse::<u32>().unwrap() * SAVES + 1;
            for id in first..first + SAVES {
                let id = std::num::NonZeroU32::new(id).unwrap();
                loop {
                    // Never observe a partial file, even while another process saves.
                    let original = LauncherConfig::try_load_existing().unwrap();
                    let mut next = original.clone().unwrap_or_default();
                    next.characters.add(id);
                    if next.save_setup(original.as_ref()).is_ok() {
                        break;
                    }
                }
            }
            return;
        }
        // The first save also races to create the file and its folder.
        let mut writers: Vec<_> = (0..WRITERS)
            .map(|writer| {
                Command::new(env::current_exe().unwrap())
                    .args(["--exact", NAME, "--nocapture"])
                    .env(WRITER, writer.to_string())
                    .spawn()
                    .unwrap()
            })
            .collect();
        for writer in &mut writers {
            assert!(writer.wait().unwrap().success());
        }
        let mut saved = LauncherConfig::try_load().unwrap().characters.saved;
        saved.sort();
        let ids: Vec<_> = saved.iter().map(|id| id.get()).collect();
        assert_eq!(ids, (1..=WRITERS * SAVES).collect::<Vec<_>>());
        let left: Vec<_> = fs::read_dir(config_path().unwrap().parent().unwrap())
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .filter(|name| name != "config.toml" && name != ".config.lock")
            .collect();
        assert!(left.is_empty(), "{left:?}");
    });
}

#[test]
fn pinned_world_is_optional_and_survives_setup_and_restart() {
    isolated(
        "pinned_world_is_optional_and_survives_setup_and_restart",
        |_| {
            let path = config_path().unwrap();
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, "theme = 'OledBlack'\n").unwrap();
            let mut cfg = LauncherConfig::try_load().unwrap();
            assert!(cfg.pinned_world.is_none());
            cfg.pinned_world = Some("Siren".into());
            cfg.save().unwrap();
            let original = LauncherConfig::try_load().unwrap();
            assert_eq!(original.pinned_world.as_deref(), Some("Siren"));
            cfg.steam_trial = true;
            cfg.save_setup(Some(&original)).unwrap();
            let mut saved = LauncherConfig::try_load().unwrap();
            assert_eq!(saved, cfg);
            saved.pinned_world = None;
            saved.save().unwrap();
            assert!(!fs::read_to_string(path).unwrap().contains("pinned_world"));
        },
    );
}

#[test]
fn character_selection_primary_and_home_preference_survive_restarts() {
    isolated(
        "character_selection_primary_and_home_preference_survive_restarts",
        |_| {
            let path = config_path().unwrap();
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, "theme = 'OledBlack'\n").unwrap();
            let mut config = LauncherConfig::try_load().unwrap();
            let first = std::num::NonZeroU32::MIN;
            let second = std::num::NonZeroU32::new(2).unwrap();
            assert_eq!(config.characters.current(), None);
            assert!(!config.characters.show_on_home);
            config.characters.add(first);
            config.characters.add(second);
            config.characters.add(second);
            config.characters.show_on_home = true;
            config.save().unwrap();
            let mut saved = LauncherConfig::try_load().unwrap();
            assert_eq!(saved, config);
            assert_eq!(saved.characters.saved, [first, second]);
            assert_eq!(saved.characters.primary(), Some(first));
            assert_eq!(saved.characters.current(), Some(second));
            saved.characters.selected = None;
            saved.characters.make_primary(second);
            saved.save().unwrap();
            let mut saved = LauncherConfig::try_load().unwrap();
            assert_eq!(saved.characters.primary(), Some(second));
            assert_eq!(saved.characters.current(), Some(first));
            saved.characters.remove(first);
            assert_eq!(saved.characters.current(), Some(second));
            saved.characters.remove(second);
            assert_eq!(saved.characters.current(), None);
            assert_eq!(saved.theme, Theme::OledBlack);
            saved.characters.show_on_home = false;
            saved.save().unwrap();
            assert_eq!(LauncherConfig::try_load().unwrap(), saved);
            fs::write(&path, "[characters]\nsaved = [2, 1, 2]\n").unwrap();
            assert_eq!(
                LauncherConfig::try_load().unwrap().characters.saved,
                [second, first]
            );
            fs::write(&path, "[characters]\nsaved = [0]\n").unwrap();
            assert!(LauncherConfig::try_load().is_err());
            assert!(saved.save().is_err());
        },
    );
}

/// An unknown name makes the whole file fail to load, and with it every other setting.
#[test]
fn settings_with_a_removed_theme_or_artwork_still_load() {
    use aethergate_core::{Artwork, setup};
    use futures_lite::future::block_on;
    isolated(
        "settings_with_a_removed_theme_or_artwork_still_load",
        |_| {
            let path = config_path().unwrap();
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            for (theme, old_artwork, artwork) in [
                ("DeepBlue", "Endwalker", Artwork::OldSharlayan),
                ("EmeraldGreen", "Shadowbringers", Artwork::Crystarium),
                ("VibrantOrange", "Dawntrail", Artwork::Dawntrail),
                ("Amethyst", "Endwalker", Artwork::OldSharlayan),
                ("Crimson", "Shadowbringers", Artwork::Crystarium),
            ] {
                let legacy = format!(
                    "theme = \"{theme}\" # mine\nartwork = \"{old_artwork}\"\n\
                     rotate_artwork = true\ninterface_size = 85\nsteam_trial = true\n"
                );
                fs::write(&path, &legacy).unwrap();
                let config = setup::startup().unwrap().config;
                let expected = LauncherConfig {
                    theme: Theme::Dark,
                    artwork: Some(artwork),
                    rotate_artwork: true,
                    interface_size: 85,
                    steam_trial: true,
                    ..Default::default()
                };
                assert_eq!(config, expected, "{theme}");

                // Another setting can be saved, and it leaves the old names alone.
                let mut draft = config.clone();
                draft.steam_trial = false;
                let config = block_on(setup::save(Some(config), draft)).unwrap();
                let text = fs::read_to_string(&path).unwrap();
                assert_eq!(
                    text,
                    legacy.replace("steam_trial = true", "steam_trial = false")
                );

                let mut draft = config.clone();
                draft.theme = Theme::OledBlack;
                draft.artwork = Some(Artwork::Kugane);
                let config = block_on(setup::save(Some(config), draft)).unwrap();
                assert_eq!(LauncherConfig::try_load().unwrap(), config);
                let text = fs::read_to_string(&path).unwrap();
                assert!(text.starts_with("theme = \"OledBlack\" # mine\nartwork = \"Kugane\"\n"));
            }
        },
    );
}

#[test]
fn interface_size_defaults_to_full_and_survives_restarts() {
    isolated(
        "interface_size_defaults_to_full_and_survives_restarts",
        |_| {
            let path = config_path().unwrap();
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, "theme = 'Light'\n").unwrap();
            let mut config = LauncherConfig::try_load().unwrap();
            assert_eq!(config.interface_size, 100);
            config.save().unwrap();
            assert!(
                !fs::read_to_string(&path)
                    .unwrap()
                    .contains("interface_size")
            );
            config.interface_size = 80;
            config.save().unwrap();
            assert_eq!(LauncherConfig::try_load().unwrap(), config);
        },
    );
}

#[test]
fn malformed_config_cannot_be_overwritten_by_legacy_load_save() {
    isolated(
        "malformed_config_cannot_be_overwritten_by_legacy_load_save",
        |_| {
            let path = config_path().unwrap();
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            for malformed in ["[bad", "steam_command = 42"] {
                fs::write(&path, malformed).unwrap();
                let config = LauncherConfig::load();
                assert!(
                    config.save().is_err(),
                    "must refuse to overwrite malformed settings"
                );
                assert_eq!(fs::read_to_string(&path).unwrap(), malformed);
            }
        },
    );
}

#[test]
fn save_publishes_a_complete_replacement_not_an_in_place_write() {
    isolated(
        "save_publishes_a_complete_replacement_not_an_in_place_write",
        |root| {
            let config = LauncherConfig::default();
            config.save().unwrap();
            let original = root.join("original");
            fs::hard_link(config_path().unwrap(), &original).unwrap();
            let bytes = fs::read(&original).unwrap();
            let changed = LauncherConfig {
                theme: Theme::Light,
                steam_trial: true,
                ..config
            };
            changed.save().unwrap();
            assert_eq!(fs::read(original).unwrap(), bytes);
            assert_eq!(LauncherConfig::load(), changed);
        },
    );
}

#[test]
fn try_load_distinguishes_missing_invalid_and_io_errors() {
    isolated(
        "try_load_distinguishes_missing_invalid_and_io_errors",
        |_| {
            let path = config_path().unwrap();
            assert_eq!(
                LauncherConfig::try_load().unwrap(),
                LauncherConfig::default()
            );
            assert!(!path.exists());
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, "steam_trial = 1").unwrap();
            assert!(
                LauncherConfig::try_load()
                    .unwrap_err()
                    .contains(path.to_str().unwrap())
            );
            fs::remove_file(&path).unwrap();
            fs::create_dir(&path).unwrap();
            assert!(
                LauncherConfig::try_load()
                    .unwrap_err()
                    .contains(path.to_str().unwrap())
            );
        },
    );
}

#[test]
fn setup_save_preserves_existing_settings_and_rejects_stale_reviews() {
    isolated(
        "setup_save_preserves_existing_settings_and_rejects_stale_reviews",
        |_| {
            let path = config_path().unwrap();
            assert!(LauncherConfig::try_load_existing().unwrap().is_none());
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            let contents = "# My settings\ntheme = 'Light'\nsteam_trial = false # My account\nother_option = 7\n";
            fs::write(&path, contents).unwrap();
            let original = LauncherConfig::try_load_existing().unwrap().unwrap();
            let next = LauncherConfig {
                steam_trial: true,
                ..original.clone()
            };
            assert!(next.save_setup(None).is_err());
            assert_eq!(fs::read_to_string(&path).unwrap(), contents);

            next.save_setup(Some(&original)).unwrap();
            let saved = contents.replace("steam_trial = false", "steam_trial = true");
            assert_eq!(fs::read_to_string(&path).unwrap(), saved);
            assert!(original.save_setup(Some(&original)).is_err());
            assert_eq!(fs::read_to_string(&path).unwrap(), saved);
            assert_eq!(LauncherConfig::try_load().unwrap(), next);
        },
    );
}

#[cfg(unix)]
#[test]
fn explicit_flatpak_steam_selection_keeps_the_matching_library_entry() {
    isolated(
        "explicit_flatpak_steam_selection_keeps_the_matching_library_entry",
        |root| {
            let native = script(root.join("bin/steam"), "exit 99");
            let sandbox = flatpak(root, STEAM);
            let config = LauncherConfig {
                steam_client: SteamClient::Flatpak,
                steam_trial: true,
                ..LauncherConfig::default()
            };
            let command = build_command(&config, LaunchMode::Native).unwrap();
            assert_eq!(command.program, sandbox);
            assert_eq!(command.args, ["run", STEAM, "-applaunch", "312060"]);
            let open = config.open_steam_library().unwrap();
            assert_eq!(open.program, sandbox);
            assert_eq!(open.args, ["run", STEAM, "steam://open/library"]);
            let config = LauncherConfig {
                steam_client: SteamClient::Auto,
                ..config
            };
            assert_eq!(
                build_command(&config, LaunchMode::Steam).unwrap().program,
                native
            );
        },
    );
}

#[cfg(unix)]
fn script(path: PathBuf, body: &str) -> PathBuf {
    fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
    path
}

#[cfg(unix)]
const STEAM: &str = "com.valvesoftware.Steam";
#[cfg(unix)]
const XIV: &str = "dev.goats.xivlauncher";

// Only the exact installed-ref query may succeed. No real Flatpak call is possible.
#[cfg(unix)]
fn flatpak(root: &Path, id: &str) -> PathBuf {
    script(
        root.join("bin/flatpak"),
        &format!(
            r#"[ "$#" = 3 ] && [ "$1" = info ] && [ "$2" = --show-ref ] && [ "$3" = '{id}' ] || exit 1
printf '%s\n' 'app/{id}/x86_64/stable'"#
        ),
    )
}

#[cfg(unix)]
#[test]
fn steam_prefers_executable_on_path_and_selects_trial_app_id() {
    isolated(
        "steam_prefers_executable_on_path_and_selects_trial_app_id",
        |root| {
            flatpak(root, STEAM);
            let steam = script(root.join("bin/steam"), "exit 1");
            let mut config = LauncherConfig::default();
            for (trial, app) in [(true, "312060"), (false, "39210")] {
                config.steam_trial = trial;
                let plan = build_command(&config, LaunchMode::Steam).unwrap();
                assert_eq!(plan.args, ["-applaunch", app]);
                assert_eq!(
                    config.open_steam_library().unwrap().args,
                    ["steam://open/library"]
                );
                assert_eq!(plan.program, steam);
                assert!(plan.current_dir.is_none() && plan.env.is_empty());
            }
        },
    );
}

#[cfg(unix)]
#[test]
fn steam_flatpak_requires_the_installed_app_not_just_flatpak() {
    isolated(
        "steam_flatpak_requires_the_installed_app_not_just_flatpak",
        |root| {
            let mut config = LauncherConfig::default();
            fs::write(root.join("bin/steam"), "not executable").unwrap();
            for fake in [
                "exit 1",
                "exit 0",
                "printf '%s' 'app/com.valvesoftware.SteamExtra/x/stable'",
                "printf '%s' 'runtime/com.valvesoftware.Steam/x/stable'",
            ] {
                script(root.join("bin/flatpak"), fake);
                let err = build_command(&config, LaunchMode::Steam).unwrap_err();
                assert!(err.contains(STEAM), "{err}");
            }
            let fp = flatpak(root, STEAM);
            for (trial, app) in [(false, "39210"), (true, "312060")] {
                config.steam_trial = trial;
                let plan = build_command(&config, LaunchMode::Steam).unwrap();
                assert_eq!(plan.program, fp);
                assert_eq!(plan.args, ["run", STEAM, "-applaunch", app]);
            }
        },
    );
}

#[cfg(unix)]
#[test]
fn custom_steam_is_a_single_executable_and_never_silently_replaced() {
    isolated(
        "custom_steam_is_a_single_executable_and_never_silently_replaced",
        |root| {
            flatpak(root, STEAM);
            let custom = root.join("bin/Steam wrapper");
            let config = LauncherConfig {
                steam_command: custom.clone(),
                ..Default::default()
            };
            assert!(
                build_command(&config, LaunchMode::Steam)
                    .unwrap_err()
                    .contains("Steam wrapper")
            );
            script(custom.clone(), "exit 0");
            let open = config.open_steam_library().unwrap();
            assert_eq!(open.program, custom);
            assert_eq!(open.args, ["steam://open/library"]);
            assert_eq!(
                build_command(&config, LaunchMode::Steam).unwrap().program,
                custom
            );
        },
    );
}

#[cfg(unix)]
#[test]
fn native_mode_prefers_xlm_via_steam_for_steam_accounts() {
    isolated(
        "native_mode_prefers_xlm_via_steam_for_steam_accounts",
        |root| {
            let fp = flatpak(root, XIV);
            let mut config = LauncherConfig {
                edition: Edition::Windows,
                native_backend: true,
                ..Default::default()
            };
            let plan = build_command(&config, LaunchMode::Native).unwrap();
            assert_eq!(plan.program, fp);
            assert_eq!(plan.args, ["run", XIV]);
            let wrapper = script(root.join("bin/xivlauncher-core"), "exit 0");
            assert_eq!(
                build_command(&config, LaunchMode::Native).unwrap().program,
                wrapper
            );
            config.edition = Edition::Steam;
            let steam = script(root.join("bin/steam"), "exit 0");
            let steam_plan = build_command(&config, LaunchMode::Native).unwrap();
            assert_eq!(steam_plan.program, steam);
            assert_eq!(steam_plan.args, ["-applaunch", "39210"]);
        },
    );
}

#[cfg(unix)]
#[test]
fn website_install_and_play_validate_files_and_share_the_prefix() {
    isolated(
        "website_install_and_play_validate_files_and_share_the_prefix",
        |root| {
            let wine = script(
                root.join("bin/wine"),
                r#"[ "$#" = 1 ] && [ -f "$1" ] && [ "$PWD" = "${1%/*}" ] && [ -d "$WINEPREFIX/drive_c" ]"#,
            );
            let prefix = root.join("Wine prefix");
            let setup = root.join("ffxivsetup.exe");
            fs::write(&setup, b"test fixture, not a program").unwrap();
            let boot = prefix.join("drive_c/Program Files (x86)/SquareEnix/FINAL FANTASY XIV - A Realm Reborn/boot/ffxivboot.exe");
            fs::create_dir_all(boot.parent().unwrap()).unwrap();
            let mut cfg = LauncherConfig {
                official_installer: Some(setup.clone()),
                wine_prefix: Some(prefix.clone()),
                ..Default::default()
            };
            assert!(build_command(&cfg, LaunchMode::Official).is_err());
            fs::write(&boot, b"fixture").unwrap();
            for (mode, target) in [
                (LaunchMode::Official, &boot),
                (LaunchMode::Installer, &setup),
            ] {
                let spec = build_command(&cfg, mode).unwrap();
                assert_eq!(spec.program, wine);
                assert_eq!(spec.args, [target.as_os_str()]);
                assert!(spec.spawn().unwrap().wait().unwrap().success());
            }
            cfg.official_launcher = Some(root.join("missing/ffxivboot64.exe"));
            assert!(build_command(&cfg, LaunchMode::Official).is_err());
            cfg.official_launcher = Some(setup);
            assert!(build_command(&cfg, LaunchMode::Official).is_err());
            cfg.wine_prefix = Some("relative-prefix".into());
            assert!(build_command(&cfg, LaunchMode::Installer).is_err());
        },
    );
}

#[test]
fn game_window_preferences_survive_a_settings_round_trip() {
    isolated(
        "game_window_preferences_survive_a_settings_round_trip",
        |_| {
            let config = LauncherConfig {
                close_on_game_start: false,
                minimize_on_game_start: true,
                restore_on_game_exit: false,
                ..LauncherConfig::default()
            };
            config.save().unwrap();
            assert_eq!(LauncherConfig::try_load().unwrap(), config);
        },
    );
}

#[test]
fn legacy_toml_preserves_paths_and_defaults_new_choices() {
    let legacy = r#"
steam_command = '/custom/steam'
wine_command = '/custom/wine'
official_launcher = '/client/ffxivboot.exe'
official_installer = '/downloads/ffxivsetup.exe'
wine_prefix = '/my/prefix'
"#;
    let config: LauncherConfig = toml::from_str(legacy).unwrap();
    assert_eq!(config.theme, Theme::Dark);
    assert!(config.automatic_update_checks);
    assert!(config.close_on_game_start);
    assert!(!config.minimize_on_game_start);
    assert!(config.restore_on_game_exit);
    assert_eq!(config.interface, Interface::Standard);
    assert!(!config.ask_for_account);
    let saved = toml::Value::try_from(&config).unwrap();
    let old: toml::Table = toml::from_str(legacy).unwrap();
    for (key, value) in old {
        assert_eq!(saved.get(&key), Some(&value));
    }
    assert_eq!(saved.get("edition").and_then(|v| v.as_str()), Some("Steam"));
    assert_eq!(
        saved.get("steam_trial").and_then(|v| v.as_bool()),
        Some(false)
    );
    assert_eq!(
        saved.get("native_backend").and_then(|v| v.as_bool()),
        Some(false)
    );

    let new = format!(
        "{legacy}\nedition = 'Windows'\nsteam_trial = true\nnative_backend = true\ntheme = 'Dark'\nautomatic_update_checks = false"
    );
    let config: LauncherConfig = toml::from_str(&new).unwrap();
    assert_eq!(config.theme, Theme::Dark);
    assert!(!config.automatic_update_checks);
    let expected: toml::Value = toml::from_str(&new).unwrap();
    assert_eq!(toml::Value::try_from(config).unwrap(), expected);
}

/// Settings that nobody changed stay out of the file, so an older launcher can read it.
#[test]
fn interface_and_login_choices_are_saved_only_while_they_differ() {
    use aethergate_core::setup;
    use futures_lite::future::block_on;
    isolated(
        "interface_and_login_choices_are_saved_only_while_they_differ",
        |_| {
            let path = config_path().unwrap();
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            let before = "# keep\ntheme = \"Light\"\n";
            fs::write(&path, before).unwrap();
            assert_eq!(Interface::saved(), Interface::Standard);
            let original = setup::startup().unwrap().config;
            let mut changed = original.clone();
            changed.interface = Interface::Qt;
            changed.ask_for_account = true;
            assert!(!changed.route_changed(&original));
            let changed = block_on(setup::save(Some(original), changed)).unwrap();
            let text = fs::read_to_string(&path).unwrap();
            assert!(text.contains("interface = \"Qt\"") && text.contains("ask_for_account = true"));
            assert_eq!(Interface::saved(), Interface::Qt);

            let mut restored = changed.clone();
            restored.interface = Interface::Standard;
            restored.ask_for_account = false;
            block_on(setup::save(Some(changed), restored)).unwrap();
            let text = fs::read_to_string(&path).unwrap();
            assert!(text.starts_with(before));
            assert!(!text.contains("interface") && !text.contains("ask_for_account"));

            fs::write(&path, "interface = 'Qt'\ntheme = [").unwrap();
            assert_eq!(Interface::saved(), Interface::Standard);
        },
    );
}

/// Dotfile managers keep the settings elsewhere and leave a link.
#[cfg(unix)]
#[test]
fn a_save_keeps_the_link_to_settings_in_another_folder() {
    isolated(
        "a_save_keeps_the_link_to_settings_in_another_folder",
        |root| {
            let dotfiles = root.join("home/dotfiles");
            let file = dotfiles.join("aethergate.toml");
            let link = config_path().unwrap();
            fs::create_dir(&dotfiles).unwrap();
            fs::create_dir_all(link.parent().unwrap()).unwrap();
            fs::write(&file, "# mine\ntheme = \"Light\"\n").unwrap();
            std::os::unix::fs::symlink("../../home/dotfiles/aethergate.toml", &link).unwrap();
            let save = |theme| {
                let original = LauncherConfig::try_load().unwrap();
                let mut changed = original.clone();
                changed.theme = theme;
                changed.save_setup(Some(&original)).unwrap();
                assert_eq!(LauncherConfig::try_load().unwrap(), changed);
            };
            save(Theme::OledBlack);
            assert!(link.is_symlink());
            let saved = fs::read_to_string(&file).unwrap();
            assert!(saved.starts_with("# mine\n") && saved.contains("OledBlack"));
            assert_eq!(fs::read_dir(&dotfiles).unwrap().count(), 1);

            // Root ignores these permissions and still writes behind the link.
            fs::set_permissions(&dotfiles, fs::Permissions::from_mode(0o555)).unwrap();
            save(Theme::Dark);
            fs::set_permissions(&dotfiles, fs::Permissions::from_mode(0o755)).unwrap();
            if !link.is_symlink() {
                assert_eq!(fs::read_to_string(&file).unwrap(), saved);
            }
            fs::remove_file(&link).unwrap();
            std::os::unix::fs::symlink("missing.toml", &link).unwrap();
            assert!(LauncherConfig::default().save().is_err());
            assert!(link.is_symlink());
        },
    );
}

/// Each copy of a companion takes more than 100 MB.
#[cfg(unix)]
#[test]
fn a_companion_update_removes_our_replaced_copy_only() {
    use aethergate_core::setup;
    use futures_lite::future::block_on;
    use std::{io::Read, os::unix::fs::symlink, process::Stdio};
    isolated(
        "a_companion_update_removes_our_replaced_copy_only",
        |root| {
            let data = setup::companion::data_directory().unwrap();
            assert!(data.starts_with(root));
            let copy = |directory: &Path| {
                fs::create_dir_all(directory).unwrap();
                let program = directory.join("XIVLauncher.Core");
                fs::copy("/bin/sh", &program).unwrap();
                program
            };
            let ours = |name: &str| copy(&data.join(format!("xlcore-{name}")));
            let mut saved = None;
            let mut save = |command: &Path| {
                let config = LauncherConfig {
                    companion_command: command.into(),
                    ..saved.clone().unwrap_or_default()
                };
                saved = Some(block_on(setup::save(saved.take(), config)).unwrap());
            };

            let (first, second) = (ours("first"), ours("second"));
            save(&first);
            save(&second);
            assert!(!first.parent().unwrap().exists() && second.is_file());

            // A different choice is no update, and someone else's files are never ours to delete.
            let own = copy(&root.join("home/xlcore-own build"));
            save(&own);
            assert!(second.is_file());
            let third = ours("third");
            save(&third);
            assert!(own.is_file());

            // XLM uses this one too.
            let xlm = root.join("home/.steam/root/compatibilitytools.d/XLM/aethergate");
            fs::create_dir_all(&xlm).unwrap();
            symlink(third.parent().unwrap(), xlm.join("xlcore")).unwrap();
            let fourth = ours("fourth");
            save(&fourth);
            assert!(third.is_file());

            // On a busy computer, a new process is listed with its parent's program at first.
            // Its answer shows that it runs its own.
            let mut running = Command::new(&fourth)
                .args(["-c", "echo; read line"])
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()
                .unwrap();
            let mut answer = [0];
            running
                .stdout
                .as_mut()
                .unwrap()
                .read_exact(&mut answer)
                .unwrap();
            let fifth = ours("fifth");
            save(&fifth);
            assert!(fourth.is_file());
            drop(running.stdin.take());
            running.wait().unwrap();
            save(&fourth);
            assert!(!fifth.exists() && fourth.is_file());
        },
    );
}

#[cfg(windows)]
#[test]
fn windows_routes_and_preferences() {
    isolated("windows_routes_and_preferences", |root| {
        let boot = root.join("Program Files (x86)/SquareEnix/FINAL FANTASY XIV - A Realm Reborn/boot/ffxivboot64.exe");
        let setup = root.join("Downloads & Games/ffxivsetup_ft.exe");
        let steam = root.join("Custom Steam/Steam.exe");
        let xiv = root.join("local/XIVLauncher/XIVLauncher.exe");
        for executable in [&boot, &setup, &steam, &xiv] {
            fs::create_dir_all(executable.parent().unwrap()).unwrap();
            fs::write(executable, []).unwrap();
        }
        let mut cfg = LauncherConfig {
            edition: Edition::Windows,
            steam_command: steam.clone(),
            official_installer: Some(setup.clone()),
            ..Default::default()
        };
        cfg.save_setup(None).unwrap();
        assert_eq!(
            config_path().unwrap(),
            root.join("config/ffxiv-native-launcher/config.toml")
        );
        assert_eq!(LauncherConfig::try_load().unwrap(), cfg);
        for (mode, expected) in [
            (LaunchMode::Installer, &setup),
            (LaunchMode::Official, &boot),
        ] {
            let plan = build_command(&cfg, mode).unwrap();
            assert_eq!(&plan.program, expected);
            assert_eq!(plan.current_dir.as_deref(), expected.parent());
            assert!(plan.args.is_empty() && plan.env.is_empty());
        }
        cfg.official_launcher = Some(setup);
        cfg.official_installer = Some(boot);
        assert!(build_command(&cfg, LaunchMode::Official).is_err());
        assert!(build_command(&cfg, LaunchMode::Installer).is_err());
        cfg.native_backend = true;
        cfg.integrated_login = true;
        assert!(!cfg.uses_integrated_sign_in());
        assert_eq!(
            build_command(&cfg, LaunchMode::Native).unwrap().program,
            xiv
        );
        cfg.edition = Edition::Steam;
        for (trial, id) in [(false, "39210"), (true, "312060")] {
            cfg.steam_trial = trial;
            for mode in [LaunchMode::Steam, LaunchMode::Native] {
                let plan = build_command(&cfg, mode).unwrap();
                assert_eq!(plan.program, steam);
                assert_eq!(plan.args, ["-applaunch", id]);
            }
        }
    });
}

#[cfg(unix)]
#[test]
fn async_play_and_setup_distinguish_handoff_exit_and_planning_failure() {
    use aethergate_core::{
        launch::{self, External, LaunchEvent, Play},
        session::Session,
    };
    use futures_lite::future::block_on;

    isolated(
        "async_play_and_setup_distinguish_handoff_exit_and_planning_failure",
        |root| {
            let cfg = LauncherConfig {
                steam_trial: true,
                ..Default::default()
            };
            let failed = External::setup(cfg.clone(), LaunchMode::Steam).start();
            assert!(matches!(
                failed.recv_blocking().unwrap(),
                LaunchEvent::Failed(_)
            ));
            assert!(failed.recv_blocking().is_err());

            script(
                root.join("bin/steam"),
                r#"
            [ "$1" = "-applaunch" ] && [ "$2" = "312060" ] || exit 2
            exit 23
        "#,
            );
            block_on(async {
                let (
                    _,
                    Play::External {
                        launcher,
                        steam_attempt,
                    },
                ) = launch::prepare(cfg.clone()).await
                else {
                    panic!("expected Steam handoff")
                };
                assert_eq!(steam_attempt, Some(cfg.clone()));
                assert!(launcher.is_play());
                let events = launcher.start();
                let LaunchEvent::Started {
                    handoff: Some(mut session),
                } = events.recv().await.unwrap()
                else {
                    panic!("missing handoff")
                };
                assert!(matches!(session, Session::WaitingForFfxiv(_)));
                let LaunchEvent::Exited {
                    handoff: Some(attempt),
                    result: Ok(status),
                } = events.recv().await.unwrap()
                else {
                    panic!("missing exit")
                };
                assert_eq!(status.code(), Some(23));
                assert!(session.launcher_exited(attempt, !status.success()));
                assert_eq!(session, Session::Failed);
                assert!(events.recv().await.is_err());

                let events = External::setup(cfg, LaunchMode::Steam).start();
                assert!(matches!(
                    events.recv().await.unwrap(),
                    LaunchEvent::Started { handoff: None }
                ));
                assert!(matches!(
                    events.recv().await.unwrap(),
                    LaunchEvent::Exited { handoff: None, .. }
                ));
            });
        },
    );
}

/// The lock itself, without a launcher to run, so Windows covers it too.
#[test]
fn a_second_launcher_waits_for_the_first_to_finish_starting() {
    use aethergate_core::launch::{Controller, Intent, LaunchEvent, Start};
    use futures_lite::future::block_on;
    isolated(
        "a_second_launcher_waits_for_the_first_to_finish_starting",
        |_| {
            let cfg = LauncherConfig::default();
            let play = |controller: &mut Controller| {
                let request = controller.begin(&cfg, Intent::Play).unwrap();
                controller.accept(block_on(request))
            };
            let (mut first, mut second) = (Controller::default(), Controller::default());
            assert!(matches!(play(&mut first), Start::External(_)));
            assert!(matches!(play(&mut second), Start::StartingElsewhere));
            assert!(first.apply_external(&LaunchEvent::Failed("not installed".into())));
            assert!(matches!(play(&mut second), Start::External(_)));
            assert!(matches!(play(&mut first), Start::StartingElsewhere));
            drop(second);
            assert!(matches!(play(&mut first), Start::External(_)));
        },
    );
}

/// Two launchers can both find no running game. Only the first may start one, and its
/// claim must end with the attempt or with the launcher itself.
#[cfg(unix)]
#[test]
fn only_one_launcher_starts_the_game_across_processes() {
    use aethergate_core::launch::{self, Controller, Intent, Start};
    use futures_lite::future::block_on;
    use std::io::{BufRead, BufReader};

    const NAME: &str = "only_one_launcher_starts_the_game_across_processes";
    const HOLDER: &str = "FFXIV_CORE_TEST_HOLDER";
    isolated(NAME, |root| {
        let play = |controller: &mut Controller, cfg: &LauncherConfig| {
            let request = controller.begin(cfg, Intent::Play).unwrap();
            controller.accept(block_on(request))
        };
        let cfg = LauncherConfig {
            steam_command: script(
                root.join("bin/custom-steam"),
                r#"printf x >> "$HOME/started"
[ -e "$HOME/succeed" ] || exit 23"#,
            ),
            ..LauncherConfig::default()
        };
        if env::var_os(HOLDER).is_some() {
            let mut controller = Controller::default();
            assert!(matches!(play(&mut controller, &cfg), Start::External(_)));
            println!("\nclaimed");
            std::thread::sleep(std::time::Duration::from_secs(60));
            return;
        }
        let started = || fs::read(root.join("home/started")).map_or(0, |marks| marks.len());
        cfg.save().unwrap();

        let mut holder = Command::new(env::current_exe().unwrap())
            .args(["--exact", NAME, "--nocapture"])
            .env(HOLDER, "1")
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        BufReader::new(holder.stdout.take().unwrap())
            .lines()
            .find(|line| line.as_ref().unwrap() == "claimed")
            .unwrap()
            .unwrap();
        let mut second = Controller::default();
        for _ in 0..2 {
            assert!(matches!(play(&mut second, &cfg), Start::StartingElsewhere));
            assert!(!second.blocks_play());
        }
        let refused = launch::quick_launch().unwrap_err();
        assert!(refused.contains("Another Aethergate launcher"), "{refused}");
        assert_eq!(started(), 0);

        // A crashed launcher cannot keep Play blocked.
        holder.kill().unwrap();
        holder.wait().unwrap();
        let Start::External(launcher) = play(&mut second, &cfg) else {
            panic!("the claim outlived its launcher");
        };
        let mut third = Controller::default();
        assert!(matches!(play(&mut third, &cfg), Start::StartingElsewhere));
        // The failed launch releases it as well.
        let events = launcher.start();
        while let Ok(event) = events.recv_blocking() {
            second.apply_external(&event);
        }
        assert_eq!(started(), 1);
        assert!(launch::quick_launch().unwrap_err().contains("23"));
        assert_eq!(started(), 2);

        // Steam returned at once, but the game may still be on its way.
        fs::write(root.join("home/succeed"), "").unwrap();
        let mut third = Controller::default();
        let Start::External(launcher) = play(&mut third, &cfg) else {
            panic!("the failed --launch kept its claim");
        };
        let events = launcher.start();
        while let Ok(event) = events.recv_blocking() {
            third.apply_external(&event);
        }
        assert!(matches!(play(&mut second, &cfg), Start::StartingElsewhere));
        drop(third);
        assert!(matches!(play(&mut second, &cfg), Start::External(_)));
    });
}

#[cfg(unix)]
#[test]
fn integrated_play_streams_prompts_patching_and_exit_without_a_ui() {
    use aethergate_core::{
        integrated::{self, Event, Response},
        launch::{self, Play},
        session::Session,
    };
    use futures_lite::future::block_on;

    isolated(
        "integrated_play_streams_prompts_patching_and_exit_without_a_ui",
        |root| {
            let command = script(
                root.join("bin/companion"),
                r#"
            set -eu
            [ "$1" = "--aethergate-stdin" ]
            printf '%s\n' '{"type":"hello","version":2,"capabilities":["login","patch","cancel_prompt"]}' >&0
            IFS= read -r start
            printf '%s\n' '{"type":"otp","id":14}' >&0
            IFS= read -r otp
            [ "$otp" = '{"type":"otp","id":14,"code":"123456"}' ]
            printf '%s\n' '{"type":"patch","progress":0.5}' '{"type":"patch","remaining_bytes":0}' \
                '{"type":"game_started"}' '{"type":"finished"}' >&0
        "#,
            );
            let cfg = LauncherConfig {
                edition: Edition::Windows,
                native_backend: true,
                integrated_login: true,
                companion_command: command,
                ..Default::default()
            };
            block_on(async {
                let (_, Play::Integrated(config)) = launch::prepare(cfg).await else {
                    panic!("expected integrated login")
                };
                let sign_in = integrated::start(config);
                let mut session = Session::StartingLauncher;
                let mut stages = vec![];
                while let Ok(message) = sign_in.events.recv().await {
                    let update = message.unwrap();
                    assert!(!update.steam_handoff_failed);
                    session.companion(&update.event);
                    stages.push(session);
                    if let Event::Otp { id } = update.event {
                        sign_in
                            .responses
                            .send(Response::Otp {
                                id,
                                code: String::from("123456").into(),
                            })
                            .unwrap();
                    }
                }
                assert!(matches!(
                    stages.as_slice(),
                    [
                        Session::Authenticating,
                        Session::Downloading,
                        Session::Applying,
                        Session::Running { .. },
                        Session::Exited(_)
                    ]
                ));
            });
        },
    );
}

#[cfg(unix)]
#[test]
fn integrated_disconnect_is_reported_once_and_excludes_untrusted_input() {
    use aethergate_core::integrated;
    isolated(
        "integrated_disconnect_is_reported_once_and_excludes_untrusted_input",
        |root| {
            let config = LauncherConfig {
                edition: Edition::Windows,
                native_backend: true,
                integrated_login: true,
                companion_command: script(
                    root.join("bin/companion"),
                    "printf 'bad-frame-secret\\n' >&0",
                ),
                ..Default::default()
            };
            let sign_in = integrated::start(config);
            let error = sign_in.events.recv_blocking().unwrap().unwrap_err();
            assert!(error.contains("incompatible protocol"));
            assert!(!error.contains("bad-frame-secret"));
            assert!(sign_in.events.recv_blocking().is_err());
        },
    );
}

#[test]
fn shared_prompt_validation_and_patch_metrics() {
    use aethergate_core::integrated::{PatchProgress, Response};
    assert!(Response::valid_account("example", "secret"));
    assert!(!Response::valid_account("   ", "secret"));
    assert!(!Response::valid_account("example", ""));
    assert!(Response::valid_otp("001234"));
    assert!(!Response::valid_otp("abcdef"));
    assert!(!Response::valid_otp("12345"));
    let progress = PatchProgress::new(Some(0.5), Some(1024), Some(1025));
    assert_eq!(progress.eta_seconds, Some(2));
    let invalid = PatchProgress::new(Some(1.1), Some(0), Some(1));
    assert_eq!(invalid.fraction, None);
    assert_eq!(invalid.bytes_per_second, None);
    assert_eq!(invalid.eta_seconds, None);
    assert_eq!(PatchProgress::new(None, Some(1), Some(0)).eta_seconds, None);
}

#[test]
fn first_run_skip_review_and_errors_share_the_same_config() {
    use aethergate_core::setup;
    use futures_lite::future::block_on;

    isolated(
        "first_run_skip_review_and_errors_share_the_same_config",
        |_| {
            let initial = setup::startup().unwrap();
            assert!(initial.first_run);
            setup::remember_skip().unwrap();
            assert!(!setup::startup().unwrap().first_run);
            assert!(!config_path().unwrap().exists());
            let mut draft = initial.config.clone();
            draft.theme = Theme::Light;
            assert!(!draft.route_changed(&initial.config));
            draft.steam_trial = true;
            assert!(draft.route_changed(&initial.config));
            let saved = block_on(setup::save(None, draft)).unwrap();
            assert_eq!(setup::startup().unwrap().config, saved);
            assert!(block_on(setup::save(None, initial.config)).is_err());
            fs::write(config_path().unwrap(), "[broken").unwrap();
            assert!(setup::startup().is_err());
            assert!(block_on(setup::save(Some(saved), LauncherConfig::default())).is_err());
            assert_eq!(
                fs::read_to_string(config_path().unwrap()).unwrap(),
                "[broken"
            );
        },
    );
}

#[test]
fn preference_changes_check_the_snapshot_and_keep_unfamiliar_fields() {
    use aethergate_core::setup;
    use futures_lite::future::block_on;
    isolated(
        "preference_changes_check_the_snapshot_and_keep_unfamiliar_fields",
        |_| {
            setup::remember_skip().unwrap();
            let skipped = setup::startup().unwrap();
            assert!(!skipped.has_config && !skipped.first_run);
            let path = config_path().unwrap();
            for characters in [
                "characters = { saved = [7], future = true }",
                "[characters]\nsaved = [7] # Lodestone IDs\nfuture = true",
            ] {
                let legacy = format!("# keep\ntheme = 'Light' # old\ncustom = 12\n{characters}\n");
                fs::write(&path, &legacy).unwrap();
                let original = setup::startup().unwrap();
                assert!(original.has_config && !original.first_run);
                let mut draft = original.config.clone();
                draft.theme = Theme::OledBlack;
                draft.characters.add(std::num::NonZeroU32::MIN);
                let saved = block_on(setup::save(Some(original.config.clone()), draft)).unwrap();
                assert_eq!(LauncherConfig::try_load().unwrap(), saved);
                let text = fs::read_to_string(&path).unwrap();
                assert!(text.contains("# keep") && text.contains("# old"));
                assert!(text.contains("custom = 12") && text.contains("future = true"));
                if characters.contains('#') {
                    assert!(text.contains("# Lodestone IDs"));
                }
                // A queued edit based on a stale file, or on a missing one, cannot overwrite it.
                assert!(
                    block_on(setup::save(Some(original.config.clone()), saved.clone())).is_err()
                );
                assert!(block_on(setup::save(None, original.config)).is_err());
                assert_eq!(fs::read_to_string(&path).unwrap(), text);
                let mut cleared = saved.clone();
                cleared.characters = Default::default();
                block_on(setup::save(Some(saved), cleared.clone())).unwrap();
                assert_eq!(LauncherConfig::try_load().unwrap(), cleared);
                assert!(fs::read_to_string(&path).unwrap().contains("future = true"));
            }
        },
    );
}

#[cfg(unix)]
#[test]
fn controller_rejects_stale_input_and_retries_failed_login_externally() {
    use aethergate_core::{
        integrated::{Event, Failure, Response},
        launch::{Controller, Intent, LaunchEvent, Start},
        session::Session,
    };
    use futures_lite::future::block_on;
    isolated(
        "controller_rejects_stale_input_and_retries_failed_login_externally",
        |root| {
            let cfg = LauncherConfig {
                native_backend: true,
                integrated_login: true,
                edition: Edition::Windows,
                companion_command: script(
                    root.join("bin/companion"),
                    r#"
                set -eu
                printf '%s\n' '{"type":"hello","version":2,"capabilities":["login","patch","cancel_prompt"]}' >&0
                IFS= read -r start
                printf '%s\n' '{"type":"otp","id":7}' >&0
                IFS= read -r otp
                [ "$otp" = '{"type":"otp","id":7,"code":"000123"}' ]
                printf '%s\n' '{"type":"error","code":"login"}' >&0
            "#,
                ),
                ..Default::default()
            };
            script(root.join("bin/xivlauncher-core"), "exit 17");
            let mut launch = Controller::default();
            let prepared = block_on(launch.begin(&cfg, Intent::Play).unwrap());
            let Start::Integrated(events) = launch.accept(prepared) else {
                panic!("missing sign-in")
            };
            let prompt = events.recv_blocking().unwrap().unwrap();
            assert!(launch.companion(&prompt));
            assert!(launch.can_cancel());
            let otp = |id| Response::Otp {
                id,
                code: String::from("000123").into(),
            };
            assert!(!launch.respond(otp(6)));
            assert!(launch.respond(otp(7)));
            assert!(!launch.respond(otp(7)));
            assert!(!launch.respond(Response::Cancel));
            let failure = events.recv_blocking().unwrap().unwrap();
            assert_eq!(
                failure.event,
                Event::Error {
                    code: Failure::Login
                }
            );
            assert!(launch.companion(&failure));
            assert!(events.recv_blocking().is_err());
            launch.finish_sign_in(false);
            assert_eq!(launch.session(), Session::Failed);
            assert_eq!(launch.last_stage(), Session::Authenticating);
            assert!(launch.can_fallback());
            let prepared = block_on(launch.begin(&cfg, Intent::ExternalFallback).unwrap());
            let Start::External(launcher) = launch.accept(prepared) else {
                panic!("missing external fallback")
            };
            assert!(cfg.integrated_login);
            assert!(!launch.can_fallback());
            let events = launcher.start();
            assert!(launch.apply_external(&events.recv_blocking().unwrap()));
            assert!(matches!(launch.session(), Session::HandedOff(..)));
            let exit = events.recv_blocking().unwrap();
            assert!(launch.apply_external(&exit));
            assert!(
                matches!(exit, LaunchEvent::Exited { result: Ok(code), .. } if code.code()==Some(17))
            );
            assert_eq!(launch.session(), Session::Failed);
            assert!(!launch.blocks_play());
        },
    );
}

#[test]
fn shared_path_and_account_choices_keep_edition_and_prefix_semantics() {
    use aethergate_core::setup::{Engine, PathField};
    use futures_lite::future::block_on;
    isolated(
        "shared_path_and_account_choices_keep_edition_and_prefix_semantics",
        |root| {
            let mut cfg = LauncherConfig::default();
            cfg.set_trial(true);
            assert_eq!(cfg.steam_app_id(), "312060");
            cfg.edition = Edition::Windows;
            assert!(!cfg.trial());
            cfg.set_trial(false);
            assert!(cfg.steam_trial);
            Engine::External.apply(&mut cfg);
            assert_eq!(Engine::selected(&cfg), Engine::External);
            #[cfg(unix)]
            {
                Engine::Integrated.apply(&mut cfg);
                assert!(cfg.uses_integrated_sign_in());
            }
            Engine::Official.apply(&mut cfg);
            assert!(!cfg.native_backend && !cfg.integrated_login);
            let boot = root.join("ffxivboot64.EXE");
            let installer = root.join("ffxivsetup_ft.exe");
            fs::write(&boot, "").unwrap();
            fs::write(&installer, "").unwrap();
            assert!(PathField::Boot.validate(&boot).is_ok());
            assert!(PathField::Setup.validate(&installer).is_ok());
            assert!(PathField::Boot.validate(&installer).is_err());
            assert!(PathField::Setup.validate(&boot).is_err());
            assert!(PathField::Prefix.validate(&boot).is_err());
            assert!(PathField::Prefix.validate(root).is_ok());
            assert!(
                PathField::Boot
                    .validate(Path::new("ffxivboot64.EXE"))
                    .is_err()
            );
            PathField::Boot.set(&mut cfg, Some(boot.clone()));
            PathField::Prefix.set(&mut cfg, Some(root.to_owned()));
            assert_eq!(PathField::Boot.path(&cfg), Some(boot.as_path()));
            PathField::Prefix.set_in_draft(&mut cfg, root.join("home"));
            assert!(cfg.official_launcher.is_none());
            assert!(
                block_on(aethergate_core::install::check_installation(
                    cfg.clone(),
                    None
                ))
                .is_none()
            );
            let check = block_on(aethergate_core::install::check_installation(
                cfg,
                Some(root.to_owned()),
            ))
            .unwrap();
            assert_eq!(check.root, root);
            assert!(check.files.iter().all(|(_, valid)| !valid));
        },
    );
}
