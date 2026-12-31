use std::{
    collections::BTreeMap,
    env,
    ffi::OsString,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use crate::{Edition, LauncherConfig, SteamClient};

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::WindowsChild;

#[cfg(unix)]
use std::{fs, os::unix::fs::PermissionsExt};

#[cfg(unix)]
const STEAM_APP: &str = "com.valvesoftware.Steam";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaunchMode {
    Steam,
    Native,
    Official,
    Installer,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandSpec {
    pub program: PathBuf,
    pub args: Vec<OsString>,
    pub env: BTreeMap<OsString, OsString>,
    pub current_dir: Option<PathBuf>,
}

/// Select the saved external route, including the fallback for integrated login.
pub fn play_mode(cfg: &LauncherConfig) -> LaunchMode {
    if cfg.native_backend {
        LaunchMode::Native
    } else if cfg.edition == Edition::Steam {
        LaunchMode::Steam
    } else {
        LaunchMode::Official
    }
}

impl CommandSpec {
    pub(crate) fn new(program: PathBuf) -> Self {
        Self {
            program,
            args: Vec::new(),
            env: BTreeMap::new(),
            current_dir: None,
        }
    }

    /// Pass each argument unchanged, even when paths contain shell characters or spaces.
    #[cfg(unix)]
    pub fn spawn(&self) -> Result<std::process::Child, String> {
        self.spawn_with_stdin(Stdio::null())
    }

    #[cfg(unix)]
    pub(crate) fn spawn_with_stdin(&self, stdin: Stdio) -> Result<std::process::Child, String> {
        let mut command = self.command(stdin);
        // Any child forked while a new executable was being written briefly inherits the
        // open file, and Linux refuses to run it until that child calls exec.
        for _ in 0..50 {
            match command.spawn() {
                Err(e) if e.kind() == std::io::ErrorKind::ExecutableFileBusy => {
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
                result => return result.map_err(|e| self.start_error(e)),
            }
        }
        command.spawn().map_err(|e| self.start_error(e))
    }

    #[cfg(unix)]
    fn start_error(&self, error: std::io::Error) -> String {
        format!("Could not start {}: {error}", self.program.display())
    }

    fn command(&self, stdin: Stdio) -> Command {
        let mut cmd = Command::new(&self.program);
        cmd.args(&self.args).envs(&self.env).stdin(stdin);
        if let Some(dir) = &self.current_dir {
            cmd.current_dir(dir);
        }
        cmd
    }
}

#[cfg(windows)]
fn is_executable(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
        && path.is_file()
}

#[cfg(unix)]
fn is_executable(path: &Path) -> bool {
    fs::metadata(path).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

fn on_path(name: &Path) -> Option<PathBuf> {
    #[cfg(windows)]
    let name = if name.extension().is_none() {
        name.with_extension("exe")
    } else {
        name.to_owned()
    };
    env::split_paths(&env::var_os("PATH")?)
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join(name.as_os_str()))
        .find(|path| is_executable(path))
}

/// Find a program by its absolute path or its name on PATH.
pub fn resolve_program(program: &Path) -> Result<PathBuf, String> {
    if program.is_absolute() {
        if is_executable(program) {
            return Ok(program.to_owned());
        }
    } else if program.file_name() == Some(program.as_os_str())
        && let Some(path) = on_path(program)
    {
        return Ok(path);
    }
    Err(format!(
        "Cannot run '{}'. Select an executable file by absolute path or a command on PATH.",
        program.display()
    ))
}

#[cfg(unix)]
fn flatpak_app(app: &str) -> Result<Option<CommandSpec>, String> {
    if let Some(flatpak) = on_path(Path::new("flatpak")) {
        // `info` queries local installations, unlike `remote-info`. A runtime or a
        // similarly named app is not a launchable installation of this app.
        let output = Command::new(&flatpak)
            .args(["info", "--show-ref", app])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .map_err(|e| format!("Could not check {app} using {}: {e}", flatpak.display()))?;
        if output.status.success() {
            let reference = String::from_utf8_lossy(&output.stdout);
            let fields: Vec<_> = reference.trim().split('/').collect();
            if matches!(&fields[..], ["app", id, arch, branch] if *id == app && !arch.is_empty() && !branch.is_empty())
            {
                let mut plan = CommandSpec::new(flatpak);
                plan.args = vec!["run".into(), app.into()];
                return Ok(Some(plan));
            }
        }
    }
    Ok(None)
}

#[cfg(unix)]
fn installed_app(binary: &str, app: &str, hint: &str) -> Result<CommandSpec, String> {
    if let Some(path) = on_path(Path::new(binary)) {
        return Ok(CommandSpec::new(path));
    }
    if let Some(plan) = flatpak_app(app).map_err(|e| format!("{e}. {hint}"))? {
        return Ok(plan);
    }
    Err(format!(
        "No executable '{binary}' on PATH or confirmed Flatpak app '{app}'. {hint}"
    ))
}

#[cfg(windows)]
fn program_files() -> impl Iterator<Item = PathBuf> {
    ["ProgramFiles(x86)", "ProgramFiles"]
        .into_iter()
        .filter_map(env::var_os)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
}

#[cfg(windows)]
impl SteamClient {
    pub fn command(self) -> Result<CommandSpec, String> {
        // A custom Steam install can be on any drive. Ignore stale registry entries.
        let registered = windows_registry::CURRENT_USER
            .open(r"Software\Valve\Steam")
            .and_then(|key| key.get_string("SteamExe"))
            .ok()
            .map(PathBuf::from);
        registered
            .into_iter()
            .chain(program_files().map(|root| root.join("Steam/steam.exe")))
            .find(|path| path.is_absolute() && is_executable(path))
            .or_else(|| on_path(Path::new("steam.exe")))
            .map(CommandSpec::new)
            .ok_or_else(|| {
                "Install Steam or set steam_command to the full path of steam.exe in config.toml."
                    .into()
            })
    }
}

#[cfg(unix)]
impl SteamClient {
    /// Resolves the client without launching Steam or consulting the network.
    pub fn command(self) -> Result<CommandSpec, String> {
        const HINT: &str = "Install Steam or set steam_command in config.toml.";
        match self {
            Self::Auto => installed_app("steam", STEAM_APP, HINT),
            Self::Native => on_path(Path::new("steam"))
                .map(CommandSpec::new)
                .ok_or_else(|| "Install native Steam or select the Steam Flatpak.".into()),
            Self::Flatpak => flatpak_app(STEAM_APP)?
                .ok_or_else(|| "Install Steam from Flathub or select native Steam.".into()),
        }
    }
}

/// Synchronous planning: call off the UI thread (the local Flatpak probe may block).
/// The explicit mode selects the backend; edition/native_backend are saved UI preferences.
pub fn build_command(config: &LauncherConfig, mode: LaunchMode) -> Result<CommandSpec, String> {
    match mode {
        #[cfg(windows)]
        LaunchMode::Native if config.edition == Edition::Windows => env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .map(|p| p.join("XIVLauncher/XIVLauncher.exe"))
            .filter(|path| path.is_absolute() && is_executable(path))
            .or_else(|| on_path(Path::new("XIVLauncher.exe")))
            .map(CommandSpec::new)
            .ok_or_else(|| "Install XIVLauncher or choose Official in Game Settings.".into()),
        #[cfg(unix)]
        LaunchMode::Native if config.edition == Edition::Windows => {
            if let Some(path) = on_path(Path::new("xivlauncher-core")) {
                return Ok(CommandSpec::new(path));
            }
            installed_app(
                "xivlauncher",
                "dev.goats.xivlauncher",
                "Install XIVLauncher.Core or switch to the official engine in Settings.",
            )
        }
        // Steam accounts must launch the linked library entry. XLM is selected in Steam itself.
        LaunchMode::Steam | LaunchMode::Native => {
            let mut plan = config.steam_runner()?;
            plan.args
                .extend(["-applaunch".into(), config.steam_app_id().into()]);
            Ok(plan)
        }
        #[cfg(unix)]
        LaunchMode::Official | LaunchMode::Installer => wine_command(config, mode),
        #[cfg(windows)]
        LaunchMode::Official | LaunchMode::Installer => {
            let target = if mode == LaunchMode::Installer {
                config.installer()?
            } else {
                config.official_boot()?
            };
            let mut plan = CommandSpec::new(target);
            plan.current_dir = plan.program.parent().map(Path::to_owned);
            Ok(plan)
        }
    }
}

pub fn is_boot(path: &Path) -> bool {
    let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("");
    ["ffxivboot.exe", "ffxivboot64.exe"]
        .iter()
        .any(|n| name.eq_ignore_ascii_case(n))
}

pub fn is_setup(path: &Path) -> bool {
    let name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    name.starts_with("ffxivsetup") && name.ends_with(".exe")
}

fn detect_boot(folders: impl IntoIterator<Item = PathBuf>) -> Option<PathBuf> {
    for folder in folders {
        let root = folder.join("SquareEnix");
        for install in [
            "FINAL FANTASY XIV - A Realm Reborn",
            "FINAL FANTASY XIV Online",
        ] {
            for name in ["ffxivboot.exe", "ffxivboot64.exe"] {
                let candidate = root.join(install).join("boot").join(name);
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }
    None
}

impl LauncherConfig {
    fn steam_runner(&self) -> Result<CommandSpec, String> {
        if self.uses_custom_steam() {
            Ok(CommandSpec::new(resolve_program(&self.steam_command)?))
        } else {
            self.steam_client.command()
        }
    }

    /// Show Steam without sending another game launch request.
    pub fn open_steam_library(&self) -> Result<CommandSpec, String> {
        let mut plan = self.steam_runner()?;
        plan.args.push("steam://open/library".into());
        Ok(plan)
    }

    pub fn uses_custom_steam(&self) -> bool {
        self.steam_client == SteamClient::Auto && self.has_custom_steam_command()
    }

    pub fn has_custom_steam_command(&self) -> bool {
        self.steam_command != Path::new("steam")
    }

    pub fn uses_integrated_sign_in(&self) -> bool {
        cfg!(unix) && self.native_backend && self.integrated_login
    }

    pub fn steam_app_id(&self) -> &'static str {
        if self.steam_trial { "312060" } else { "39210" }
    }

    fn installer(&self) -> Result<PathBuf, String> {
        resolve_target(
            self.official_installer.clone(),
            "website installer (ffxivsetup.exe)",
            is_setup,
        )
    }

    pub fn official_boot(&self) -> Result<PathBuf, String> {
        #[cfg(windows)]
        let folders = program_files();
        #[cfg(unix)]
        let folders = {
            let drive = self.resolve_wine_prefix()?.join("drive_c");
            [
                drive.join("Program Files (x86)"),
                drive.join("Program Files"),
            ]
        };
        resolve_target(
            self.official_launcher
                .clone()
                .or_else(|| detect_boot(folders)),
            "installed boot executable (ffxivboot.exe or ffxivboot64.exe)",
            is_boot,
        )
    }
}

#[cfg(unix)]
impl LauncherConfig {
    fn resolve_wine_prefix(&self) -> Result<PathBuf, String> {
        let prefix = self
            .wine_prefix
            .clone()
            .or_else(|| env::var_os("WINEPREFIX").map(PathBuf::from))
            .or_else(|| env::var_os("HOME").map(|home| PathBuf::from(home).join(".wine")))
            .ok_or("Choose a Wine prefix in Settings (HOME is unset).")?;
        // Wine may create a fresh prefix on installation. Never create it while planning.
        if !prefix.is_absolute() || (prefix.exists() && !prefix.is_dir()) {
            return Err("Choose an absolute directory for the Wine prefix in Settings.".into());
        }
        Ok(prefix)
    }

    pub fn wine_boot(&self) -> Result<PathBuf, String> {
        self.official_boot()
    }

    pub fn wine_runner(&self) -> Result<PathBuf, String> {
        resolve_program(&self.wine_command).map_err(|e| format!("Wine: {e}"))
    }
}

fn resolve_target(
    target: Option<PathBuf>,
    expected: &str,
    accepts_name: fn(&Path) -> bool,
) -> Result<PathBuf, String> {
    let target = target.ok_or_else(|| format!("Choose the {expected} in Settings."))?;
    if !target.is_absolute() || !target.is_file() || !accepts_name(&target) {
        return Err(format!(
            "Choose an existing {expected} in Settings: {}",
            target.display()
        ));
    }
    Ok(target)
}

#[cfg(unix)]
fn wine_command(config: &LauncherConfig, mode: LaunchMode) -> Result<CommandSpec, String> {
    let prefix = config.resolve_wine_prefix()?;
    let target = if mode == LaunchMode::Installer {
        config.installer()?
    } else {
        config.official_boot()?
    };
    let mut plan = CommandSpec::new(config.wine_runner()?);
    plan.env
        .insert("WINEPREFIX".into(), prefix.into_os_string());
    plan.current_dir = target.parent().map(Path::to_owned);
    plan.args.push(target.into_os_string());
    Ok(plan)
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use std::{os::unix::fs::OpenOptionsExt, time::Duration};

    #[test]
    fn starting_a_program_waits_until_it_is_no_longer_open_for_writing() {
        let root = tempfile::tempdir().unwrap();
        let program = root.path().join("companion");
        fs::write(&program, "#!/bin/sh\nexit 7\n").unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        let writer = fs::File::options()
            .append(true)
            .custom_flags(libc::O_CLOEXEC)
            .open(&program)
            .unwrap();
        assert_eq!(
            Command::new(&program).spawn().unwrap_err().kind(),
            std::io::ErrorKind::ExecutableFileBusy
        );
        let release = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(60));
            drop(writer);
        });
        let mut child = CommandSpec::new(program).spawn().unwrap();
        release.join().unwrap();
        assert_eq!(child.wait().unwrap().code(), Some(7));
    }
}
