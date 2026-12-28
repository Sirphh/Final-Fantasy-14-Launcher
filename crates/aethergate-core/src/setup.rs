//! First-run policy and reviewed setup changes. Frontends own wizard navigation.
mod skip;
pub use skip::{remember_skip, skipped};

#[cfg(unix)]
pub mod companion;
#[cfg(unix)]
mod linux;
#[cfg(unix)]
pub use linux::{Detection, Engine, WineInstallation};

use crate::LauncherConfig;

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
    blocking::unblock(move || draft.save_setup(original.as_ref()).map(|()| draft)).await
}

/// Check the selected native Windows launcher without starting it.
#[cfg(windows)]
pub async fn detect_launcher(draft: LauncherConfig) -> Result<std::path::PathBuf, String> {
    blocking::unblock(move || {
        crate::build_command(&draft, crate::play_mode(&draft)).map(|plan| plan.program)
    })
    .await
}
