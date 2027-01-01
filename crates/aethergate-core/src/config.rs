use crate::{artwork::Artwork, interface::Interface};
use serde::{Deserialize, Serialize};
#[cfg(windows)]
use std::env;
#[cfg(unix)]
use std::os::unix::fs::OpenOptionsExt;
use std::{
    fs,
    io::{self, Write},
    num::NonZeroU32,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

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
    /// The other names are themes that Aethergate had up to 1.0.1.
    #[default]
    #[serde(
        alias = "DeepBlue",
        alias = "EmeraldGreen",
        alias = "VibrantOrange",
        alias = "Amethyst",
        alias = "Crimson"
    )]
    Dark,
    OledBlack,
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
    #[serde(skip_serializing_if = "Interface::is_standard")]
    pub interface: Interface,
    pub theme: Theme,
    pub automatic_update_checks: bool,
    #[serde(skip_serializing_if = "is_true")]
    pub close_on_game_start: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub minimize_on_game_start: bool,
    #[serde(skip_serializing_if = "is_true")]
    pub restore_on_game_exit: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub artwork: Option<Artwork>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub custom_artwork: Option<PathBuf>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub rotate_artwork: bool,
    /// Size of the interface in percent, from [`Self::SMALLEST_SIZE`] to [`Self::FULL_SIZE`].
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
    /// Leave the companion's saved login unused instead of signing in with it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub ask_for_account: bool,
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
    *percent == LauncherConfig::FULL_SIZE
}

fn default_companion_command(path: &Path) -> bool {
    path == Path::new(COMPANION_COMMAND)
}

impl Default for LauncherConfig {
    fn default() -> Self {
        Self {
            interface: Interface::Standard,
            theme: Theme::default(),
            automatic_update_checks: true,
            close_on_game_start: true,
            minimize_on_game_start: false,
            restore_on_game_exit: true,
            artwork: None,
            custom_artwork: None,
            rotate_artwork: false,
            interface_size: Self::FULL_SIZE,
            edition: Edition::Steam,
            steam_trial: false,
            windows_trial: false,
            steam_client: SteamClient::Auto,
            native_backend: false,
            integrated_login: false,
            ask_for_account: false,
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

/// Create a private file in the same folder, so that renaming it replaces the given one at once.
fn temporary_beside(path: &Path) -> io::Result<(PathBuf, fs::File)> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    loop {
        let seq = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!(".config.{}.{seq}.tmp", std::process::id());
        let path = path.with_file_name(name);
        match private_file().create_new(true).open(&path) {
            Ok(file) => return Ok((path, file)),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
    }
}

impl LauncherConfig {
    /// The two ends of the interface size bar. Values outside come from edited files.
    pub const SMALLEST_SIZE: u16 = 70;
    pub const FULL_SIZE: u16 = 100;

    pub fn trial(&self) -> bool {
        match self.edition {
            Edition::Steam => self.steam_trial,
            Edition::Windows => self.windows_trial,
        }
    }

    pub fn set_trial(&mut self, trial: bool) {
        match self.edition {
            Edition::Steam => self.steam_trial = trial,
            Edition::Windows => self.windows_trial = trial,
        }
    }

    /// Changes that invalidate a Play attempt or its installation diagnostics.
    pub fn route_changed(&self, previous: &Self) -> bool {
        self.edition != previous.edition
            || self.native_backend != previous.native_backend
            || self.integrated_login != previous.integrated_login
            || self.windows_trial != previous.windows_trial
            || self.steam_trial != previous.steam_trial
            || self.steam_client != previous.steam_client
            || self.steam_command != previous.steam_command
            || self.wine_command != previous.wine_command
            || self.wine_prefix != previous.wine_prefix
            || self.official_launcher != previous.official_launcher
            || self.companion_command != previous.companion_command
    }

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
                // Another launcher published its first settings since the read.
                Ok(entry) if entry.is_file() => fs::read_to_string(path).map(Some),
                _ => Err(e),
            },
            Err(e) => Err(e),
        }
    }

    pub fn save(&self) -> io::Result<()> {
        self.save_checked(None)
    }

    /// Confirm the last loaded or saved configuration is still the one on disk.
    pub fn save_setup(&self, original: Option<&Self>) -> io::Result<()> {
        self.save_checked(Some(original))
    }

    fn save_checked(&self, expected: Option<Option<&Self>>) -> io::Result<()> {
        let path = config_path()?;
        let parent = path
            .parent()
            .ok_or_else(|| io::Error::other("No config directory"))?;
        crate::files::create_folder(parent)?;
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
                "Settings changed on disk. Reopen Aethergate or the setup wizard to review the latest settings.",
            ));
        }
        let text = match (expected.flatten(), existing_text) {
            (Some(original), Some(text)) => self.edit_settings(original, &text)?,
            _ => toml::to_string_pretty(self).map_err(io::Error::other)?,
        };
        // The file can be a link into a folder of dotfiles. Keep the link and replace the file
        // behind it. If that folder is read-only, the new settings take the place of the link.
        let linked = fs::symlink_metadata(&path).is_ok_and(|entry| entry.is_symlink());
        let behind = linked.then(|| path.canonicalize()).transpose()?;
        let staged = behind.and_then(|path| Some((temporary_beside(&path).ok()?, path)));
        let ((tmp, mut file), path) = match staged {
            Some(staged) => staged,
            None => (temporary_beside(&path)?, path),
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
        // The settings are in place now. This only makes the rename itself outlast a power
        // cut, and not every filesystem can do it, so it never fails the save.
        #[cfg(unix)]
        let _ = path
            .parent()
            .map(|folder| fs::File::open(folder).and_then(|folder| folder.sync_all()));
        Ok(())
    }

    fn edit_settings(&self, original: &Self, text: &str) -> io::Result<String> {
        let mut document = text
            .parse::<toml_edit::DocumentMut>()
            .map_err(io::Error::other)?;
        edit_fields(document.as_table_mut(), original, self)?;
        Ok(document.to_string())
    }
}

// Keep comments, unknown keys and explicit defaults that the user didn't edit.
// A nested table can also be written inline in an older configuration.
fn edit_fields(
    document: &mut dyn toml_edit::TableLike,
    before: &impl Serialize,
    after: &impl Serialize,
) -> io::Result<()> {
    let before = toml::Table::try_from(before).map_err(io::Error::other)?;
    let after = toml::Table::try_from(after).map_err(io::Error::other)?;
    let updated = toml_edit::ser::to_document(&after).map_err(io::Error::other)?;
    for (key, value) in &after {
        if before.get(key) == Some(value) {
            continue;
        }
        if let Some(next) = value.as_table()
            && let Some(table) = document
                .get_mut(key)
                .and_then(toml_edit::Item::as_table_like_mut)
        {
            let empty = toml::Table::new();
            let previous = before
                .get(key)
                .and_then(toml::Value::as_table)
                .unwrap_or(&empty);
            edit_fields(table, previous, next)?;
            continue;
        }
        let mut item = updated[key].clone();
        if let (Some(previous), Some(replacement)) = (
            document.get(key).and_then(toml_edit::Item::as_value),
            item.as_value_mut(),
        ) {
            *replacement.decor_mut() = previous.decor().clone();
        }
        if let Some(slot) = document.get_mut(key) {
            *slot = item;
        } else {
            document.insert(key, item);
        }
    }
    for (key, value) in before.iter().filter(|(key, _)| !after.contains_key(*key)) {
        if let Some(previous) = value.as_table()
            && let Some(table) = document
                .get_mut(key)
                .and_then(toml_edit::Item::as_table_like_mut)
        {
            edit_fields(table, previous, &toml::Table::new())?;
            if !table.is_empty() {
                continue;
            }
        }
        document.remove(key);
    }
    Ok(())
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
pub fn config_path() -> io::Result<PathBuf> {
    crate::files::xdg_directory("XDG_CONFIG_HOME", ".config")
        .map(|p| p.join("ffxiv-native-launcher/config.toml"))
        .ok_or_else(|| io::Error::other("HOME or XDG_CONFIG_HOME must be an absolute directory"))
}

#[cfg(test)]
mod tests {
    use super::{Artwork, Interface, LauncherConfig, Theme};
    use std::path::PathBuf;

    #[test]
    fn launcher_settings_round_trip_as_toml() {
        let config = LauncherConfig {
            interface: Interface::Qt,
            ask_for_account: true,
            theme: Theme::OledBlack,
            artwork: Some(Artwork::MareLamentorum),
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
        assert_eq!(light.artwork, Some(Artwork::Dawntrail));
        assert!(light.rotate_artwork);
        assert_eq!(light.custom_artwork, None);

        let dark: LauncherConfig = toml::from_str("theme = \"Dark\"").unwrap();
        assert_eq!(dark, LauncherConfig::default());
    }

    #[test]
    fn loads_removed_themes_and_artwork() {
        for theme in [
            "DeepBlue",
            "EmeraldGreen",
            "VibrantOrange",
            "Amethyst",
            "Crimson",
        ] {
            let config: LauncherConfig = toml::from_str(&format!("theme = \"{theme}\"")).unwrap();
            assert_eq!(config.theme, Theme::Dark, "{theme}");
        }
        for (name, artwork) in [
            ("Shadowbringers", Artwork::Crystarium),
            ("Endwalker", Artwork::OldSharlayan),
        ] {
            let config: LauncherConfig = toml::from_str(&format!("artwork = \"{name}\"")).unwrap();
            assert_eq!(config.artwork, Some(artwork), "{name}");
        }
    }
}
