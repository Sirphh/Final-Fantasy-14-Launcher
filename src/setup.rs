pub mod companion;

use std::{
    collections::HashSet,
    env, fs, io,
    path::{Path, PathBuf},
};

use ffxiv_native_launcher::{
    core::{Edition, LaunchMode, LauncherConfig, SteamClient, build_command, config_path},
    integrated,
};

use crate::install::{self, SteamSetup};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Engine {
    Official,
    External,
    Integrated,
}

impl Engine {
    pub fn selected(config: &LauncherConfig) -> Self {
        if config.uses_integrated_sign_in() {
            Self::Integrated
        } else if config.native_backend {
            Self::External
        } else {
            Self::Official
        }
    }

    pub fn apply(self, config: &mut LauncherConfig) {
        config.native_backend = self != Self::Official;
        config.integrated_login = self == Self::Integrated;
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Official => "Official launcher",
            Self::External => "External XIVLauncher.Core",
            Self::Integrated => "Integrated sign-in",
        }
    }
}

pub fn skipped() -> bool {
    skip_path().is_ok_and(|path| path.is_file())
}

fn skip_path() -> io::Result<PathBuf> {
    Ok(config_path()?.with_file_name("setup-skipped"))
}

pub fn remember_skip() -> io::Result<()> {
    let path = skip_path()?;
    fs::create_dir_all(path.parent().unwrap())?;
    match fs::File::create_new(path) {
        Ok(_) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => Ok(()),
        Err(error) => Err(error),
    }
}

pub struct Detection {
    pub native: SteamSetup,
    pub flatpak: SteamSetup,
    pub custom_steam: bool,
    pub wine: bool,
    pub wine_boot: Option<PathBuf>,
    pub wine_installations: Vec<WineInstallation>,
    pub installer_ready: bool,
    pub xivlauncher: Option<&'static str>,
    pub companion: bool,
    pub companion_source: Option<PathBuf>,
}

pub struct WineInstallation {
    pub prefix: PathBuf,
    pub boot: PathBuf,
    pub game: bool,
}

impl Detection {
    pub fn scan(config: &LauncherConfig) -> Self {
        let windows = LauncherConfig {
            edition: Edition::Windows,
            ..config.clone()
        };
        let wine = config.wine_runner().is_ok();
        let xivlauncher = build_command(&windows, LaunchMode::Native)
            .ok()
            .map(|plan| {
                if install::is_flatpak(&plan) {
                    "XIVLauncher.Core (Flatpak)"
                } else {
                    "Native XIVLauncher.Core"
                }
            });
        let custom_steam = config.steam_command != Path::new("steam")
            && build_command(
                &LauncherConfig {
                    steam_client: SteamClient::Auto,
                    ..config.clone()
                },
                LaunchMode::Steam,
            )
            .is_ok();
        Self {
            native: install::steam_setup(SteamClient::Native),
            flatpak: install::steam_setup(SteamClient::Flatpak),
            custom_steam,
            wine,
            wine_boot: config.wine_boot().ok(),
            wine_installations: wine_installations(config),
            installer_ready: build_command(config, LaunchMode::Installer).is_ok(),
            xivlauncher,
            companion: integrated::companion(&config.companion_command).is_ok(),
            companion_source: companion::source_for(&config.companion_command),
        }
    }

    pub fn steam(&self, client: SteamClient) -> &SteamSetup {
        if self.uses_flatpak(client) {
            &self.flatpak
        } else {
            &self.native
        }
    }

    pub fn uses_flatpak(&self, client: SteamClient) -> bool {
        client == SteamClient::Flatpak
            || (client == SteamClient::Auto && !self.native.available && self.flatpak.available)
    }

    pub fn recommend_client(&self, config: &LauncherConfig) -> SteamClient {
        let trial = usize::from(config.steam_trial);
        if self.flatpak.available
            && (!self.native.available
                || (self.native.entries[trial].games.is_empty()
                    && !self.flatpak.entries[trial].games.is_empty()))
        {
            SteamClient::Flatpak
        } else if self.native.available {
            SteamClient::Native
        } else {
            SteamClient::Auto
        }
    }

    pub fn recommend_engine(&self, config: &LauncherConfig) -> Engine {
        if config.edition == Edition::Steam {
            let steam = self.steam(config.steam_client);
            let entry = &steam.entries[usize::from(config.steam_trial)];
            if steam.available && !config.uses_custom_steam() && entry.integrated {
                Engine::Integrated
            } else if steam.available && entry.xlm_selected() && entry.xlm.is_some() {
                Engine::External
            } else {
                Engine::Official
            }
        } else if self.wine && (self.wine_boot.is_some() || !self.wine_installations.is_empty()) {
            Engine::Official
        } else if self.xivlauncher.is_some() {
            Engine::External
        } else if self.companion {
            Engine::Integrated
        } else if self.wine {
            Engine::Official
        } else {
            Engine::External
        }
    }
}

fn wine_installations(config: &LauncherConfig) -> Vec<WineInstallation> {
    let home = env::var_os("HOME").map(PathBuf::from);
    let defaults = [
        config.wine_prefix.clone(),
        env::var_os("WINEPREFIX").map(PathBuf::from),
        home.as_ref().map(|home| home.join(".wine")),
    ];
    let data = env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| home.map(|home| home.join(".local/share")));
    let mut named: Vec<_> = data
        .and_then(|data| fs::read_dir(data.join("wineprefixes")).ok())
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .collect();
    named.sort();
    find_wine_installations(config, defaults.into_iter().flatten().chain(named))
}

fn find_wine_installations(
    config: &LauncherConfig,
    prefixes: impl IntoIterator<Item = PathBuf>,
) -> Vec<WineInstallation> {
    let mut seen = HashSet::new();
    prefixes
        .into_iter()
        .filter(|prefix| prefix.is_absolute())
        .filter_map(|prefix| prefix.canonicalize().ok())
        .filter(|prefix| seen.insert(prefix.clone()))
        .filter_map(|prefix| {
            let candidate = LauncherConfig {
                wine_prefix: Some(prefix.clone()),
                official_launcher: None,
                ..config.clone()
            };
            let boot = candidate.wine_boot().ok()?;
            let game = boot
                .parent()
                .and_then(Path::parent)
                .is_some_and(install::has_game);
            Some(WineInstallation { prefix, boot, game })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::install::SteamFiles;
    use std::{os::unix::fs::PermissionsExt, process::Command};

    #[test]
    fn finds_secondary_flatpak_trial_and_named_wine_prefixes() {
        let name = "setup::tests::finds_secondary_flatpak_trial_and_named_wine_prefixes";
        if env::var_os("AETHERGATE_SETUP_FIXTURE").is_none() {
            let root = tempfile::tempdir().unwrap();
            let fixture = root.path();
            let bin = fixture.join("bin");
            fs::create_dir(&bin).unwrap();
            let output = Command::new(env::current_exe().unwrap())
                .args(["--exact", name, "--nocapture"])
                .env_clear()
                .env("AETHERGATE_SETUP_FIXTURE", "1")
                .env("HOME", fixture)
                .env("PATH", bin)
                .env("WINEPREFIX", fixture.join("custom-prefix"))
                .current_dir(fixture)
                .output()
                .unwrap();
            assert!(
                output.status.success(),
                "{}",
                String::from_utf8_lossy(&output.stderr)
            );
            return;
        }

        fn script(path: &Path, contents: &str) {
            fs::write(path, format!("#!/bin/sh\n{contents}\n")).unwrap();
            fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
        }

        let root = env::current_dir().unwrap();
        for binary in [
            "steam",
            "wine",
            "xivlauncher-core",
            "xivlauncher-core-aethergate",
        ] {
            script(&root.join("bin").join(binary), "exit 99");
        }
        script(
            &root.join("bin/flatpak"),
            "test \"$3\" = com.valvesoftware.Steam || exit 1\nprintf '%s\\n' app/com.valvesoftware.Steam/x86_64/stable",
        );
        let steam = root.join(".var/app/com.valvesoftware.Steam/.local/share/Steam");
        fs::create_dir_all(steam.join("steamapps")).unwrap();
        let library = root.join("secondary library");
        fs::write(
            steam.join("steamapps/libraryfolders.vdf"),
            format!(
                r#""libraryfolders" {{ "1" {{ "path" "{}" }} }}"#,
                library.display()
            ),
        )
        .unwrap();
        let game = library.join("steamapps/common/Trial");
        fs::create_dir_all(game.join("game")).unwrap();
        fs::write(game.join("game/ffxiv_dx11.exe"), "").unwrap();
        fs::write(
            library.join("steamapps/appmanifest_312060.acf"),
            r#""AppState" { "appid" "312060" "installdir" "Trial" }"#,
        )
        .unwrap();
        let proton = library.join("steamapps/common/Proton 10");
        fs::create_dir(&proton).unwrap();
        fs::write(proton.join("proton"), "").unwrap();

        let client = "drive_c/Program Files (x86)/SquareEnix/FINAL FANTASY XIV Online";
        let prefixes = [
            root.join("custom-prefix"),
            root.join(".local/share/wineprefixes/ffxiv"),
        ];
        for prefix in &prefixes {
            let directory = prefix.join(client);
            fs::create_dir_all(directory.join("boot")).unwrap();
            fs::write(directory.join("boot/ffxivboot64.exe"), "").unwrap();
        }
        let standalone = prefixes[1].join(client).join("game");
        fs::create_dir_all(&standalone).unwrap();
        fs::write(standalone.join("ffxiv_dx11.exe"), "").unwrap();

        let config = LauncherConfig {
            steam_trial: true,
            ..LauncherConfig::default()
        };
        let detection = Detection::scan(&config);
        assert!(detection.native.available && detection.flatpak.available);
        assert!(detection.flatpak.proton && !detection.native.proton);
        assert_eq!(detection.flatpak.entries[1].games, [game]);
        assert!(detection.flatpak.entries[0].games.is_empty());
        assert_eq!(detection.recommend_client(&config), SteamClient::Flatpak);
        assert!(detection.wine && detection.companion);
        assert_eq!(detection.xivlauncher, Some("Native XIVLauncher.Core"));
        assert_eq!(detection.wine_installations.len(), 2);
        assert_eq!(detection.wine_installations[0].prefix, prefixes[0]);
        assert!(detection.wine_installations[1].game);

        // Auto resolves to native Steam. Only the Flatpak has the secondary trial.
        let native = root.join(".local/share/Steam/steamapps");
        fs::create_dir_all(native.join("common/Full/game")).unwrap();
        fs::write(native.join("common/Full/game/ffxiv.exe"), "").unwrap();
        fs::write(native.join("common/Full/game/ffxivgame.ver"), "2026.01").unwrap();
        fs::write(
            native.join("appmanifest_39210.acf"),
            r#""AppState" { "appid" "39210" "installdir" "Full" }"#,
        )
        .unwrap();
        let mut route = config.clone();
        assert_eq!(
            install::inspect(&route).steam,
            Some(SteamFiles::OtherEdition)
        );
        route.steam_trial = false;
        let full = install::inspect(&route);
        assert_eq!(full.steam, Some(SteamFiles::Found));
        assert_eq!(full.version.as_deref(), Some("2026.01"));
        route.steam_client = SteamClient::Flatpak;
        let mismatch = install::inspect(&route);
        assert_eq!(mismatch.steam, Some(SteamFiles::OtherEdition));
        assert_eq!(mismatch.version, None);
        route.steam_trial = true;
        assert_eq!(install::inspect(&route).steam, Some(SteamFiles::Found));

        route.steam_client = SteamClient::Auto;
        route.steam_command = root.join("bin/steam");
        assert_eq!(install::inspect(&route).steam, Some(SteamFiles::Unknown));
        fs::remove_file(root.join("bin/steam")).unwrap();
        assert_eq!(install::inspect(&config).steam, Some(SteamFiles::Found));
        route.steam_client = SteamClient::Native;
        assert_eq!(install::inspect(&route).steam, Some(SteamFiles::Unknown));

        let windows = LauncherConfig {
            edition: Edition::Windows,
            ..config
        };
        assert_eq!(detection.recommend_engine(&windows), Engine::Official);
        assert!(detection.wine_boot.unwrap().starts_with(&prefixes[0]));
        assert_eq!(install::inspect(&windows).steam, None);
    }
}
