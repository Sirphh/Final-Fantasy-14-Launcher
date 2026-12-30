//! One installation holds two interfaces as separate executables. The standard one is
//! the entry point for shortcuts, Steam and the command line. It opens the Qt interface
//! as a child, so a Qt interface that cannot start never locks the player out.
use crate::LauncherConfig;
use serde::{Deserialize, Serialize};
use std::{
    env,
    ffi::OsString,
    io,
    path::{Path, PathBuf},
    process::{Command, ExitStatus},
};

const STANDARD: &str = "ffxiv-native-launcher";
const QT: &str = "aethergate-qml";

/// Tells the Qt interface that the standard one is waiting for its exit status.
pub const SUPERVISED: &str = "--supervised";
/// The exit status of a supervised Qt interface after the player chose the standard one.
pub const SWITCHED: u8 = 75;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Interface {
    #[default]
    Standard,
    Qt,
}

impl Interface {
    pub(crate) fn is_standard(&self) -> bool {
        *self == Self::Standard
    }

    /// The window that opens reports a problem with the settings file.
    pub fn saved() -> Self {
        LauncherConfig::try_load()
            .map(|config| config.interface)
            .unwrap_or_default()
    }

    /// The interface this process shows, whatever the saved choice is.
    pub(crate) fn running() -> Self {
        let qt = current_program().is_some_and(|path| path.file_stem() == Some(QT.as_ref()));
        if qt { Self::Qt } else { Self::Standard }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Standard => "Standard",
            Self::Qt => "Qt",
        }
    }

    /// The executable installed beside this one. Windows releases have no Qt interface.
    pub fn program(self) -> Option<PathBuf> {
        let name = match self {
            Self::Standard => STANDARD,
            Self::Qt => QT,
        };
        let path = current_program()?.with_file_name(format!("{name}{}", env::consts::EXE_SUFFIX));
        path.is_file().then_some(path)
    }
}

/// The running launcher. AppRun can start it through the dynamic linker. The system then
/// reports the linker, and argv[0] still names the launcher.
pub(crate) fn current_program() -> Option<PathBuf> {
    env::current_exe()
        .ok()
        .into_iter()
        .chain(env::args_os().next().map(PathBuf::from))
        .find(|path| {
            path.is_absolute()
                && path
                    .file_stem()
                    .is_some_and(|name| name == STANDARD || name == QT)
        })
}

/// The directory mounted by the AppImage that contains the running launcher.
#[cfg(unix)]
pub(crate) fn appdir() -> Option<PathBuf> {
    let appdir = PathBuf::from(env::var_os("APPDIR")?);
    (current_program()?.parent() == Some(&appdir.join("usr/bin"))).then_some(appdir)
}

/// The program that opens the saved interface. Look it up at startup, because a package
/// update can replace the running file.
pub fn entry_point() -> Option<PathBuf> {
    // AppRun also supplies libraries that the system may lack.
    #[cfg(unix)]
    if let Some(appdir) = appdir() {
        return Some(appdir.join("AppRun"));
    }
    Interface::Standard.program()
}

/// Start over at the entry point after the last window closed. Linux replaces this
/// process, so its caller only sees a failure. On Windows, exit after this returns.
pub fn reopen(entry: &Path, arguments: &[OsString]) -> io::Result<()> {
    let mut command = Command::new(entry);
    command.args(arguments);
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        Err(command.exec())
    }
    #[cfg(windows)]
    command.spawn().map(drop)
}

#[derive(Debug, PartialEq, Eq)]
pub enum Closed {
    /// The player closed Aethergate.
    Finished,
    /// The player switched to the standard interface.
    Switched,
    /// The Qt interface could not start or stopped unexpectedly.
    Failed,
}

/// Open the Qt interface and wait for it. The caller must not have opened a window yet.
pub fn run_qt(program: &Path, arguments: &[OsString]) -> Closed {
    match Command::new(program)
        .arg(SUPERVISED)
        .args(arguments)
        .status()
    {
        Ok(status) if status.success() || stopped(status) => Closed::Finished,
        Ok(status) if status.code() == Some(SWITCHED.into()) => Closed::Switched,
        Ok(status) => {
            eprintln!("{} stopped: {status}", program.display());
            Closed::Failed
        }
        Err(error) => {
            eprintln!("Could not start {}: {error}", program.display());
            Closed::Failed
        }
    }
}

/// Ending the process from outside, such as at logout, is not a failure of the interface.
#[cfg(unix)]
fn stopped(status: ExitStatus) -> bool {
    use std::os::unix::process::ExitStatusExt;
    matches!(
        status.signal(),
        Some(libc::SIGHUP | libc::SIGINT | libc::SIGKILL | libc::SIGTERM)
    )
}

#[cfg(windows)]
fn stopped(_: ExitStatus) -> bool {
    false
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::{fs, os::unix::process::CommandExt};

    /// Linux refuses to run a program that is open for writing. Another process writes it,
    /// because a child that another test starts meanwhile would inherit the open file.
    fn script(path: &Path, body: &str) {
        let status = Command::new("/bin/sh")
            .arg("-c")
            .arg("printf '%s\\n' '#!/bin/sh' \"$2\" > \"$1\" && chmod 755 \"$1\"")
            .args(["sh".as_ref(), path.as_os_str(), body.as_ref()])
            .status()
            .unwrap();
        assert!(status.success());
    }

    #[test]
    fn the_exit_status_decides_which_interface_comes_next() {
        let root = tempfile::tempdir().unwrap();
        let program = root.path().join(QT);
        let log = root.path().join("arguments");
        for (body, expected) in [
            ("exit 0", Closed::Finished),
            ("exit 75", Closed::Switched),
            ("exit 1", Closed::Failed),
            ("exit 127", Closed::Failed),
            ("kill -TERM $$", Closed::Finished),
            ("kill -ABRT $$", Closed::Failed),
        ] {
            script(
                &program,
                &format!("printf '%s ' \"$@\" > '{}'\n{body}", log.display()),
            );
            assert_eq!(run_qt(&program, &["--offline".into()]), expected, "{body}");
            assert_eq!(fs::read_to_string(&log).unwrap(), "--supervised --offline ");
        }
        fs::remove_file(&program).unwrap();
        assert_eq!(run_qt(&program, &[]), Closed::Failed);
    }

    #[test]
    fn finds_the_other_interface_beside_the_running_one() {
        // Model AppRun starting the launcher through the dynamic linker.
        let Some(root) = env::var_os("AETHERGATE_INTERFACE_FIXTURE").map(PathBuf::from) else {
            for name in [STANDARD, QT] {
                let root = tempfile::tempdir().unwrap();
                let bin = root.path().join("usr/bin");
                fs::create_dir_all(&bin).unwrap();
                script(&bin.join(STANDARD), "");
                let child = Command::new(env::current_exe().unwrap())
                    .arg0(bin.join(name))
                    .args(["--exact", std::thread::current().name().unwrap()])
                    .env("AETHERGATE_INTERFACE_FIXTURE", root.path())
                    .env_remove("APPDIR")
                    .output()
                    .unwrap();
                assert!(
                    child.status.success(),
                    "{}",
                    String::from_utf8_lossy(&child.stdout)
                );
            }
            return;
        };
        let bin = root.join("usr/bin");
        let name = env::args_os().next().unwrap();
        let qt = Path::new(&name).ends_with(QT);
        assert_eq!(Interface::running() == Interface::Qt, qt);
        assert_eq!(Interface::Standard.program(), Some(bin.join(STANDARD)));
        assert_eq!(Interface::Qt.program(), None);
        script(&bin.join(QT), "");
        assert_eq!(Interface::Qt.program(), Some(bin.join(QT)));
        assert_eq!((appdir(), entry_point()), (None, Some(bin.join(STANDARD))));
        // SAFETY: This child process runs a single test.
        unsafe { env::set_var("APPDIR", "/another/mounted/image") };
        assert_eq!(appdir(), None);
        unsafe { env::set_var("APPDIR", &root) };
        assert_eq!(appdir().as_deref(), Some(root.as_path()));
        assert_eq!(entry_point(), Some(root.join("AppRun")));
    }
}
