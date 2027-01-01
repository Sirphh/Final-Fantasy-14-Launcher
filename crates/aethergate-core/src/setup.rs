//! First-run policy and reviewed setup changes. Frontends own wizard navigation.
mod skip;
pub use skip::{remember_skip, skipped};

#[cfg(unix)]
pub mod companion;
#[cfg(unix)]
mod linux;
#[cfg(unix)]
pub use linux::{Detection, WineInstallation};

use crate::{LauncherConfig, artwork};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Engine {
    Official,
    External,
    #[cfg(unix)]
    Integrated,
}

impl Engine {
    pub fn selected(config: &LauncherConfig) -> Self {
        #[cfg(unix)]
        if config.uses_integrated_sign_in() {
            return Self::Integrated;
        }
        if config.native_backend {
            Self::External
        } else {
            Self::Official
        }
    }

    pub fn apply(self, config: &mut LauncherConfig) {
        config.native_backend = self != Self::Official;
        config.integrated_login = match self {
            Self::Official | Self::External => false,
            #[cfg(unix)]
            Self::Integrated => true,
        };
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Official => "Official launcher",
            Self::External if cfg!(windows) => "XIVLauncher",
            Self::External => "External XIVLauncher.Core",
            #[cfg(unix)]
            Self::Integrated => "Integrated sign-in",
        }
    }
}

#[derive(Copy, Clone, PartialEq, Eq)]
pub enum PathField {
    Boot,
    Setup,
    Prefix,
    Artwork,
}
impl PathField {
    pub fn prompt(self) -> &'static str {
        match self {
            Self::Boot => "Choose ffxivboot.exe or ffxivboot64.exe",
            Self::Setup => "Choose the downloaded FFXIV setup .exe",
            Self::Prefix => "Choose a Wine prefix folder",
            Self::Artwork => "Choose a PNG or JPEG for the Home background",
        }
    }
    pub fn path(self, cfg: &LauncherConfig) -> Option<&Path> {
        match self {
            Self::Boot => cfg.official_launcher.as_deref(),
            Self::Setup => cfg.official_installer.as_deref(),
            Self::Prefix => cfg.wine_prefix.as_deref(),
            Self::Artwork => cfg.custom_artwork.as_deref(),
        }
    }
    pub fn set(self, cfg: &mut LauncherConfig, path: Option<PathBuf>) {
        match self {
            Self::Boot => cfg.official_launcher = path,
            Self::Setup => cfg.official_installer = path,
            Self::Prefix => cfg.wine_prefix = path,
            Self::Artwork => cfg.custom_artwork = path,
        }
    }

    /// Check a file chooser result on a worker. Artwork is decoded once so
    /// the consumer can reuse the picture and its accent for the first frame.
    pub fn validate(self, path: &Path) -> Result<Option<artwork::Custom>, String> {
        match self {
            Self::Artwork => artwork::load_custom(path).map(Some),
            _ if !path.is_absolute() => Err(self.prompt().into()),
            Self::Prefix if path.is_dir() => Ok(None),
            Self::Boot if path.is_file() && crate::is_boot(path) => Ok(None),
            Self::Setup if path.is_file() && crate::is_setup(path) => Ok(None),
            _ => Err(self.prompt().into()),
        }
    }

    /// Picking a different prefix during setup must trigger fresh boot
    /// detection. Ordinary settings allow a separately configured executable.
    pub fn set_in_draft(self, draft: &mut LauncherConfig, path: PathBuf) {
        self.set(draft, Some(path));
        if self == Self::Prefix {
            draft.official_launcher = None;
        }
    }
}

pub struct Startup {
    pub config: LauncherConfig,
    pub first_run: bool,
    /// A skipped first run can have defaults in memory but no file on disk.
    pub has_config: bool,
}

/// Never treat an unreadable or malformed file as a new installation.
pub fn startup() -> Result<Startup, String> {
    let saved = LauncherConfig::try_load_existing()?;
    Ok(Startup {
        has_config: saved.is_some(),
        first_run: saved.is_none() && !skipped(),
        config: saved.unwrap_or_default(),
    })
}

/// Commit a preference edit or a reviewed setup draft. The original snapshot is checked
/// under the configuration lock, including the absence of a file on first run.
pub async fn save(
    original: Option<LauncherConfig>,
    draft: LauncherConfig,
) -> std::io::Result<LauncherConfig> {
    blocking::unblock(move || {
        draft.save_setup(original.as_ref())?;
        #[cfg(unix)]
        if let Some(original) = original {
            companion::remove_replaced(&original.companion_command, &draft.companion_command);
        }
        Ok(draft)
    })
    .await
}

/// Check the selected native Windows launcher without starting it.
#[cfg(windows)]
pub async fn detect_launcher(draft: LauncherConfig) -> Result<std::path::PathBuf, String> {
    blocking::unblock(move || {
        crate::build_command(&draft, crate::play_mode(&draft)).map(|plan| plan.program)
    })
    .await
}
