use std::{
    fs,
    io::{self, Write},
    os::unix::fs::{MetadataExt, PermissionsExt, symlink},
    path::{Path, PathBuf},
};

use crate::{Edition, LauncherConfig, integrated};

use crate::{
    files, install,
    interface::{self, Interface},
    update,
};

const BINARY: &str = "XIVLauncher.Core";
const COPY_PREFIX: &str = "xlcore-";
const HOOK: &[u8] = include_bytes!("../../../../packaging/xlm/aethergate.sh");
/// Starts the AppImage as usual if it can mount itself. Without FUSE it has to unpack itself,
/// which leaves 150 MB in the temporary folder.
const APPIMAGE_BRIDGE: &[u8] = b"#!/bin/sh
image=${0%/*}/aethergate-appimage
\"$image\" --version </dev/null >/dev/null 2>&1 || export APPIMAGE_EXTRACT_AND_RUN=1
exec \"$image\" \"$@\"
";
/// The bridge up to version 1.0.0, which always unpacked the image.
const UNPACKING_BRIDGE: &[u8] =
    b"#!/bin/sh\nAPPIMAGE_EXTRACT_AND_RUN=1 exec \"${0%/*}/aethergate-appimage\" \"$@\"\n";

#[derive(Clone, PartialEq, Eq)]
pub enum Target {
    Standalone,
    Steam(PathBuf),
}

#[derive(Clone)]
pub struct Request {
    /// The publish folder to install. None keeps the companion already in XLM.
    pub source: Option<PathBuf>,
    pub replaces: bool,
    pub target: Target,
    pub steam_trial: bool,
}

pub fn data_directory() -> Result<PathBuf, String> {
    let data = files::xdg_directory("XDG_DATA_HOME", ".local/share")
        .ok_or("Could not locate your user data folder.")?;
    Ok(data.join("ffxiv-native-launcher/companions"))
}

pub fn source_for(command: &Path) -> Option<PathBuf> {
    let plan = integrated::companion(command).ok()?;
    let path = plan.program.canonicalize().ok()?;
    let directory = path.parent()?;
    validate_source(directory).ok()?;
    Some(directory.to_owned())
}

pub fn validate_source(directory: &Path) -> Result<(), String> {
    // The build is a single executable beside its native libraries.
    let missing = [BINARY, "libskeychain.so", "libsteam_api64.so"]
        .iter()
        .any(|name| !directory.join(name).is_file());
    if !directory.is_absolute()
        || missing
        || integrated::companion(&directory.join(BINARY)).is_err()
    {
        return Err(
            "Choose the complete Linux publish folder from the Aethergate companion build guide."
                .into(),
        );
    }
    Ok(())
}

impl Request {
    /// Install after approval.
    pub fn install(self) -> Result<Option<PathBuf>, String> {
        if !cfg!(target_arch = "x86_64") {
            return Err("The supported companion build targets x86-64 Linux.".into());
        }
        match self.target {
            Target::Standalone => {
                let source = self
                    .source
                    .ok_or("Choose a companion publish folder first.")?;
                let directory = stage_publish(&source, &data_directory()?)?;
                verify(&directory.path().join(BINARY), Edition::Windows, false)?;
                Ok(Some(directory.keep().join(BINARY)))
            }
            Target::Steam(tool) => {
                let bridge = Bridge::detect()?;
                install_steam(
                    &tool,
                    self.source.as_deref(),
                    &bridge,
                    self.steam_trial,
                    data_directory,
                )?;
                Ok(None)
            }
        }
    }
}

fn verify(path: &Path, edition: Edition, steam_trial: bool) -> Result<(), String> {
    let config = LauncherConfig {
        edition,
        steam_trial,
        ..LauncherConfig::default()
    };
    integrated::verify_companion(&config, integrated::companion(path)?)
        .map_err(|error| format!("The companion could not complete its startup check. {error}"))
}

enum Bridge {
    Native(PathBuf),
    AppImage(PathBuf),
}

impl Bridge {
    fn detect() -> Result<Self, String> {
        if let Some(path) = update::appimage_path() {
            return path.map(Self::AppImage);
        }
        // Every package has the standard executable. A Qt development build can be alone.
        Interface::Standard
            .program()
            .or_else(interface::current_program)
            .map(Self::Native)
            .ok_or_else(|| {
                "Could not identify the Aethergate executable for the Steam bridge.".into()
            })
    }
}

fn stage_publish(source: &Path, data: &Path) -> Result<tempfile::TempDir, String> {
    validate_source(source)?;
    let stage = || -> io::Result<tempfile::TempDir> {
        let source = source.canonicalize()?;
        files::create_folder(data)?;
        let data = data.canonicalize()?;
        if data.starts_with(&source) {
            return Err(io::Error::other(
                "choose a publish folder outside the install destination",
            ));
        }
        let directory = files::temporary_folder(&data, COPY_PREFIX)?;
        copy_publish(&source, directory.path())?;
        Ok(directory)
    };
    stage().map_err(|error| format!("Could not install the companion: {error}"))
}

fn copy_publish(source: &Path, destination: &Path) -> io::Result<()> {
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let target = destination.join(entry.file_name());
        if kind.is_dir() {
            fs::create_dir(&target)?;
            copy_publish(&entry.path(), &target)?;
        } else if kind.is_file() {
            fs::copy(entry.path(), &target)?;
            let mode = entry.metadata()?.permissions().mode() & 0o777;
            fs::set_permissions(target, fs::Permissions::from_mode(mode))?;
        } else {
            return Err(io::Error::other(
                "the publish folder must contain only regular files and directories",
            ));
        }
    }
    Ok(())
}

fn install_steam(
    tool: &Path,
    source: Option<&Path>,
    bridge: &Bridge,
    trial: bool,
    data_directory: impl FnOnce() -> Result<PathBuf, String>,
) -> Result<(), String> {
    let tool = tool
        .canonicalize()
        .map_err(|error| format!("Could not locate XLM: {error}"))?;
    let bridge_program = match bridge {
        Bridge::Native(path) | Bridge::AppImage(path) => path,
    };
    if integrated::companion(bridge_program).is_err() {
        return Err("Could not find the Aethergate executable for the Steam bridge. Reopen Aethergate and try again.".into());
    }
    if !install::supports_aethergate_hook(&tool) {
        return Err(
            "Install XLCore [XLM] 0.4.0 with pre-launch hook support, then scan again.".into(),
        );
    }
    let owned_directory = |path: &Path| -> io::Result<()> {
        let meta = fs::symlink_metadata(path)?;
        if meta.is_dir() && meta.uid() == rustix::process::geteuid().as_raw() {
            Ok(())
        } else {
            Err(io::Error::other(format!(
                "{} must be a directory owned by your account",
                path.display()
            )))
        }
    };
    let setup = || -> io::Result<_> {
        owned_directory(&tool)?;
        let extensions = tool.join("prelaunch.d");
        let bundle = tool.join("aethergate");
        for path in [&extensions, &bundle] {
            match fs::create_dir(path) {
                Ok(()) => {}
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error),
            }
            owned_directory(path)?;
        }
        Ok((bundle, extensions.join("aethergate.sh")))
    };
    let steam_error = |error| format!("Could not install Aethergate’s Steam components: {error}");
    let (bundle, hook) = setup().map_err(steam_error)?;
    let hook_installed = match fs::symlink_metadata(&hook) {
        Ok(meta) if meta.is_file() && meta.len() == HOOK.len() as u64
            && fs::read(&hook).is_ok_and(|contents| contents == HOOK) => true,
        Ok(_) => return Err("An existing Aethergate pre-launch hook differs from this build. Review the Steam setup guide before replacing it.".into()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => false,
        Err(error) => return Err(steam_error(error)),
    };

    let companion = install::xlm_companion(&tool);
    if let Some(source) = source {
        let directory = stage_publish(source, &data_directory()?)?;
        verify(&directory.path().join(BINARY), Edition::Steam, trial)?;
        publish_copy(directory.path(), companion.parent().unwrap()).map_err(steam_error)?;
        let _ = directory.keep();
    } else if integrated::companion(&companion).is_ok() {
        verify(&companion, Edition::Steam, trial)?;
    } else {
        return Err("Choose a companion publish folder first.".into());
    }

    let runner = bundle.join("steam-bridge");
    let image = bundle.join("aethergate-appimage");
    // Replace the links left when the launcher that installed them was moved or
    // removed. They lead nowhere, so nothing is lost.
    if abandoned(&image) {
        if is_appimage_bridge(&runner) {
            fs::remove_file(&runner).map_err(steam_error)?;
        }
        fs::remove_file(&image).map_err(steam_error)?;
    }
    if abandoned(&runner) {
        fs::remove_file(&runner).map_err(steam_error)?;
    }
    match fs::symlink_metadata(&runner) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => match bridge {
            Bridge::Native(program) => symlink(program, &runner).map_err(steam_error)?,
            Bridge::AppImage(program) => {
                match symlink(program, &image) {
                    Ok(()) => {}
                    Err(error)
                        if error.kind() == io::ErrorKind::AlreadyExists
                            && fs::read_link(&image)
                                .as_deref()
                                .is_ok_and(|path| path == program) => {}
                    Err(error) => return Err(steam_error(error)),
                }
                write_file(&runner, APPIMAGE_BRIDGE, 0o755, false).map_err(steam_error)?;
            }
        },
        Ok(_) if has_text(&runner, UNPACKING_BRIDGE) => {
            write_file(&runner, APPIMAGE_BRIDGE, 0o755, true).map_err(steam_error)?;
        }
        Ok(_) if integrated::companion(&runner).is_ok() => {}
        Ok(_) => return Err(
            "The existing Steam bridge is unavailable. Review the Steam setup guide to repair it."
                .into(),
        ),
        Err(error) => return Err(steam_error(error)),
    }
    // Publish the hook last, after its companion and bridge are available.
    if integrated::companion(&runner).is_err() {
        return Err("The Steam bridge could not be started. Check that Aethergate is still installed at its original path.".into());
    }
    if !hook_installed {
        write_file(&hook, HOOK, 0o644, false).map_err(steam_error)?;
    }
    Ok(())
}

/// Point XLM at a verified copy. The copy it replaces is removed. A folder that was
/// installed by hand stays beside it as `xlcore-previous`.
fn publish_copy(copy: &Path, link: &Path) -> io::Result<()> {
    let backup = (1..)
        .map(|n| match n {
            1 => link.with_file_name("xlcore-previous"),
            _ => link.with_file_name(format!("xlcore-previous-{n}")),
        })
        .find(|path| fs::symlink_metadata(path).is_err())
        .unwrap();
    match fs::rename(link, &backup) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return symlink(copy, link),
        result => result?,
    }
    if let Err(error) = symlink(copy, link) {
        let _ = fs::rename(&backup, link);
        return Err(error);
    }
    let previous = fs::read_link(&backup)
        .ok()
        .filter(|path| copy.parent().is_some_and(|data| is_copy(path, data)));
    if let Some(previous) = previous {
        fs::remove_file(&backup)?;
        let _ = fs::remove_dir_all(previous);
    }
    Ok(())
}

/// Whether Aethergate made this folder in its data directory.
fn is_copy(directory: &Path, data: &Path) -> bool {
    directory.parent() == Some(data)
        && directory
            .file_name()
            .is_some_and(|name| name.as_encoded_bytes().starts_with(COPY_PREFIX.as_bytes()))
}

/// Remove our copy of a companion after a newer copy took its place in the settings.
/// Companions installed by hand and copies that are still in use stay.
pub(super) fn remove_replaced(previous: &Path, current: &Path) {
    let Some(data) = data_directory().ok().and_then(|d| d.canonicalize().ok()) else {
        return;
    };
    let copy = |command: &Path| {
        let directory = command.parent().filter(|path| is_copy(path, &data));
        directory.map(Path::to_owned)
    };
    let (Some(old), Some(new)) = (copy(previous), copy(current)) else {
        return;
    };
    let inside = |path: io::Result<PathBuf>| path.is_ok_and(|path| path.starts_with(&old));
    let running = || {
        fs::read_dir("/proc").is_ok_and(|mut processes| {
            processes.any(|process| {
                process.is_ok_and(|process| inside(fs::read_link(process.path().join("exe"))))
            })
        })
    };
    let linked = || {
        let companions = install::xlm_companions();
        companions.iter().any(|path| inside(path.canonicalize()))
    };
    if old != new && !linked() && !running() {
        let _ = fs::remove_dir_all(old);
    }
}

/// Whether the bridge installed in XLM still leads to an Aethergate executable.
pub fn has_steam_bridge(tool: &Path) -> bool {
    let bundle = tool.join("aethergate");
    let runner = bundle.join("steam-bridge");
    runner.is_file()
        && !(is_appimage_bridge(&runner) && abandoned(&bundle.join("aethergate-appimage")))
}

fn is_appimage_bridge(runner: &Path) -> bool {
    has_text(runner, APPIMAGE_BRIDGE) || has_text(runner, UNPACKING_BRIDGE)
}

fn has_text(path: &Path, text: &[u8]) -> bool {
    fs::metadata(path).is_ok_and(|meta| meta.is_file() && meta.len() == text.len() as u64)
        && fs::read(path).is_ok_and(|contents| contents == text)
}

fn abandoned(link: &Path) -> bool {
    fs::symlink_metadata(link).is_ok_and(|meta| meta.is_symlink())
        && fs::metadata(link).is_err_and(|error| error.kind() == io::ErrorKind::NotFound)
}

fn write_file(path: &Path, content: &[u8], mode: u32, replace: bool) -> io::Result<()> {
    let mut stage = tempfile::NamedTempFile::new_in(path.parent().unwrap())?;
    stage.write_all(content)?;
    stage
        .as_file()
        .set_permissions(fs::Permissions::from_mode(mode))?;
    stage.as_file().sync_all()?;
    if replace {
        stage.persist(path)?;
    } else {
        stage.persist_noclobber(path)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn publish(root: &Path, hello: &str) -> PathBuf {
        let source = root.join("published files");
        fs::create_dir(&source).unwrap();
        fs::write(source.join("libskeychain.so"), b"library").unwrap();
        fs::write(source.join("libsteam_api64.so"), b"library").unwrap();
        fs::create_dir(source.join("lib")).unwrap();
        fs::write(source.join("lib/native.so"), b"library").unwrap();
        fs::write(
            source.join(BINARY),
            format!("#!/bin/sh\nprintf '%s\\n' '{hello}' >&0\nread message\n"),
        )
        .unwrap();
        fs::set_permissions(source.join(BINARY), fs::Permissions::from_mode(0o755)).unwrap();
        source
    }

    fn xlm(root: &Path) -> PathBuf {
        let tool = root.join("compatibilitytools.d/XLM");
        fs::create_dir_all(&tool).unwrap();
        fs::write(tool.join("xlm"), "").unwrap();
        fs::write(
            tool.join("xlm.sh"),
            "# Hook support\n. \"$tooldir/prelaunch.d/aethergate.sh\"\n",
        )
        .unwrap();
        tool
    }

    #[test]
    fn installs_verified_steam_components_without_replacing_an_existing_hook() {
        let root = tempfile::tempdir().unwrap();
        let tool = xlm(root.path());
        let data = root.path().join("companion copies");
        let source = publish(
            root.path(),
            r#"{"type":"hello","version":2,"capabilities":["login","patch","cancel_prompt"],"steam_app_id":312060}"#,
        );
        let bridge = Bridge::Native(source.join(BINARY));

        install_steam(&tool, Some(&source), &bridge, true, || Ok(data.clone())).unwrap();
        let hook = tool.join("prelaunch.d/aethergate.sh");
        assert_eq!(fs::read(&hook).unwrap(), HOOK);
        assert_eq!(
            fs::read_link(tool.join("aethergate/steam-bridge")).unwrap(),
            source.join(BINARY)
        );
        let installed = install::xlm_companion(&tool);
        assert_eq!(
            fs::read(installed.parent().unwrap().join("lib/native.so")).unwrap(),
            b"library"
        );
        assert_eq!(fs::read_dir(&data).unwrap().count(), 1);
        // Only the player may change the program that receives the password.
        for folder in [&data, installed.parent().unwrap()] {
            assert_eq!(fs::metadata(folder).unwrap().mode() & 0o777, 0o700);
        }
        install_steam(&tool, None, &bridge, true, || {
            panic!("copy should be reused")
        })
        .unwrap();

        fs::write(&hook, "existing hook").unwrap();
        let report = install_steam(&tool, None, &bridge, true, || Ok(data));
        assert!(
            report
                .unwrap_err()
                .contains("existing Aethergate pre-launch hook")
        );
        assert_eq!(fs::read_to_string(hook).unwrap(), "existing hook");
    }

    #[test]
    fn a_bridge_left_by_a_removed_launcher_is_replaced_and_a_working_one_is_kept() {
        let root = tempfile::tempdir().unwrap();
        let tool = xlm(root.path());
        let source = publish(
            root.path(),
            r#"{"type":"hello","version":2,"capabilities":["login","patch","cancel_prompt"],"steam_app_id":39210}"#,
        );
        let program = |name: &str| {
            let path = root.path().join(name);
            fs::copy(source.join(BINARY), &path).unwrap();
            path
        };
        let install = |bridge: &Bridge| {
            let data = root.path().join("companion copies");
            install_steam(&tool, Some(&source), bridge, false, || Ok(data)).unwrap();
            assert!(has_steam_bridge(&tool));
        };
        let runner = tool.join("aethergate/steam-bridge");
        let image = tool.join("aethergate/aethergate-appimage");
        let (deb, build) = (program("ffxiv-native-launcher"), program("local build"));
        let (first, second) = (program("one.AppImage"), program("two.AppImage"));

        install(&Bridge::Native(deb.clone()));
        install(&Bridge::Native(build.clone()));
        assert_eq!(fs::read_link(&runner).unwrap(), deb);
        fs::remove_file(deb).unwrap();
        assert!(!has_steam_bridge(&tool));
        install(&Bridge::AppImage(first.clone()));
        assert_eq!(fs::read(&runner).unwrap(), APPIMAGE_BRIDGE);
        assert_eq!(fs::read_link(&image).unwrap(), first);
        fs::remove_file(first).unwrap();
        assert!(!has_steam_bridge(&tool));
        install(&Bridge::AppImage(second.clone()));
        assert_eq!(fs::read_link(&image).unwrap(), second);
        fs::remove_file(second).unwrap();
        install(&Bridge::Native(build.clone()));
        assert_eq!(fs::read_link(&runner).unwrap(), build);
        assert!(fs::symlink_metadata(image).is_err());

        // Something else at that path is still left for the player to review.
        fs::remove_file(&runner).unwrap();
        fs::write(&runner, "my own bridge").unwrap();
        let report = install_steam(&tool, None, &Bridge::Native(build), false, || {
            panic!("copy should be reused")
        });
        assert!(report.unwrap_err().contains("existing Steam bridge"));
        assert_eq!(fs::read_to_string(runner).unwrap(), "my own bridge");
    }

    #[test]
    fn the_appimage_bridge_unpacks_the_image_only_if_it_cannot_mount() {
        let root = tempfile::tempdir().unwrap();
        let tool = xlm(root.path());
        let source = publish(
            root.path(),
            r#"{"type":"hello","version":2,"capabilities":["login","patch","cancel_prompt"],"steam_app_id":39210}"#,
        );
        let image = root.path().join("Aethergate.AppImage");
        let data = root.path().join("companion copies");
        let install = || {
            let bridge = Bridge::AppImage(image.clone());
            install_steam(&tool, Some(&source), &bridge, false, || Ok(data)).unwrap();
        };
        let runner = tool.join("aethergate/steam-bridge");
        let start = |mounts: bool| {
            let test = if mounts {
                "true"
            } else {
                "[ -n \"$APPIMAGE_EXTRACT_AND_RUN\" ]"
            };
            let text = format!(
                "#!/bin/sh\n{test} || exit 127\nprintf '<%s>' \"$APPIMAGE_EXTRACT_AND_RUN\" \"$@\"\n"
            );
            fs::write(&image, text).unwrap();
            // Linux refuses to run a new file while a child of another test still has it open.
            let run = |program: &Path| loop {
                let result = std::process::Command::new(program)
                    .args(["--steam-bridge", "/run/user/a socket"])
                    .env_remove("APPIMAGE_EXTRACT_AND_RUN")
                    .output();
                match result {
                    Err(error) if error.kind() == io::ErrorKind::ExecutableFileBusy => {}
                    result => return result.unwrap(),
                }
            };
            run(&image);
            let output = run(&runner);
            assert!(output.status.success());
            String::from_utf8(output.stdout).unwrap()
        };
        fs::write(&image, "").unwrap();
        fs::set_permissions(&image, fs::Permissions::from_mode(0o755)).unwrap();

        // Setup replaces the script of an earlier version. Its image is still in place.
        fs::create_dir(tool.join("aethergate")).unwrap();
        symlink(&image, tool.join("aethergate/aethergate-appimage")).unwrap();
        write_file(&runner, UNPACKING_BRIDGE, 0o755, false).unwrap();
        assert!(has_steam_bridge(&tool));
        install();
        assert_eq!(fs::read(&runner).unwrap(), APPIMAGE_BRIDGE);
        assert!(has_steam_bridge(&tool));

        assert_eq!(start(true), "<><--steam-bridge></run/user/a socket>");
        assert_eq!(start(false), "<1><--steam-bridge></run/user/a socket>");
    }

    #[test]
    fn an_update_replaces_our_copy_and_keeps_a_companion_installed_by_hand() {
        let root = tempfile::tempdir().unwrap();
        let tool = xlm(root.path());
        let data = root.path().join("companion copies");
        let source = publish(
            root.path(),
            r#"{"type":"hello","version":2,"capabilities":["login","patch","cancel_prompt"],"steam_app_id":39210}"#,
        );
        let bridge = Bridge::Native(source.join(BINARY));
        let installed = install::xlm_companion(&tool);
        let link = installed.parent().unwrap();
        let version = |text: &str| fs::write(source.join("lib/native.so"), text).unwrap();
        let current = |path: &Path| fs::read_to_string(path.join("lib/native.so")).unwrap();
        let update = || install_steam(&tool, Some(&source), &bridge, false, || Ok(data.clone()));

        // The build guide copies the publish folder into XLM.
        fs::create_dir_all(link).unwrap();
        copy_publish(&source, link).unwrap();
        for text in ["first", "second"] {
            version(text);
            update().unwrap();
            assert_eq!(current(link), text);
            assert_eq!(fs::read_dir(&data).unwrap().count(), 1);
            assert_eq!(current(&link.with_file_name("xlcore-previous")), "library");
        }

        // A link to someone else's files is only moved aside.
        let own = root.path().join("own build");
        fs::create_dir(&own).unwrap();
        copy_publish(&source, &own).unwrap();
        fs::remove_file(link).unwrap();
        symlink(&own, link).unwrap();
        version("third");
        update().unwrap();
        assert_eq!(current(link), "third");
        assert_eq!(current(&own), "second");
        assert_eq!(
            fs::read_link(link.with_file_name("xlcore-previous-2")).unwrap(),
            own
        );

        // A copy that was deleted leaves a dangling link behind.
        fs::remove_dir_all(fs::read_link(link).unwrap()).unwrap();
        version("fourth");
        update().unwrap();
        assert_eq!(current(link), "fourth");

        fs::write(source.join(BINARY), "#!/bin/sh\nexit 0\n").unwrap();
        version("broken");
        assert!(update().unwrap_err().contains("startup check"));
        assert_eq!(current(link), "fourth");
        assert_eq!(fs::read_dir(link.parent().unwrap()).unwrap().count(), 4);
    }

    #[test]
    fn incompatible_companion_is_not_published_in_xlm() {
        let root = tempfile::tempdir().unwrap();
        let tool = xlm(root.path());
        let data = root.path().join("companion copies");
        let source = publish(root.path(), r#"{"type":"hello","version":1}"#);
        let result = install_steam(
            &tool,
            Some(&source),
            &Bridge::AppImage(source.join(BINARY)),
            false,
            || Ok(data.clone()),
        );
        assert!(result.unwrap_err().contains("startup check"));
        assert!(!tool.join("prelaunch.d/aethergate.sh").exists());
        assert!(!install::xlm_companion(&tool).exists());
        assert_eq!(fs::read_dir(data).unwrap().count(), 0);
    }
}
