use std::{
    collections::BTreeMap,
    env,
    ffi::OsString,
    fs,
    io::{self, Write},
    num::NonZeroU32,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::atomic::{AtomicU64, Ordering},
};

use serde::{Deserialize, Serialize};

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::WindowsChild;

#[cfg(unix)]
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};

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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Edition {
    Steam,
    Windows,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SteamClient {
    #[default]
    Auto,
    Native,
    Flatpak,
}

impl SteamClient {
    fn is_auto(&self) -> bool {
        *self == Self::Auto
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Theme {
    Light,
    #[default]
    Dark,
    OledBlack,
    DeepBlue,
    EmeraldGreen,
    VibrantOrange,
    Amethyst,
    Crimson,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ExpansionArtwork {
    Endwalker,
    Shadowbringers,
    Dawntrail,
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Characters {
    pub saved: Vec<NonZeroU32>,
    pub selected: Option<NonZeroU32>,
    pub show_on_home: bool,
}

impl Characters {
    fn is_default(&self) -> bool {
        self == &Self::default()
    }

    pub fn primary(&self) -> Option<NonZeroU32> {
        self.saved.first().copied()
    }

    pub fn current(&self) -> Option<NonZeroU32> {
        self.selected
            .filter(|id| self.saved.contains(id))
            .or_else(|| self.primary())
    }

    pub fn add(&mut self, id: NonZeroU32) {
        if !self.saved.contains(&id) {
            self.saved.push(id);
        }
        self.selected = Some(id);
    }

    pub fn make_primary(&mut self, id: NonZeroU32) {
        if let Some(index) = self.saved.iter().position(|saved| *saved == id) {
            self.selected = self.current();
            self.saved[..=index].rotate_right(1);
        }
    }

    pub fn remove(&mut self, id: NonZeroU32) {
        self.saved.retain(|saved| *saved != id);
        self.selected = self.current();
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LauncherConfig {
    pub theme: Theme,
    pub automatic_update_checks: bool,
    #[serde(skip_serializing_if = "is_true")]
    pub close_on_game_start: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub minimize_on_game_start: bool,
    #[serde(skip_serializing_if = "is_true")]
    pub restore_on_game_exit: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub artwork: Option<ExpansionArtwork>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub custom_artwork: Option<PathBuf>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub rotate_artwork: bool,
    /// Size of the interface in percent.
    #[serde(skip_serializing_if = "is_full_size")]
    pub interface_size: u16,
    pub edition: Edition,
    pub steam_trial: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub windows_trial: bool,
    #[serde(skip_serializing_if = "SteamClient::is_auto")]
    pub steam_client: SteamClient,
    pub native_backend: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub integrated_login: bool,
    #[serde(skip_serializing_if = "default_companion_command")]
    pub companion_command: PathBuf,
    pub steam_command: PathBuf,
    pub wine_command: PathBuf,
    pub official_launcher: Option<PathBuf>,
    pub official_installer: Option<PathBuf>,
    pub wine_prefix: Option<PathBuf>,
    #[serde(skip_serializing_if = "Characters::is_default")]
    pub characters: Characters,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pinned_world: Option<String>,
}

const COMPANION_COMMAND: &str = "xivlauncher-core-aethergate";

fn is_true(value: &bool) -> bool {
    *value
}

fn is_full_size(percent: &u16) -> bool {
    *percent == 100
}

fn default_companion_command(path: &Path) -> bool {
    path == Path::new(COMPANION_COMMAND)
}

impl Default for LauncherConfig {
    fn default() -> Self {
        Self {
            theme: Theme::default(),
            automatic_update_checks: true,
            close_on_game_start: true,
            minimize_on_game_start: false,
            restore_on_game_exit: true,
            artwork: None,
            custom_artwork: None,
            rotate_artwork: false,
            interface_size: 100,
            edition: Edition::Steam,
            steam_trial: false,
            windows_trial: false,
            steam_client: SteamClient::Auto,
            native_backend: false,
            integrated_login: false,
            companion_command: PathBuf::from(COMPANION_COMMAND),
            steam_command: PathBuf::from("steam"),
            wine_command: PathBuf::from("wine"),
            official_launcher: None,
            official_installer: None,
            wine_prefix: None,
            characters: Characters::default(),
            pinned_world: None,
        }
    }
}

fn private_file() -> fs::OpenOptions {
    let mut options = fs::OpenOptions::new();
    options.write(true);
    #[cfg(unix)]
    options.mode(0o600);
    options
}

impl LauncherConfig {
    /// Compatibility loader. New callers should surface `try_load` errors instead.
    pub fn load() -> Self {
        Self::try_load().unwrap_or_default()
    }

    /// A missing file means first run. Read or parse failures are not first run.
    pub fn try_load() -> Result<Self, String> {
        Self::try_load_existing().map(Option::unwrap_or_default)
    }

    pub fn try_load_existing() -> Result<Option<Self>, String> {
        let path = config_path().map_err(|e| e.to_string())?;
        Self::read_at(&path).map_err(|e| format!("Could not load {}: {e}", path.display()))
    }

    fn read_at(path: &Path) -> io::Result<Option<Self>> {
        Self::read_settings_text(path)?
            .as_deref()
            .map(Self::parse)
            .transpose()
    }

    fn parse(text: &str) -> io::Result<Self> {
        let mut config: Self = toml::from_str(text).map_err(|e: toml::de::Error| {
            io::Error::new(io::ErrorKind::InvalidData, e.message().to_owned())
        })?;
        let mut seen = std::collections::HashSet::new();
        config.characters.saved.retain(|id| seen.insert(*id));
        Ok(config)
    }

    fn read_settings_text(path: &Path) -> io::Result<Option<String>> {
        match fs::read_to_string(path) {
            Ok(text) => Ok(Some(text)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => match fs::symlink_metadata(path) {
                Err(entry_error) if entry_error.kind() == io::ErrorKind::NotFound => Ok(None),
                _ => Err(e),
            },
            Err(e) => Err(e),
        }
    }

    pub fn save(&self) -> io::Result<()> {
        self.save_checked(None)
    }

    /// Confirm the configuration reviewed in setup is still the one on disk.
    pub fn save_setup(&self, original: Option<&Self>) -> io::Result<()> {
        self.save_checked(Some(original))
    }

    fn save_checked(&self, expected: Option<Option<&Self>>) -> io::Result<()> {
        let path = config_path()?;
        let parent = path
            .parent()
            .ok_or_else(|| io::Error::other("No config directory"))?;
        fs::create_dir_all(parent)?;
        let lock = private_file()
            .create(true)
            .truncate(false)
            .open(parent.join(".config.lock"))?;
        lock.lock()?;
        // Even a legacy load() that returned defaults must not discard invalid settings.
        let (existing_text, current) = Self::read_settings_text(&path)
            .and_then(|text| {
                let parsed = text.as_deref().map(Self::parse).transpose()?;
                Ok((text, parsed))
            })
            .map_err(|e| {
                io::Error::new(
                    e.kind(),
                    format!("Refusing to replace {}: {e}", path.display()),
                )
            })?;
        if expected.is_some_and(|expected| expected != current.as_ref()) {
            return Err(io::Error::other(
                "Settings changed on disk. Reopen the setup wizard to review the latest settings.",
            ));
        }
        let text = match (expected.flatten(), existing_text) {
            (Some(original), Some(text)) => self.edit_setup_settings(original, &text)?,
            _ => toml::to_string_pretty(self).map_err(io::Error::other)?,
        };
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let (tmp, mut file) = loop {
            let seq = NEXT.fetch_add(1, Ordering::Relaxed);
            let tmp = parent.join(format!(".config.{}.{seq}.tmp", std::process::id()));
            match private_file().create_new(true).open(&tmp) {
                Ok(file) => break (tmp, file),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            }
        };
        let publish = file
            .write_all(text.as_bytes())
            .and_then(|()| file.sync_all())
            .and_then(|()| {
                drop(file);
                if expected == Some(None) {
                    fs::hard_link(&tmp, &path)
                } else {
                    fs::rename(&tmp, &path)
                }
            });
        let _ = fs::remove_file(tmp);
        publish?;
        #[cfg(unix)]
        fs::File::open(parent)?.sync_all()?;
        Ok(())
    }

    fn edit_setup_settings(&self, original: &Self, text: &str) -> io::Result<String> {
        let before = toml::Table::try_from(original).map_err(io::Error::other)?;
        let after = toml::Table::try_from(self).map_err(io::Error::other)?;
        let updated = toml_edit::ser::to_document(self).map_err(io::Error::other)?;
        let mut document = text
            .parse::<toml_edit::DocumentMut>()
            .map_err(io::Error::other)?;
        // Edit only the reviewed fields so comments and unfamiliar preferences survive.
        for (key, value) in &after {
            if before.get(key) != Some(value) {
                let mut item = updated[key].clone();
                if let (Some(previous), Some(replacement)) = (
                    document.get(key).and_then(toml_edit::Item::as_value),
                    item.as_value_mut(),
                ) {
                    *replacement.decor_mut() = previous.decor().clone();
                }
                document[key] = item;
            }
        }
        for key in before.keys().filter(|key| !after.contains_key(*key)) {
            document.remove(key);
        }
        Ok(document.to_string())
    }
}

#[cfg(windows)]
pub fn config_path() -> io::Result<PathBuf> {
    env::var_os("APPDATA")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .map(|p| p.join("ffxiv-native-launcher/config.toml"))
        .ok_or_else(|| io::Error::other("APPDATA must be an absolute directory"))
}

#[cfg(unix)]
pub fn config_path() -> std::io::Result<PathBuf> {
    if let Some(config_home) = std::env::var_os("XDG_CONFIG_HOME") {
        return Ok(PathBuf::from(config_home)
            .join("ffxiv-native-launcher")
            .join("config.toml"));
    }

    let home = std::env::var_os("HOME")
        .ok_or_else(|| std::io::Error::other("HOME and XDG_CONFIG_HOME are unset"))?;
    Ok(PathBuf::from(home)
        .join(".config")
        .join("ffxiv-native-launcher")
        .join("config.toml"))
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
        self.command(stdin)
            .spawn()
            .map_err(|e| format!("Could not start {}: {e}", self.program.display()))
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

pub(crate) fn resolve_program(program: &Path) -> Result<PathBuf, String> {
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
        self.steam_client == SteamClient::Auto && self.steam_command != Path::new("steam")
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

#[cfg(test)]
mod tests {
    use super::{ExpansionArtwork, LauncherConfig, Theme};
    use std::path::PathBuf;

    #[test]
    fn launcher_settings_round_trip_as_toml() {
        let config = LauncherConfig {
            theme: Theme::EmeraldGreen,
            artwork: Some(ExpansionArtwork::Shadowbringers),
            custom_artwork: Some(PathBuf::from("/home/player/Wallpapers/FFXIV.png")),
            rotate_artwork: true,
            official_launcher: Some(PathBuf::from("/games/ffxiv/boot/ffxivboot.exe")),
            wine_prefix: Some(PathBuf::from("/games/prefix")),
            ..LauncherConfig::default()
        };
        let encoded = toml::to_string(&config).unwrap();
        let decoded: LauncherConfig = toml::from_str(&encoded).unwrap();
        assert_eq!(decoded, config);
    }

    #[test]
    fn keeps_legacy_appearance_choices() {
        let light: LauncherConfig =
            toml::from_str("theme = \"Light\"\nartwork = \"Dawntrail\"\nrotate_artwork = true")
                .unwrap();
        assert_eq!(light.theme, Theme::Light);
        assert_eq!(light.artwork, Some(ExpansionArtwork::Dawntrail));
        assert!(light.rotate_artwork);
        assert_eq!(light.custom_artwork, None);

        let dark: LauncherConfig = toml::from_str("theme = \"Dark\"").unwrap();
        assert_eq!(dark, LauncherConfig::default());
    }
}
