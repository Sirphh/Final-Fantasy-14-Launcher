#[cfg(unix)]
use std::env;
use std::{
    collections::HashSet,
    fs::{self, File},
    io::{self, Read},
    path::{Path, PathBuf},
};

use crate::{CommandSpec, Edition, LauncherConfig, SteamClient, build_command};
use keyvalues_parser::Value;

use crate::play_mode;

pub struct Installation {
    pub state: &'static str,
    pub runtime: String,
    pub version: Option<String>,
    pub root: Option<PathBuf>,
    pub steam: Option<SteamFiles>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SteamFiles {
    Found,
    OtherEdition,
    Missing,
    Unknown,
}

pub fn inspect(config: &LauncherConfig) -> Installation {
    match config.edition {
        Edition::Steam => {
            let plan = build_command(config, play_mode(config)).ok();
            let (files, path, tool) = match &plan {
                Some(plan) if !config.uses_custom_steam() => {
                    inspect_steam(config.steam_trial, steam_roots(is_flatpak(plan)))
                }
                _ => (SteamFiles::Unknown, None, None),
            };
            let runtime = match (plan.as_ref(), tool) {
                (None, _) => "Steam executable not found".into(),
                (Some(_), _) if config.uses_custom_steam() => "Custom Steam command".into(),
                (Some(_), _) if cfg!(windows) => "Steam for Windows".into(),
                (Some(_), Some(tool)) => format!("Compatibility tool · {tool}"),
                (Some(plan), None) if is_flatpak(plan) => {
                    "Compatibility managed by Steam (Flatpak)".into()
                }
                (Some(_), None) => "Compatibility managed by Steam".into(),
            };
            Installation {
                state: match files {
                    SteamFiles::Found => "Game files detected",
                    SteamFiles::OtherEdition => "Game files detected for the other Steam entry",
                    SteamFiles::Missing => "Game files not detected in Steam libraries",
                    SteamFiles::Unknown => "Couldn’t inspect Steam libraries",
                },
                runtime,
                version: path.as_deref().and_then(version),
                root: path,
                steam: Some(files),
            }
        }
        Edition::Windows if config.native_backend => {
            #[cfg(windows)]
            let runtime = match build_command(config, play_mode(config)) {
                Ok(_) => "XIVLauncher detected",
                Err(_) => "XIVLauncher.exe not found",
            };
            #[cfg(unix)]
            let runtime = if config.uses_integrated_sign_in() {
                match crate::integrated::companion(&config.companion_command) {
                    Ok(_) => "Integrated companion detected",
                    Err(_) => "Integrated companion executable unavailable",
                }
            } else {
                match build_command(config, play_mode(config)) {
                    Ok(plan) if is_flatpak(&plan) => "XIVLauncher.Core (Flatpak)",
                    Ok(_) => "XIVLauncher.Core detected",
                    Err(_) => "XIVLauncher.Core executable not found",
                }
            };
            Installation {
                state: if cfg!(windows) {
                    "Installation managed by XIVLauncher"
                } else {
                    "Installation managed by XIVLauncher.Core"
                },
                runtime: runtime.into(),
                version: None,
                root: None,
                steam: None,
            }
        }
        Edition::Windows => {
            let boot = config.official_boot().ok();
            let game = boot
                .as_deref()
                .and_then(Path::parent)
                .and_then(Path::parent)
                .filter(|path| has_game(path));
            #[cfg(windows)]
            let runtime = "Official Windows launcher".into();
            #[cfg(unix)]
            let runtime = match config.wine_runner() {
                Ok(path) => {
                    let executable = path.file_name().unwrap_or(path.as_os_str());
                    if executable == "wine" {
                        "Wine detected".into()
                    } else {
                        format!("Wine runner · {}", executable.to_string_lossy())
                    }
                }
                Err(_) => "Wine executable not found".into(),
            };
            Installation {
                state: if game.is_some() {
                    "Game files detected"
                } else if boot.is_some() {
                    "Boot executable detected"
                } else {
                    "Boot executable not found"
                },
                runtime,
                version: game.and_then(version),
                root: game.map(Path::to_owned),
                steam: None,
            }
        }
    }
}

pub fn is_flatpak(plan: &CommandSpec) -> bool {
    plan.args.first().is_some_and(|arg| arg == "run")
}

#[cfg(unix)]
pub fn integrated_steam(config: &LauncherConfig) -> Result<(CommandSpec, CommandSpec), String> {
    let steam = build_command(config, play_mode(config))?;
    if is_flatpak(&steam) || config.uses_custom_steam() {
        return Err("Integrated Steam sign-in needs native Steam. Choose the external launcher for this Steam setup.".into());
    }
    let app = config.steam_app_id();
    let root = steam_roots(false)
        .paths
        .into_iter()
        .find(|root| integrated_xlm(root, app))
        .ok_or("Select XLCore [XLM] for the Steam entry and install the Aethergate Steam bridge and companion.")?;
    let tool = xlm_path(&root);
    let binary = xlm_companion(&tool);
    let mut companion = crate::integrated::companion(&binary)?;
    let game = libraries(&root)
        .paths
        .into_iter()
        .find_map(|library| library_game(&library, app))
        .unwrap_or_default();
    companion
        .env
        .insert("STEAM_COMPAT_INSTALL_PATH".into(), game.into_os_string());
    companion
        .env
        .insert("STEAM_COMPAT_APP_ID".into(), app.into());
    companion.env.insert("XL_SCT".into(), "1".into());
    let mut path = vec![tool.join("aethergate/xlcore"), tool.join("xlcore")];
    path.extend(env::split_paths(&env::var_os("PATH").unwrap_or_default()));
    companion.env.insert(
        "PATH".into(),
        env::join_paths(path).map_err(|e| e.to_string())?,
    );
    Ok((steam, companion))
}

#[cfg(unix)]
pub fn xlm_path(root: &Path) -> PathBuf {
    root.join("compatibilitytools.d/XLM")
}

#[cfg(unix)]
pub fn xlm_companion(tool: &Path) -> PathBuf {
    tool.join("aethergate/xlcore/XIVLauncher.Core")
}

/// Where XLM keeps its companion in each Steam installation that can be found.
#[cfg(unix)]
pub(crate) fn xlm_companions() -> Vec<PathBuf> {
    [false, true]
        .into_iter()
        .flat_map(|flatpak| steam_roots(flatpak).paths)
        .map(|root| xlm_companion(&xlm_path(&root)))
        .collect()
}

#[cfg(unix)]
fn xlm_selected(tool: Option<&str>) -> bool {
    tool.is_some_and(|name| name.eq_ignore_ascii_case("xlm"))
}

#[cfg(unix)]
fn integrated_xlm(root: &Path, app: &str) -> bool {
    let tool = xlm_path(root);
    xlm_selected(steam_tool(root, app).as_deref())
        && tool.join("prelaunch.d/aethergate.sh").is_file()
        && crate::setup::companion::has_steam_bridge(&tool)
        && crate::integrated::companion(&xlm_companion(&tool)).is_ok()
}

#[cfg(unix)]
pub fn supports_aethergate_hook(tool: &Path) -> bool {
    tool.join("xlm").is_file()
        && read(&tool.join("xlm.sh"), 64 * 1024)
            .is_some_and(|script| script.contains("prelaunch.d/"))
}

fn version(path: &Path) -> Option<String> {
    let text = read(&path.join("game/ffxivgame.ver"), 128)?;
    let value = text.trim();
    value
        .split('.')
        .all(|part| !part.is_empty() && part.bytes().all(|c| c.is_ascii_digit()))
        .then(|| value.into())
}

pub struct FileCheck {
    pub root: PathBuf,
    pub files: [(&'static str, bool); 4],
}

/// Check a chosen folder, or discover the installation for the saved route.
/// None means no root could be detected, distinct from a failed file check.
pub async fn check_installation(
    config: LauncherConfig,
    folder: Option<PathBuf>,
) -> Option<FileCheck> {
    blocking::unblock(move || {
        let root = folder.or_else(|| inspect(&config).root)?;
        Some(FileCheck {
            files: check_files(&root),
            root,
        })
    })
    .await
}

/// Read-only spot check. No manifest or expected hashes are available here,
/// so report the specific headers inspected and never claim a full repair.
pub fn check_files(root: &Path) -> [(&'static str, bool); 4] {
    let header = |name: &str, signature: &[u8]| {
        let mut data = [0; 8];
        crate::files::open_read(root.join(name)).is_ok_and(|mut file| {
            file.metadata()
                .is_ok_and(|m| m.is_file() && m.len() >= 1024)
                && file.read_exact(&mut data).is_ok()
                && data.starts_with(signature)
        })
    };
    [
        (
            "Game executable",
            GAME_FILES.iter().any(|file| header(file, b"MZ")),
        ),
        ("Build marker · ffxivgame.ver", version(root).is_some()),
        (
            "Base index · 000000.win32.index",
            header("game/sqpack/ffxiv/000000.win32.index", b"SqPack"),
        ),
        (
            "Base data · 000000.win32.dat0",
            header("game/sqpack/ffxiv/000000.win32.dat0", b"SqPack"),
        ),
    ]
}

const GAME_FILES: [&str; 2] = ["game/ffxiv_dx11.exe", "game/ffxiv.exe"];

pub fn has_game(path: &Path) -> bool {
    GAME_FILES.iter().any(|file| path.join(file).is_file())
}

fn read(path: &Path, limit: u64) -> Option<String> {
    // Steam files may be absent or temporarily being replaced.
    if !fs::metadata(path).ok()?.is_file() {
        return None;
    }
    let mut text = String::new();
    File::open(path)
        .ok()?
        .take(limit + 1)
        .read_to_string(&mut text)
        .ok()?;
    (text.len() as u64 <= limit).then_some(text)
}

// A dangling symlink or a permissions error isn't evidence of absence.
fn absent(path: &Path) -> bool {
    for ancestor in path.ancestors() {
        match fs::symlink_metadata(ancestor) {
            Ok(_) => return ancestor != path && ancestor.is_dir(),
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(_) => return false,
        }
    }
    false
}

// Setup can use any positive matches. Ruling an entry out requires a complete scan.
#[derive(Default)]
struct SteamPaths {
    paths: Vec<PathBuf>,
    incomplete: bool,
}

#[cfg(windows)]
fn steam_roots(_: bool) -> SteamPaths {
    let root = SteamClient::Native
        .command()
        .ok()
        .and_then(|plan| plan.program.parent().map(Path::to_owned));
    unique_paths(root)
}

#[cfg(unix)]
fn steam_roots(flatpak: bool) -> SteamPaths {
    let home = env::var_os("HOME").map(PathBuf::from);
    if flatpak {
        return unique_paths(home.into_iter().flat_map(|home| {
            let root = home.join(".var/app/com.valvesoftware.Steam");
            [root.join(".local/share/Steam"), root.join("data/Steam")]
        }));
    }
    unique_paths(
        [
            home.as_ref().map(|home| home.join(".steam/root")),
            home.as_ref().map(|home| home.join(".steam/steam")),
            env::var_os("XDG_DATA_HOME").map(|data| PathBuf::from(data).join("Steam")),
            home.as_ref().map(|home| home.join(".local/share/Steam")),
        ]
        .into_iter()
        .flatten(),
    )
}

fn unique_paths(paths: impl IntoIterator<Item = PathBuf>) -> SteamPaths {
    let mut seen = HashSet::new();
    let mut result = SteamPaths::default();
    for path in paths.into_iter().filter(|path| path.is_absolute()) {
        match path.canonicalize() {
            Ok(canonical) => {
                if seen.insert(canonical.clone()) {
                    // Keep normal drive paths in the Windows UI instead of verbatim UNC paths.
                    #[cfg(unix)]
                    let path = canonical;
                    result.paths.push(path);
                }
            }
            Err(_) if absent(&path) => {}
            Err(_) => result.incomplete = true,
        }
    }
    result
}

fn value<'a>(object: &'a Value<'_>, key: &str) -> Option<&'a Value<'a>> {
    object
        .get_obj()?
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(key))?
        .1
        .first()
}

// Duplicate IDs and paths in an index or manifest are ambiguous.
fn unique_str<'a>(object: &'a Value<'_>, key: &str) -> Option<&'a str> {
    let mut matches = object
        .get_obj()?
        .iter()
        .filter(|(name, _)| name.eq_ignore_ascii_case(key))
        .flat_map(|(_, values)| values);
    let first = matches.next()?.get_str()?;
    matches.next().is_none().then_some(first)
}

fn read_vdf(path: &Path) -> Option<String> {
    read(path, 2 * 1024 * 1024)
}

fn libraries(root: &Path) -> SteamPaths {
    let mut result = SteamPaths {
        paths: vec![root.to_path_buf()],
        incomplete: false,
    };
    let path = root.join("steamapps/libraryfolders.vdf");
    if absent(&path) {
        return result;
    }
    let text = read_vdf(&path);
    let vdf = text
        .as_ref()
        .and_then(|text| keyvalues_parser::parse(text.trim_start_matches('\u{feff}')).ok());
    let Some(entries) = vdf
        .as_ref()
        .filter(|vdf| vdf.key.eq_ignore_ascii_case("libraryfolders") && vdf.bases.is_empty())
        .and_then(|vdf| vdf.value.get_obj())
    else {
        result.incomplete = true;
        return result;
    };
    for (key, values) in entries.iter() {
        // Legacy indexes include these two non-library fields.
        if key.parse::<u32>().is_err() {
            if !key.eq_ignore_ascii_case("ContentStatsID")
                && !key.eq_ignore_ascii_case("TimeNextStatsReport")
            {
                result.incomplete = true;
            }
            continue;
        }
        let [entry] = values.as_slice() else {
            result.incomplete = true;
            continue;
        };
        let path = entry
            .get_str()
            .or_else(|| unique_str(entry, "path"))
            .map(PathBuf::from)
            .filter(|path| path.is_absolute());
        if let Some(path) = path {
            result.paths.push(path);
        } else {
            result.incomplete = true;
        }
    }
    result
}

fn manifest_install(manifest: &str, app: &str, steamapps: &Path) -> Option<PathBuf> {
    let vdf = keyvalues_parser::parse(manifest.trim_start_matches('\u{feff}')).ok()?;
    if !vdf.key.eq_ignore_ascii_case("AppState")
        || !vdf.bases.is_empty()
        || unique_str(&vdf.value, "appid")? != app
    {
        return None;
    }
    let dir = unique_str(&vdf.value, "installdir")?;
    // A manifest names one directory inside steamapps/common.
    if Path::new(dir).file_name()? != dir || dir.contains('\\') {
        return None;
    }
    Some(steamapps.join("common").join(dir))
}

fn library_install(library: &Path, app: &str) -> io::Result<Option<PathBuf>> {
    let steamapps = library.join("steamapps");
    let path = steamapps.join(format!("appmanifest_{app}.acf"));
    if absent(&path) {
        return Ok(None);
    }
    let install = read_vdf(&path)
        .and_then(|manifest| manifest_install(&manifest, app, &steamapps))
        .ok_or(io::ErrorKind::InvalidData)?;
    Ok(Some(install))
}

#[cfg(any(unix, test))]
fn library_game(library: &Path, app: &str) -> Option<PathBuf> {
    library_install(library, app)
        .ok()?
        .filter(|path| has_game(path))
}

fn check_game(library: &Path, app: &str) -> io::Result<Option<PathBuf>> {
    let Some(install) = library_install(library, app)? else {
        return Ok(None);
    };
    let mut result = Ok(None);
    for file in GAME_FILES {
        let path = install.join(file);
        if path.is_file() && File::open(&path).is_ok() {
            return Ok(Some(install));
        }
        if !absent(&path) {
            result = Err(io::ErrorKind::InvalidData.into());
        }
    }
    result
}

fn steam_tool(root: &Path, app: &str) -> Option<String> {
    let config = read_vdf(&root.join("config/config.vdf"))?;
    let vdf = keyvalues_parser::parse(config.trim_start_matches('\u{feff}')).ok()?;
    let software = value(&vdf.value, "Software")?;
    let steam = value(value(software, "Valve")?, "Steam")?;
    let mapping = value(steam, "CompatToolMapping")?;
    let tool = value(value(mapping, app)?, "name")?.get_str()?.trim();
    if tool.is_empty() || tool.len() > 96 || tool.chars().any(char::is_control) {
        return None;
    }
    Some(tool.into())
}

fn steam_app_id(trial: bool) -> &'static str {
    LauncherConfig {
        steam_trial: trial,
        ..LauncherConfig::default()
    }
    .steam_app_id()
}

fn inspect_steam(trial: bool, roots: SteamPaths) -> (SteamFiles, Option<PathBuf>, Option<String>) {
    let app = steam_app_id(trial);
    let other = steam_app_id(!trial);
    let mut incomplete = roots.incomplete || roots.paths.is_empty();
    let mut other_found = false;
    for root in &roots.paths {
        let libraries = libraries(root);
        incomplete |= libraries.incomplete;
        for library in libraries.paths {
            if !library.join("steamapps").is_dir() {
                incomplete = true;
                continue;
            }
            match check_game(&library, app) {
                Ok(Some(path)) => return (SteamFiles::Found, Some(path), steam_tool(root, app)),
                Ok(None) => {}
                Err(_) => incomplete = true,
            }
            match check_game(&library, other) {
                Ok(Some(_)) => other_found = true,
                Ok(None) => {}
                Err(_) => incomplete = true,
            }
        }
    }
    let files = if incomplete {
        SteamFiles::Unknown
    } else if other_found {
        SteamFiles::OtherEdition
    } else {
        SteamFiles::Missing
    };
    (
        files,
        None,
        roots.paths.iter().find_map(|root| steam_tool(root, app)),
    )
}

#[cfg(unix)]
pub struct SteamSetup {
    pub available: bool,
    pub proton: bool,
    pub entries: [SteamEntry; 2],
}

#[cfg(unix)]
pub struct SteamEntry {
    pub games: Vec<PathBuf>,
    pub tool: Option<String>,
    pub xlm: Option<PathBuf>,
    pub bridge: bool,
    pub companion: bool,
    pub integrated: bool,
    pub hook_supported: bool,
}

#[cfg(unix)]
impl SteamEntry {
    pub fn xlm_selected(&self) -> bool {
        xlm_selected(self.tool.as_deref())
    }
}

#[cfg(unix)]
pub fn steam_setup(client: SteamClient) -> SteamSetup {
    let flatpak = client == SteamClient::Flatpak;
    let roots = steam_roots(flatpak).paths;
    let libraries: Vec<_> = roots
        .iter()
        .map(|root| (root, libraries(root).paths))
        .collect();
    let proton = roots
        .iter()
        .any(|root| proton_in(&root.join("compatibilitytools.d")))
        || libraries.iter().any(|(_, libraries)| {
            libraries
                .iter()
                .any(|library| proton_in(&library.join("steamapps/common")))
        });
    let entries = [false, true].map(|trial| {
        let app = steam_app_id(trial);
        let games = unique_paths(libraries.iter().flat_map(|(_, libraries)| {
            libraries
                .iter()
                .filter_map(|library| library_game(library, app))
        }))
        .paths;
        let xlm = roots
            .iter()
            .filter(|root| xlm_selected(steam_tool(root, app).as_deref()))
            .chain(roots.iter())
            .map(|root| xlm_path(root))
            .find(|tool| tool.join("xlm").is_file() && tool.join("xlm.sh").is_file());
        SteamEntry {
            games,
            tool: roots.iter().find_map(|root| steam_tool(root, app)),
            bridge: xlm.as_ref().is_some_and(|tool| {
                tool.join("prelaunch.d/aethergate.sh").is_file()
                    && crate::setup::companion::has_steam_bridge(tool)
            }),
            companion: xlm
                .as_ref()
                .is_some_and(|tool| crate::integrated::companion(&xlm_companion(tool)).is_ok()),
            integrated: !flatpak && roots.iter().any(|root| integrated_xlm(root, app)),
            hook_supported: xlm.as_deref().is_some_and(supports_aethergate_hook),
            xlm,
        }
    });
    let available = client.command().is_ok();
    SteamSetup {
        available,
        proton,
        entries,
    }
}

#[cfg(unix)]
fn proton_in(directory: &Path) -> bool {
    fs::read_dir(directory).is_ok_and(|entries| {
        entries
            .flatten()
            .any(|entry| entry.path().join("proton").is_file())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(unix)]
    use std::os::unix::fs::symlink;

    #[test]
    fn spot_check_reports_each_missing_or_malformed_header_without_modifying_files() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let game = root.join("game");
        let packs = game.join("sqpack/ffxiv");
        fs::create_dir_all(&packs).unwrap();
        assert!(check_files(root).iter().all(|(_, found)| !found));

        let fixture = |header: &[u8]| {
            let mut data = [0; 1024];
            data[..header.len()].copy_from_slice(header);
            data
        };
        fs::write(game.join("ffxiv_dx11.exe"), fixture(b"MZ")).unwrap();
        fs::write(game.join("ffxivgame.ver"), "2026.12.01.0000.0000").unwrap();
        fs::write(packs.join("000000.win32.index"), fixture(b"SqPack")).unwrap();
        let data = packs.join("000000.win32.dat0");
        fs::write(&data, b"SqPack").unwrap();
        assert_eq!(
            check_files(root).map(|(_, ok)| ok),
            [true, true, true, false]
        );
        assert_eq!(fs::read(&data).unwrap(), b"SqPack");
        fs::write(&data, fixture(b"SqPack")).unwrap();
        fs::write(game.join("ffxivgame.ver"), "...").unwrap();
        fs::write(game.join("ffxiv_dx11.exe"), fixture(b"missing")).unwrap();
        assert_eq!(
            check_files(root).map(|(_, ok)| ok),
            [false, false, true, true]
        );
    }

    fn add_trial(client: &Path) {
        let steamapps = client.join("steamapps");
        fs::create_dir_all(steamapps.join("common/Trial/game")).unwrap();
        fs::write(steamapps.join("common/Trial/game/ffxiv.exe"), "").unwrap();
        fs::write(
            steamapps.join("appmanifest_312060.acf"),
            r#""AppState" { "appid" "312060" "installdir" "Trial" }"#,
        )
        .unwrap();
    }

    #[test]
    fn checks_the_manifest_entry_and_game_files_in_a_secondary_library() {
        let root = tempfile::tempdir().unwrap();
        let client = root.path().join("client");
        let library = root.path().join("library");
        let game = library.join("steamapps/common/FFXIV/game");
        fs::create_dir_all(&game).unwrap();
        fs::create_dir_all(client.join("steamapps")).unwrap();
        fs::create_dir_all(client.join("config")).unwrap();
        fs::write(
            client.join("steamapps/libraryfolders.vdf"),
            format!(
                r#""libraryfolders" {{ "1" {{ "path" "{}" }} }}"#,
                library.display().to_string().replace('\\', "\\\\")
            ),
        )
        .unwrap();
        fs::write(
            client.join("config/config.vdf"),
            r#""InstallConfigStore" { "Software" { "Valve" {
            "Steam" { "CompatToolMapping" { "39210" { "name" "XLCore" } } }
        } } }"#,
        )
        .unwrap();
        fs::write(
            library.join("steamapps/appmanifest_39210.acf"),
            r#""AppState" { "appid" "39210" "installdir" "FFXIV" }"#,
        )
        .unwrap();
        fs::write(game.join("ffxivgame.ver"), "2026.01.01.0000.0000\n").unwrap();
        let inspect = |trial| inspect_steam(trial, unique_paths([client.clone()]));
        assert_eq!(libraries(&client).paths, [client.clone(), library.clone()]);
        assert_eq!(steam_tool(&client, "39210").as_deref(), Some("XLCore"));
        assert!(library_game(&library, "39210").is_none());
        assert_eq!(inspect(false).0, SteamFiles::Missing);
        assert_eq!(inspect(true).0, SteamFiles::Missing);
        add_trial(&client);
        assert_eq!(
            inspect(false),
            (SteamFiles::OtherEdition, None, Some("XLCore".into()))
        );
        fs::write(game.join("ffxiv_dx11.exe"), "").unwrap();
        let found = library_game(&library, "39210").unwrap();
        assert_eq!(version(&found).as_deref(), Some("2026.01.01.0000.0000"));
        assert!(library_game(&library, "312060").is_none());
        assert_eq!(
            inspect(false),
            (SteamFiles::Found, Some(found), Some("XLCore".into()))
        );
        assert_eq!(
            inspect(true),
            (
                SteamFiles::Found,
                Some(client.join("steamapps/common/Trial")),
                None
            )
        );
    }

    #[cfg(unix)]
    #[test]
    fn ambiguous_or_unreadable_files_do_not_suggest_switching() {
        let client = tempfile::tempdir().unwrap();
        let steamapps = client.path().join("steamapps");
        let inspect = || inspect_steam(false, unique_paths([client.path().to_owned()])).0;
        assert_eq!(inspect(), SteamFiles::Unknown);
        add_trial(client.path());
        let manifest = steamapps.join("appmanifest_39210.acf");
        for contents in [
            "truncated",
            r#""AppState" { "appid" "312060" "installdir" "Trial" }"#,
            r#""AppState" { "appid" "39210" "installdir" "../Full" }"#,
            r#""AppState" { "appid" "39210" "installdir" "Full" "InstallDir" "Trial" }"#,
        ] {
            fs::write(&manifest, contents).unwrap();
            assert_eq!(inspect(), SteamFiles::Unknown, "{contents}");
        }
        fs::write(&manifest, [0xff, 0xfe]).unwrap();
        assert_eq!(inspect(), SteamFiles::Unknown);
        fs::remove_file(&manifest).unwrap();
        symlink("missing", &manifest).unwrap();
        assert_eq!(inspect(), SteamFiles::Unknown);
        fs::remove_file(&manifest).unwrap();
        fs::write(
            &manifest,
            r#""AppState" { "appid" "39210" "installdir" "Full" }"#,
        )
        .unwrap();
        let game = steamapps.join("common/Full/game");
        fs::create_dir_all(&game).unwrap();
        symlink("ffxiv_dx11.exe", game.join("ffxiv_dx11.exe")).unwrap();
        assert_eq!(inspect(), SteamFiles::Unknown);
        fs::write(game.join("ffxiv.exe"), "").unwrap();
        assert_eq!(inspect(), SteamFiles::Found);
    }

    #[test]
    fn incomplete_library_indexes_keep_positive_matches_only() {
        let client = tempfile::tempdir().unwrap();
        add_trial(client.path());
        let index = client.path().join("steamapps/libraryfolders.vdf");
        let inspect = |trial| inspect_steam(trial, unique_paths([client.path().to_owned()])).0;
        for text in [
            "broken",
            r#""libraryfolders" { "broken" { "path" "unknown" } }"#,
            r#""libraryfolders" { "1" { "path" "relative" } }"#,
            &format!(
                r#""libraryfolders" {{ "1" "{}/unmounted" }}"#,
                client.path().display()
            ),
        ] {
            fs::write(&index, text).unwrap();
            assert_eq!(inspect(false), SteamFiles::Unknown);
            assert_eq!(inspect(true), SteamFiles::Found);
        }
        fs::remove_file(&index).unwrap();
        fs::create_dir(&index).unwrap();
        assert_eq!(inspect(false), SteamFiles::Unknown);
        assert_eq!(inspect(true), SteamFiles::Found);
    }
}
