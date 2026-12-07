use std::{
    env,
    fs::{self, File},
    io::Read,
    path::{Component, Path, PathBuf},
};

use ffxiv_native_launcher::core::{CommandSpec, Edition, LauncherConfig, build_command};
use keyvalues_parser::Value;

use crate::play_mode;

pub struct Installation {
    pub state: &'static str,
    pub runtime: String,
    pub version: Option<String>,
}

pub fn inspect(config: &LauncherConfig) -> Installation {
    match config.edition {
        Edition::Steam => {
            let plan = build_command(config, play_mode(config)).ok();
            let app = config.steam_app_id();
            let (path, tool) = inspect_steam(app, plan.as_ref());
            let runtime = match (plan.as_ref(), tool) {
                (None, _) => "Steam executable not found".into(),
                (Some(_), Some(tool)) => format!("Compatibility tool · {tool}"),
                (Some(plan), None) if is_flatpak(plan) => {
                    "Compatibility managed by Steam (Flatpak)".into()
                }
                (Some(_), None) => "Compatibility managed by Steam".into(),
            };
            match path {
                Some(path) => Installation {
                    state: "Game files detected",
                    runtime,
                    version: version(&path),
                },
                None => Installation {
                    state: "Game files not detected in Steam libraries",
                    runtime,
                    version: None,
                },
            }
        }
        Edition::Windows if config.native_backend => {
            let runtime = if config.uses_integrated_sign_in() {
                match ffxiv_native_launcher::integrated::companion(&config.companion_command) {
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
                state: "Installation managed by XIVLauncher.Core",
                runtime: runtime.into(),
                version: None,
            }
        }
        Edition::Windows => {
            let boot = config.wine_boot().ok();
            let game = boot
                .as_deref()
                .and_then(Path::parent)
                .and_then(Path::parent)
                .filter(|path| has_game(path));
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
            }
        }
    }
}

fn is_flatpak(plan: &CommandSpec) -> bool {
    plan.args.first().is_some_and(|arg| arg == "run")
}

pub fn integrated_steam(config: &LauncherConfig) -> Result<(CommandSpec, CommandSpec), String> {
    let steam = build_command(config, play_mode(config))?;
    if is_flatpak(&steam) || config.steam_command != Path::new("steam") {
        return Err("Integrated Steam sign-in needs native Steam. Choose the external launcher for this Steam setup.".into());
    }
    let app = config.steam_app_id();
    let root = steam_roots(Some(&steam))
        .into_iter()
        .filter_map(|root| root.canonicalize().ok())
        .find(|root| {
            let tool = root.join("compatibilitytools.d/XLM");
            steam_tool(root, app).as_deref() == Some("xlm")
                && tool.join("prelaunch.d/aethergate.sh").is_file()
                && tool.join("aethergate/steam-bridge").is_file()
                && tool.join("aethergate/xlcore/XIVLauncher.Core").is_file()
        })
        .ok_or("Select XLCore [XLM] for the Steam entry and install the Aethergate Steam bridge and companion.")?;
    let tool = root.join("compatibilitytools.d/XLM");
    let binary = tool.join("aethergate/xlcore/XIVLauncher.Core");
    let mut companion = ffxiv_native_launcher::integrated::companion(&binary)?;
    let game = libraries(&root)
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

fn version(path: &Path) -> Option<String> {
    let text = read(&path.join("game/ffxivgame.ver"), 128)?;
    let value = text.trim();
    (!value.is_empty() && value.bytes().all(|c| c.is_ascii_digit() || c == b'.'))
        .then(|| value.into())
}

fn has_game(path: &Path) -> bool {
    path.join("game/ffxiv_dx11.exe").is_file() || path.join("game/ffxiv.exe").is_file()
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

fn steam_roots(plan: Option<&CommandSpec>) -> Vec<PathBuf> {
    let home = env::var_os("HOME").map(PathBuf::from);
    let native = [
        home.as_ref().map(|home| home.join(".steam/root")),
        home.as_ref().map(|home| home.join(".steam/steam")),
        env::var_os("XDG_DATA_HOME").map(|data| PathBuf::from(data).join("Steam")),
        home.as_ref().map(|home| home.join(".local/share/Steam")),
    ];
    let sandbox = home
        .as_ref()
        .map(|home| home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam"));
    match plan {
        Some(plan) if is_flatpak(plan) => sandbox.into_iter().collect(),
        Some(_) => native.into_iter().flatten().collect(),
        None => native.into_iter().flatten().chain(sandbox).collect(),
    }
}

fn value<'a>(object: &'a Value<'_>, key: &str) -> Option<&'a Value<'a>> {
    object
        .get_obj()?
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(key))?
        .1
        .first()
}

fn read_vdf(path: &Path) -> Option<String> {
    read(path, 2 * 1024 * 1024)
}

fn libraries(root: &Path) -> Vec<PathBuf> {
    let mut libraries = vec![root.to_path_buf()];
    let Some(text) = read_vdf(&root.join("steamapps/libraryfolders.vdf")) else {
        return libraries;
    };
    let Ok(vdf) = keyvalues_parser::parse(text.trim_start_matches('\u{feff}')) else {
        return libraries;
    };
    if !vdf.key.eq_ignore_ascii_case("libraryfolders") {
        return libraries;
    }
    if let Some(entries) = vdf.value.get_obj() {
        libraries.extend(entries.iter().filter_map(|(key, values)| {
            key.parse::<u32>().ok()?;
            let entry = values.first()?;
            let path = entry
                .get_str()
                .or_else(|| value(entry, "path")?.get_str())?;
            let path = PathBuf::from(path);
            path.is_absolute().then_some(path)
        }));
    }
    libraries
}

fn library_game(library: &Path, app: &str) -> Option<PathBuf> {
    let steamapps = library.join("steamapps");
    let manifest = read_vdf(&steamapps.join(format!("appmanifest_{app}.acf")))?;
    let vdf = keyvalues_parser::parse(manifest.trim_start_matches('\u{feff}')).ok()?;
    if !vdf.key.eq_ignore_ascii_case("AppState") || value(&vdf.value, "appid")?.get_str()? != app {
        return None;
    }
    let dir = value(&vdf.value, "installdir")?.get_str()?;
    // A manifest names one directory inside steamapps/common.
    let mut components = Path::new(dir).components();
    if !matches!(components.next(), Some(Component::Normal(_))) || components.next().is_some() {
        return None;
    }
    let install = steamapps.join("common").join(dir);
    has_game(&install).then_some(install)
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

fn inspect_steam(app: &str, plan: Option<&CommandSpec>) -> (Option<PathBuf>, Option<String>) {
    let mut roots: Vec<_> = steam_roots(plan)
        .into_iter()
        .filter(|root| root.is_absolute())
        .filter_map(|root| root.canonicalize().ok())
        .collect();
    let mut seen = std::collections::HashSet::new();
    roots.retain(|root| seen.insert(root.clone()));
    for root in &roots {
        if let Some(game) = libraries(root)
            .iter()
            .find_map(|library| library_game(library, app))
        {
            return (Some(game), steam_tool(root, app));
        }
    }
    (None, roots.iter().find_map(|root| steam_tool(root, app)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_the_manifest_entry_and_game_files_in_a_secondary_library() {
        let root = std::env::temp_dir().join(format!("aethergate-install-{}", std::process::id()));
        let client = root.join("client");
        let library = root.join("library");
        let game = library.join("steamapps/common/FFXIV/game");
        fs::create_dir_all(&game).unwrap();
        fs::create_dir_all(client.join("steamapps")).unwrap();
        fs::create_dir_all(client.join("config")).unwrap();
        fs::write(
            client.join("steamapps/libraryfolders.vdf"),
            format!(
                r#""libraryfolders" {{ "1" {{ "path" "{}" }} }}"#,
                library.display()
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
        assert_eq!(libraries(&client), [client.clone(), library.clone()]);
        assert_eq!(steam_tool(&client, "39210").as_deref(), Some("XLCore"));
        assert!(library_game(&library, "39210").is_none());
        fs::write(game.join("ffxiv_dx11.exe"), "").unwrap();
        let found = library_game(&library, "39210").unwrap();
        assert_eq!(version(&found).as_deref(), Some("2026.01.01.0000.0000"));
        assert!(library_game(&library, "312060").is_none());
        fs::remove_dir_all(root).unwrap();
    }
}
