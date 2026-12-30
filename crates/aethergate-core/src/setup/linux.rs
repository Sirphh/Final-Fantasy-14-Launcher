use super::{Engine, companion};
use std::{
    collections::HashSet,
    env, fs,
    path::{Path, PathBuf},
};

use crate::{Edition, LaunchMode, LauncherConfig, SteamClient, build_command, integrated};

use crate::{
    files,
    install::{self, SteamSetup},
};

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

#[derive(Clone)]
pub struct WineInstallation {
    pub prefix: PathBuf,
    pub boot: PathBuf,
    pub game: bool,
}

impl WineInstallation {
    pub fn apply(&self, draft: &mut LauncherConfig) {
        draft.wine_prefix = Some(self.prefix.clone());
        draft.official_launcher = Some(self.boot.clone());
    }
}

impl Detection {
    pub async fn scan_async(config: LauncherConfig) -> Self {
        blocking::unblock(move || Self::scan(&config)).await
    }

    pub fn steam_entry(&self, draft: &LauncherConfig) -> &install::SteamEntry {
        &self.steam(draft.steam_client).entries[usize::from(draft.steam_trial)]
    }

    pub fn steam_available(&self, draft: &LauncherConfig) -> bool {
        if draft.uses_custom_steam() {
            self.custom_steam
        } else {
            self.steam(draft.steam_client).available
        }
    }

    /// Apply the proposed route to a draft only. Rescan after applying it.
    pub fn apply_recommendation(&self, draft: &mut LauncherConfig) {
        if draft.edition == Edition::Steam && (!draft.uses_custom_steam() || !self.custom_steam) {
            draft.steam_client = self.recommend_client(draft);
        }
        self.recommend_engine(draft).apply(draft);
        if draft.edition == Edition::Windows
            && Engine::selected(draft) == Engine::Official
            && self.wine_boot.is_none()
            && let Some(found) = self
                .wine_installations
                .iter()
                .find(|found| found.game)
                .or_else(|| self.wine_installations.first())
        {
            found.apply(draft);
        }
    }

    pub fn proton_ready(&self, draft: &LauncherConfig) -> bool {
        self.steam(draft.steam_client).proton && !self.steam_entry(draft).xlm_selected()
    }

    pub fn xlm_ready(&self, draft: &LauncherConfig) -> bool {
        let entry = self.steam_entry(draft);
        entry.xlm_selected() && entry.xlm.is_some()
    }

    pub fn ready(&self, draft: &LauncherConfig) -> bool {
        match (draft.edition, Engine::selected(draft)) {
            (Edition::Steam, Engine::Official) => {
                self.steam_available(draft) && self.proton_ready(draft)
            }
            (Edition::Steam, Engine::External) => {
                self.steam_available(draft) && self.xlm_ready(draft)
            }
            (Edition::Steam, Engine::Integrated) => {
                self.steam_available(draft)
                    && !draft.uses_custom_steam()
                    && self.steam_entry(draft).integrated
            }
            (Edition::Windows, Engine::Official) => self.wine && self.wine_boot.is_some(),
            (Edition::Windows, Engine::External) => self.xivlauncher.is_some(),
            (Edition::Windows, Engine::Integrated) => self.companion,
        }
    }

    pub fn supports_steam_bridge(&self, draft: &LauncherConfig) -> bool {
        self.native.available
            && !draft.uses_custom_steam()
            && !self.uses_flatpak(draft.steam_client)
    }

    /// Whether integrated sign-in finds a companion for this account.
    pub fn companion_installed(&self, draft: &LauncherConfig) -> bool {
        match draft.edition {
            Edition::Steam => self.steam_entry(draft).companion,
            Edition::Windows => self.companion,
        }
    }

    /// Select the component source and destination for review. A chosen folder replaces
    /// an installed companion. None means a folder is needed or nothing is missing.
    pub fn companion_request(
        &self,
        draft: &LauncherConfig,
        source: Option<&Path>,
    ) -> Option<companion::Request> {
        let target = self.companion_target(draft)?;
        let installed = self.companion_installed(draft);
        let source = match (source, draft.edition) {
            (Some(source), _) => Some(source.to_owned()),
            // An existing XLM companion can still lack the bridge or hook.
            (None, Edition::Steam) if installed => {
                if self.steam_entry(draft).integrated {
                    return None;
                }
                None
            }
            (None, Edition::Steam) => Some(self.companion_source.clone()?),
            (None, Edition::Windows) => return None,
        };
        Some(companion::Request {
            replaces: installed && source.is_some(),
            source,
            target,
            steam_trial: draft.steam_trial,
        })
    }

    pub fn companion_target(&self, draft: &LauncherConfig) -> Option<companion::Target> {
        match draft.edition {
            Edition::Windows => Some(companion::Target::Standalone),
            Edition::Steam if self.supports_steam_bridge(draft) => {
                let entry = self.steam_entry(draft);
                let xlm = entry.xlm.as_ref().filter(|_| entry.hook_supported)?;
                Some(companion::Target::Steam(xlm.clone()))
            }
            Edition::Steam => None,
        }
    }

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
        let custom_steam = config.has_custom_steam_command()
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
            } else if steam.available && self.xlm_ready(config) {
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
        home.map(|home| home.join(".wine")),
    ];
    let mut named: Vec<_> = files::xdg_directory("XDG_DATA_HOME", ".local/share")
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
        let name = "setup::linux::tests::finds_secondary_flatpak_trial_and_named_wine_prefixes";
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
        let mut detection = Detection::scan(&config);
        assert!(detection.native.available && detection.flatpak.available);
        assert!(detection.flatpak.proton && !detection.native.proton);
        assert_eq!(detection.flatpak.entries[1].games, [game]);
        assert!(detection.flatpak.entries[0].games.is_empty());
        assert_eq!(detection.recommend_client(&config), SteamClient::Flatpak);
        let mut draft = config.clone();
        detection.apply_recommendation(&mut draft);
        assert_eq!(draft.steam_client, SteamClient::Flatpak);
        assert_eq!(Engine::selected(&draft), Engine::Official);
        assert!(detection.ready(&draft));
        assert!(detection.companion_target(&draft).is_none());
        assert_eq!(config.steam_client, SteamClient::Auto);
        assert!(detection.supports_steam_bridge(&config));
        assert!(!detection.supports_steam_bridge(&draft));
        let xlm = root.join("xlm");
        let source = root.join("publish");
        detection.native.entries[1].xlm = Some(xlm.clone());
        assert!(
            detection
                .companion_request(&config, Some(&source))
                .is_none()
        );
        detection.native.entries[1].hook_supported = true;
        assert!(detection.companion_request(&config, None).is_none());
        let request = detection.companion_request(&config, Some(&source)).unwrap();
        assert!(request.target == companion::Target::Steam(xlm));
        assert!(request.steam_trial);
        assert_eq!(request.source, Some(source.clone()));
        assert!(!request.replaces);
        detection.native.entries[1].companion = true;
        let bridge = detection.companion_request(&config, None).unwrap();
        assert!(bridge.source.is_none());
        assert!(!bridge.replaces);
        let update = detection.companion_request(&config, Some(&source)).unwrap();
        assert!(update.replaces);
        assert_eq!(update.source, Some(source.clone()));
        detection.native.entries[1].integrated = true;
        assert!(detection.companion_request(&config, None).is_none());
        assert!(
            detection
                .companion_request(&config, Some(&source))
                .is_some()
        );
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
        assert!(detection.companion_request(&windows, None).is_none());
        let update = detection.companion_request(&windows, Some(&source));
        assert!(update.is_some_and(|request| request.replaces));
        assert!(detection.wine_boot.unwrap().starts_with(&prefixes[0]));
        assert_eq!(install::inspect(&windows).steam, None);
    }
}
