//! Per-user desktop integration for the original AppImage, never the mounted AppDir.
use super::{AppImage, Frontend};
use std::{
    env,
    fs::{self, File},
    io::{self, Read, Write},
    os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt, symlink},
    path::{Path, PathBuf},
};

const ENTRY_LIMIT: u64 = 128 * 1024;
const ICON: &[u8] = include_bytes!("../../../../assets/crystal.svg");

impl Frontend {
    fn desktop_file(self) -> String {
        format!("{}.desktop", self.id())
    }

    /// The entry installed by this frontend's native packages.
    fn template(self) -> &'static str {
        match self {
            Self::Gpui => include_str!("../../../../packaging/aethergate.desktop"),
            Self::Qml => include_str!("../../../../packaging/aethergate-qml.desktop"),
        }
    }

    fn marker(self) -> &'static str {
        match self {
            Self::Gpui => "X-Aethergate-AppImage=true",
            Self::Qml => "X-Aethergate-QML-AppImage=true",
        }
    }

    fn private_dir(self, data: &Path) -> PathBuf {
        data.join(self.executable()).join("appimage")
    }
}

/// Refresh the original GPUI desktop ID.
pub fn repair(image: &Path) {
    repair_for(Frontend::Gpui, image)
}

pub(super) fn repair_for(frontend: Frontend, image: &Path) {
    if let Err(error) = register(frontend, image) {
        eprintln!("Could not refresh the Aethergate AppImage shortcut: {error}");
    }
}

fn user_dirs() -> io::Result<(PathBuf, Option<PathBuf>)> {
    let home = env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute());
    let data = env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| home.as_ref().map(|p| p.join(".local/share")))
        .ok_or_else(|| io::Error::other("no user data directory"))?;
    Ok((data, home))
}

#[derive(Debug, PartialEq, Eq)]
pub enum Shortcut {
    Target(PathBuf),
    Missing,
    Unavailable,
}

/// Inspect only our primary desktop ID. A stale target is still useful for diagnosis.
pub fn shortcut_target() -> Shortcut {
    shortcut_target_for(Frontend::Gpui)
}

pub(crate) fn shortcut_target_for(frontend: Frontend) -> Shortcut {
    match user_dirs().and_then(|(data, _)| read_shortcut(frontend, &data)) {
        Ok(Some(path)) => Shortcut::Target(path),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Shortcut::Missing,
        Ok(None) | Err(_) => Shortcut::Unavailable,
    }
}

fn read_shortcut(frontend: Frontend, data: &Path) -> io::Result<Option<PathBuf>> {
    let file = File::options()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(data.join("applications").join(frontend.desktop_file()))?;
    let metadata = file.metadata()?;
    let uid = unsafe { libc::geteuid() };
    if !metadata.is_file() || metadata.uid() != uid || metadata.len() > ENTRY_LIMIT {
        return Ok(None);
    }
    let mut entry = String::new();
    file.take(ENTRY_LIMIT + 1).read_to_string(&mut entry)?;
    if entry.len() as u64 > ENTRY_LIMIT || entry.contains('\0') {
        return Ok(None);
    }
    let Some(keys) = desktop_keys(frontend, &entry) else {
        return Ok(None);
    };
    let unique = |key: &str| {
        let mut values = keys.iter().filter_map(|line| line.strip_prefix(key));
        let value = values.next()?;
        values.next().is_none().then_some(value)
    };
    if unique("Name=") != Some(frontend.name()) || unique("Type=") != Some("Application") {
        return Ok(None);
    }
    let Some(exec) = unique("Exec=") else {
        return Ok(None);
    };

    // Match the writer's exact encodings without interpreting an Exec command line.
    let link = frontend.private_dir(data).join(frontend.id());
    if keys.contains(&frontend.marker())
        && (exec == exec_path(&link, false)? || exec == exec_path(&link, true)?)
    {
        let metadata = link.symlink_metadata()?;
        if !metadata.is_symlink() || metadata.uid() != uid {
            return Ok(None);
        }
        let target = fs::read_link(link)?;
        return Ok(target.is_absolute().then_some(target));
    }

    // Only GPUI had older shortcuts naming a single absolute AppImage directly.
    let path = Path::new(exec.trim_matches('"'));
    if frontend == Frontend::Gpui
        && path.is_absolute()
        && path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("appimage"))
        && (exec == exec_path(path, false)?
            || exec
                .chars()
                .all(|c| c.is_alphanumeric() || "/._-+".contains(c)))
    {
        return Ok(Some(path.to_owned()));
    }
    Ok(None)
}

fn register(frontend: Frontend, image: &Path) -> io::Result<()> {
    let (data, home) = user_dirs()?;
    let dirs = env::var_os("XDG_DATA_DIRS")
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    integrate(
        frontend,
        image,
        &data,
        home.as_deref(),
        env::split_paths(&dirs),
    )
}

pub(super) fn integrate(
    frontend: Frontend,
    image: &Path,
    data: &Path,
    home: Option<&Path>,
    mut system_dirs: impl Iterator<Item = PathBuf>,
) -> io::Result<()> {
    // A user entry with this ID would mask a native package in the system menu.
    let id = frontend.desktop_file();
    if system_dirs
        .any(|dir| dir.is_absolute() && dir != data && dir.join("applications").join(&id).exists())
    {
        return Ok(());
    }

    // Opening the rollback copy must not make it the installed version.
    if image
        .file_name()
        .is_some_and(|name| name == "previous.AppImage")
        && image
            .parent()
            .and_then(Path::file_name)
            .is_some_and(|name| name.as_encoded_bytes().starts_with(b".aethergate-update-"))
    {
        return Ok(());
    }
    let applications = data.join("applications");
    let private = frontend.private_dir(data);
    fs::create_dir_all(&private)?;
    let directory = File::open(&private)?;
    directory.lock()?;
    let target = AppImage::open(image.to_owned(), frontend)?;
    if target.identity.mode & 0o111 == 0 {
        return Err(io::Error::other("the AppImage is not executable"));
    }

    fs::create_dir_all(&applications)?;
    let Some(shortcuts) = shortcuts(frontend, &applications, home)? else {
        return Ok(());
    };

    // Managers such as CachyOS PI own their own IDs. Preserve the canonical ID
    // for Wayland and old pins, but let only the manager appear in the menu.
    let link = private.join(frontend.id());
    let extract = env::var_os("APPIMAGE_EXTRACT_AND_RUN").is_some_and(|v| !v.is_empty());
    let command = exec_path(&link, extract)?;
    let icon = data
        .join("icons/hicolor/scalable/apps")
        .join(format!("{}.svg", frontend.id()));
    if !icon.is_symlink() && !icon.try_exists()? {
        fs::create_dir_all(icon.parent().unwrap())?;
        write_atomic(&icon, ICON, None)?;
    }
    target.current_file()?;
    if fs::read_link(&link).ok().as_deref() != Some(image) {
        if !link.is_symlink() && link.try_exists()? {
            return Err(io::Error::other("the AppImage link is occupied"));
        }
        let staging = tempfile::tempdir_in(&private)?;
        let next = staging.path().join("link");
        symlink(image, &next)?;
        fs::rename(next, &link)?;
        directory.sync_all()?;
    }
    let entry = |hidden| {
        let display = if hidden { "\nNoDisplay=true" } else { "" };
        let marker = frontend.marker();
        frontend
            .template()
            .replace(
                "[Desktop Entry]",
                &format!("[Desktop Entry]\n{marker}{display}"),
            )
            .replace(
                &format!("Exec={}", frontend.executable()),
                &format!("Exec={command}"),
            )
    };
    write_atomic(
        &applications.join(id),
        entry(shortcuts.external).as_bytes(),
        shortcuts.primary.as_deref(),
    )?;
    for (alias, previous) in shortcuts.aliases {
        write_atomic(&alias, entry(true).as_bytes(), Some(&previous))?;
    }
    Ok(())
}

#[derive(Default)]
struct Shortcuts {
    external: bool,
    primary: Option<String>,
    aliases: Vec<(PathBuf, String)>,
}

fn shortcuts(
    frontend: Frontend,
    applications: &Path,
    home: Option<&Path>,
) -> io::Result<Option<Shortcuts>> {
    let primary = applications.join(frontend.desktop_file());
    let mut shortcuts = Shortcuts::default();
    for file in fs::read_dir(applications)? {
        let file = file?;
        let path = file.path();
        let name = file.file_name().to_string_lossy().to_ascii_lowercase();
        // GPUI also migrates historical aliases. Keep the entire QML namespace
        // separate even when an entry is unreadable or is a broken symlink.
        let legacy = frontend == Frontend::Gpui && name == "ffxiv-native-launcher.desktop";
        if !name.ends_with(".desktop")
            || name.contains(Frontend::Qml.id()) != (frontend == Frontend::Qml)
            || !(name.contains(frontend.id()) || legacy)
        {
            continue;
        }
        let metadata = file.metadata()?;
        let entry = if metadata.is_file() && metadata.len() <= ENTRY_LIMIT {
            fs::read_to_string(&path).ok()
        } else {
            None
        };
        if let Some(contents) = entry.as_ref()
            && metadata.uid() == unsafe { libc::geteuid() }
            && (name.starts_with(frontend.id()) || legacy)
            && can_migrate(frontend, contents, path == primary, home)
        {
            if path == primary {
                shortcuts.primary = entry;
            } else {
                shortcuts.aliases.push((path, contents.clone()));
            }
        } else if path == primary {
            // Never overwrite an unknown entry, symlink or manager-owned desktop ID.
            return Ok(None);
        } else if entry.as_ref().is_none_or(|entry| {
            entry.lines().any(|s| {
                s.strip_prefix("Name=") == Some(frontend.name())
                    || s.strip_prefix("StartupWMClass=") == Some(frontend.id())
            }) && !entry
                .lines()
                .any(|s| s == "NoDisplay=true" || s == "Hidden=true")
        }) {
            shortcuts.external = true;
        }
    }

    Ok(Some(shortcuts))
}

fn desktop_keys(frontend: Frontend, entry: &str) -> Option<Vec<&str>> {
    let mut lines = entry.lines();
    if lines.next() != Some("[Desktop Entry]") {
        return None;
    }
    let keys: Vec<_> = lines.take_while(|line| !line.starts_with('[')).collect();
    // X-AppImage*, X-CachyOS-PI-*, X-GearLever-* etc. indicate foreign ownership.
    if keys
        .iter()
        .any(|k| k.starts_with("X-") && *k != frontend.marker())
    {
        return None;
    }
    Some(keys)
}

fn can_migrate(frontend: Frontend, entry: &str, primary: bool, home: Option<&Path>) -> bool {
    let Some(keys) = desktop_keys(frontend, entry) else {
        return false;
    };
    if keys.contains(&frontend.marker()) {
        return frontend == Frontend::Gpui || primary;
    }
    if frontend == Frontend::Qml {
        return false;
    }
    if !keys.contains(&"Name=Aethergate") || !keys.contains(&"Type=Application") {
        return false;
    }
    let Some(exec) = keys.iter().find_map(|line| line.strip_prefix("Exec=")) else {
        return false;
    };
    let path = exec.trim_matches('"');
    if path.starts_with('/') && path.to_ascii_lowercase().ends_with(".appimage") {
        return true;
    }
    // Older install instructions also produced a user-local copy of the
    // packaged shortcut pointing at a separate build in ~/.local/bin.
    primary
        && (path == "ffxiv-native-launcher"
            || home.is_some_and(|home| {
                home.join(".local/bin/ffxiv-native-launcher") == Path::new(path)
            }))
        && entry
            .replace(exec, "ffxiv-native-launcher")
            .replace("Play using external launcher", "Play using saved settings")
            == frontend.template()
}

fn exec_path(path: &Path, extract: bool) -> io::Result<String> {
    let path = path
        .to_str()
        .filter(|s| !s.contains(['\n', '\r']))
        .ok_or_else(|| io::Error::other("invalid desktop data path"))?;
    // Desktop Entry string escaping is decoded before Exec quoting. The
    // AppImage filename itself is opaque to both parsers, even for non-UTF8.
    // GIO and KDE look up the program before expanding %% field codes.
    // Use env in that case, or to retain the runtime's no-FUSE mode.
    let mut result = String::new();
    if extract {
        result.push_str("env APPIMAGE_EXTRACT_AND_RUN=1 ");
    } else if path.contains('%') {
        result.push_str("env ");
    }
    result.push('"');
    for c in path.chars() {
        match c {
            '\\' => result.push_str(r"\\\\"),
            '"' | '`' | '$' => {
                result.push_str(r"\\");
                result.push(c);
            }
            '%' => result.push_str("%%"),
            _ => result.push(c),
        }
    }
    result.push('"');
    Ok(result)
}

fn write_atomic(path: &Path, contents: &[u8], previous: Option<&str>) -> io::Result<()> {
    if previous.map(str::as_bytes) == Some(contents) {
        return Ok(());
    }
    let parent = path.parent().unwrap();
    let mut temp = tempfile::NamedTempFile::new_in(parent)?;
    temp.write_all(contents)?;
    temp.as_file()
        .set_permissions(fs::Permissions::from_mode(0o644))?;
    temp.as_file().sync_all()?;
    if let Some(previous) = previous {
        // A desktop manager may have taken over this ID since the scan.
        if !path.symlink_metadata()?.is_file() || fs::read(path)? != previous.as_bytes() {
            return Err(io::Error::other(
                "the desktop entry changed during registration",
            ));
        }
        temp.persist(path)?;
    } else {
        temp.persist_noclobber(path)?;
    }
    File::open(parent)?.sync_all()
}
