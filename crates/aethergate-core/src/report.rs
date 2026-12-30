//! Only project allowlisted facts into clipboard text. No logs, environment
//! dump, command arguments, raw settings, arbitrary filenames or error strings.
use crate::{Edition, LauncherConfig, SteamClient};
#[cfg(unix)]
use crate::{
    install,
    update::{
        self, Package,
        desktop::{self, Shortcut},
    },
};
use crate::{
    interface::Interface,
    session::Session,
    update::{INSTALLED_VERSION, Installation},
};
#[cfg(unix)]
use std::path::{Path, PathBuf};

pub struct LaunchReport {
    interface: Interface,
    #[cfg(unix)]
    package: Option<Package>,
    #[cfg(unix)]
    image: Option<PathBuf>,
    client: Option<SteamClient>,
    edition: &'static str,
    stage: &'static str,
    failed: bool,
}

impl LaunchReport {
    pub fn new(
        cfg: &LauncherConfig,
        _installation: &Installation,
        session: Session,
        last_stage: Session,
    ) -> Self {
        Self {
            interface: Interface::running(),
            #[cfg(unix)]
            package: _installation.package(),
            #[cfg(unix)]
            image: match _installation {
                Installation::AppImage(Ok(target)) => Some(target.path.clone()),
                _ => None,
            },
            client: (!cfg.uses_custom_steam()).then_some(cfg.steam_client),
            edition: match cfg.edition {
                Edition::Steam if cfg.steam_trial => "Steam Free Trial",
                Edition::Steam => "Steam Full Game",
                Edition::Windows if cfg.windows_trial => "Windows Free Trial",
                Edition::Windows => "Windows Full Game",
            },
            stage: if session == Session::Failed {
                last_stage.stage()
            } else {
                session.stage()
            },
            failed: session == Session::Failed,
        }
    }

    #[cfg(windows)]
    pub fn collect(self) -> String {
        let steam = if self.client.is_none() {
            "Custom"
        } else if SteamClient::Auto.command().is_ok() {
            "Steam for Windows"
        } else {
            "Unavailable"
        };
        format!(
            "Aethergate {INSTALLED_VERSION}\nInterface: {}\nPackage: Windows .exe\nSteam client: {steam}\nSelected edition: {}\nLast launch stage: {}{}",
            self.interface.label(),
            self.edition,
            self.stage,
            if self.failed { " (failed)" } else { "" }
        )
    }

    #[cfg(unix)]
    pub fn collect(mut self) -> String {
        // An AppImage can be identifiable even if it isn't updatable.
        if self.package == Some(Package::AppImage) && self.image.is_none() {
            self.image = update::appimage_path().and_then(Result::ok);
        }
        let home = std::env::var_os("HOME").map(PathBuf::from);
        self.render(home.as_deref(), desktop::shortcut_target())
    }

    #[cfg(unix)]
    fn render(&self, home: Option<&Path>, shortcut: Shortcut) -> String {
        let package = match self.package {
            Some(Package::AppImage) => "AppImage",
            Some(Package::Deb) => "deb",
            Some(Package::Rpm) => "rpm",
            None => "Other / unpackaged",
        };
        let client = match self.client {
            None => "Custom",
            Some(SteamClient::Native) => "Native",
            Some(SteamClient::Flatpak) => "Flatpak",
            Some(SteamClient::Auto) => match SteamClient::Auto.command() {
                Ok(plan) if install::is_flatpak(&plan) => "Flatpak (automatic)",
                Ok(_) => "Native (automatic)",
                Err(_) => "Unknown (automatic)",
            },
        };
        let image = match &self.image {
            Some(path) => redacted(path, home),
            None if self.package == Some(Package::AppImage) => "Unavailable".into(),
            None => "Not applicable".into(),
        };
        let matches = match (&self.image, &shortcut) {
            (Some(image), Shortcut::Target(target)) => {
                if image == target || target.canonicalize().is_ok_and(|path| path == *image) {
                    "Yes"
                } else {
                    "No"
                }
            }
            _ => "Unknown",
        };
        let shortcut = match shortcut {
            Shortcut::Target(path) => redacted(&path, home),
            Shortcut::Missing => "No owned shortcut".into(),
            Shortcut::Unavailable => "Unavailable".into(),
        };
        format!(
            "Aethergate {INSTALLED_VERSION}\nInterface: {}\nPackage: {package}\n\
             AppImage target: {image}\nAethergate shortcut target: {shortcut}\n\
             Targets match: {matches}\nSteam client: {client}\nSelected edition: {}\n\
             Last launch stage: {}{}",
            self.interface.label(),
            self.edition,
            self.stage,
            if self.failed { " (failed)" } else { "" }
        )
    }
}

#[cfg(unix)]
fn redacted(path: &Path, home: Option<&Path>) -> String {
    // Never echo even the basename. Files and directories can be renamed to
    // account identifiers or include control characters.
    let directory = match home.and_then(|home| path.strip_prefix(home).ok()) {
        Some(relative) if relative.starts_with("Applications") => "~/Applications/…",
        Some(relative) if relative.starts_with("Downloads") => "~/Downloads/…",
        Some(_) => "~/…",
        None => "<redacted>",
    };
    let name = match path.file_name().and_then(|name| name.to_str()) {
        Some("Aethergate.AppImage") => "Aethergate.AppImage",
        Some("previous.AppImage") => "previous.AppImage",
        _ if path.extension().is_some_and(|ext| ext == "AppImage") => "<redacted>.AppImage",
        _ => "<redacted>",
    };
    format!("{directory}/{name}")
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn report_excludes_arbitrary_paths_commands_and_session_text() {
        let home = Path::new("/home/private-user");
        let cfg = LauncherConfig {
            steam_command: "/home/private-user/password=secret".into(),
            companion_command: "token=private".into(),
            steam_trial: true,
            ..Default::default()
        };
        let mut report = LaunchReport::new(
            &cfg,
            &Installation::AppImage(Err("secret".into())),
            Session::Failed,
            Session::HandedOff("OTP 123456", Instant::now()),
        );
        report.image = Some(home.join("Applications/secret/private-user-123456.AppImage"));
        let output = report.render(
            Some(home),
            Shortcut::Target("/mnt/private-user/secret\nOTP 123456.AppImage".into()),
        );
        assert_eq!(
            output,
            format!(
                "Aethergate {INSTALLED_VERSION}\nInterface: Standard\nPackage: AppImage\nAppImage target: ~/Applications/…/<redacted>.AppImage\nAethergate shortcut target: <redacted>/<redacted>.AppImage\nTargets match: No\nSteam client: Custom\nSelected edition: Steam Free Trial\nLast launch stage: Handed off to external launcher (failed)"
            )
        );
    }

    #[test]
    fn compares_original_targets_before_redacting_and_handles_missing_data() {
        let cfg = LauncherConfig {
            steam_client: SteamClient::Flatpak,
            ..Default::default()
        };
        let mut report = LaunchReport::new(
            &cfg,
            &Installation::AppImage(Err(String::new())),
            Session::SteamUnconfirmed,
            Session::StartingLauncher,
        );
        let target = PathBuf::from("/home/alice/one.AppImage");
        report.image = Some(target.clone());
        let same = report.render(None, Shortcut::Target(target));
        assert!(same.contains("Targets match: Yes"));
        assert!(same.contains("Steam client: Flatpak"));
        assert!(same.contains("Game start not confirmed"));
        let other = report.render(None, Shortcut::Target("/home/alice/two.AppImage".into()));
        assert!(other.contains("Targets match: No"));
        assert!(!other.contains("alice"));
        for missing in [Shortcut::Missing, Shortcut::Unavailable] {
            assert!(
                report
                    .render(None, missing)
                    .contains("Targets match: Unknown")
            );
        }
    }
}
