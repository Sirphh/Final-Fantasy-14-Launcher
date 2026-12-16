//! Per-user desktop integration for the original AppImage, never the mounted AppDir.
use super::AppImage;
use std::{
    env,
    fs::{self, File},
    io::{self, Write},
    os::unix::fs::{MetadataExt, PermissionsExt, symlink},
    path::{Path, PathBuf},
};

const ID: &str = "aethergate.desktop";
const TEMPLATE: &str = include_str!("../../packaging/aethergate.desktop");
const MARKER: &str = "X-Aethergate-AppImage=true";
const ICON: &[u8] = include_bytes!("../../assets/crystal.svg");

pub fn repair(image: &Path) {
    if let Err(error) = register(image) {
        eprintln!("Could not refresh the Aethergate AppImage shortcut: {error}");
    }
}

fn register(image: &Path) -> io::Result<()> {
    let home = env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute());
    let data = env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| home.as_ref().map(|p| p.join(".local/share")))
        .ok_or_else(|| io::Error::other("no user data directory"))?;
    let dirs = env::var_os("XDG_DATA_DIRS")
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    integrate(image, &data, home.as_deref(), env::split_paths(&dirs))
}

pub(super) fn integrate(
    image: &Path,
    data: &Path,
    home: Option<&Path>,
    mut system_dirs: impl Iterator<Item = PathBuf>,
) -> io::Result<()> {
    // A user entry with this ID would mask a native package in the system menu.
    if system_dirs
        .any(|dir| dir.is_absolute() && dir != data && dir.join("applications").join(ID).exists())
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
    let private = data.join("ffxiv-native-launcher/appimage");
    fs::create_dir_all(&private)?;
    let directory = File::open(&private)?;
    directory.lock()?;
    let target = AppImage::open(image.to_owned())?;
    if target.identity.mode & 0o111 == 0 {
        return Err(io::Error::other("the AppImage is not executable"));
    }

    fs::create_dir_all(&applications)?;
    let Some(shortcuts) = shortcuts(&applications, home)? else {
        return Ok(());
    };

    // Managers such as CachyOS PI own their own IDs. Preserve the canonical ID
    // for Wayland and old pins, but let only the manager appear in the menu.
    let link = private.join("aethergate");
    let extract = env::var_os("APPIMAGE_EXTRACT_AND_RUN").is_some_and(|v| !v.is_empty());
    let command = exec_path(&link, extract)?;
    let icon = data.join("icons/hicolor/scalable/apps/aethergate.svg");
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
        TEMPLATE
            .replace(
                "[Desktop Entry]",
                &format!("[Desktop Entry]\n{MARKER}{display}"),
            )
            .replace("Exec=ffxiv-native-launcher", &format!("Exec={command}"))
    };
    write_atomic(
        &applications.join(ID),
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

fn shortcuts(applications: &Path, home: Option<&Path>) -> io::Result<Option<Shortcuts>> {
    let primary = applications.join(ID);
    let mut shortcuts = Shortcuts::default();
    for file in fs::read_dir(applications)? {
        let file = file?;
        let path = file.path();
        let name = file.file_name().to_string_lossy().to_ascii_lowercase();
        if !name.ends_with(".desktop")
            || !(name.contains("aethergate") || name == "ffxiv-native-launcher.desktop")
        {
            continue;
        }
        let metadata = file.metadata()?;
        let entry = if metadata.is_file() && metadata.len() <= 128 * 1024 {
            fs::read_to_string(&path).ok()
        } else {
            None
        };
        if let Some(contents) = entry.as_ref()
            && metadata.uid() == unsafe { libc::geteuid() }
            && (name.starts_with("aethergate") || name == "ffxiv-native-launcher.desktop")
            && can_migrate(contents, path == primary, home)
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
            entry
                .lines()
                .any(|s| s == "Name=Aethergate" || s == "StartupWMClass=aethergate")
                && !entry
                    .lines()
                    .any(|s| s == "NoDisplay=true" || s == "Hidden=true")
        }) {
            shortcuts.external = true;
        }
    }

    Ok(Some(shortcuts))
}

fn can_migrate(entry: &str, primary: bool, home: Option<&Path>) -> bool {
    let mut lines = entry.lines();
    if lines.next() != Some("[Desktop Entry]") {
        return false;
    }
    let keys: Vec<_> = lines.take_while(|line| !line.starts_with('[')).collect();
    // X-AppImage*, X-CachyOS-PI-*, X-GearLever-* etc. indicate foreign ownership.
    if keys.iter().any(|k| k.starts_with("X-") && *k != MARKER) {
        return false;
    }
    if keys.contains(&MARKER) {
        return true;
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
            == TEMPLATE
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
