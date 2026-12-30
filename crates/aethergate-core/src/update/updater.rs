//! One updater per application window. Only the owner changes state. Workers
//! send progress and one final result, without holding a lock across UI work.
use super::{Frontend, Installation, Release, check};
#[cfg(unix)]
use super::{Progress, Staged, desktop, download};
use async_channel::Receiver;
use blocking::unblock;
#[cfg(unix)]
use std::path::PathBuf;

pub struct Updater {
    installation: Installation,
    offline: bool,
    release: Option<Release>,
    state: State,
}

pub enum State {
    Idle,
    Checking,
    Current,
    Failed(String),
    #[cfg(unix)]
    Downloading(Progress),
    #[cfg(unix)]
    Ready(Staged),
    #[cfg(unix)]
    Installing,
    #[cfg(unix)]
    Installed(PathBuf),
}

pub enum UpdateEvent {
    Checked(Result<Option<Box<Release>>, String>),
    #[cfg(unix)]
    Progress(Progress),
    #[cfg(unix)]
    Downloaded(Result<Staged, String>),
    #[cfg(unix)]
    Installed(Result<PathBuf, String>),
}

impl Updater {
    /// Detect the existing Aethergate package and repair its AppImage shortcut
    /// even in offline mode. Package IDs and asset names are for GPUI.
    pub fn for_gpui(offline: bool) -> Self {
        Self::new(Frontend::Gpui, offline)
    }

    /// Detect the QML package and repair only its own AppImage shortcut.
    pub fn for_qml(offline: bool) -> Self {
        Self::new(Frontend::Qml, offline)
    }

    fn new(frontend: Frontend, offline: bool) -> Self {
        let installation = Installation::detect_for(frontend);
        #[cfg(unix)]
        if let Some(Ok(target)) = installation.image() {
            let path = target.path.clone();
            unblock(move || desktop::repair_for(frontend, &path)).detach();
        }
        Self {
            installation,
            offline,
            release: None,
            state: State::Idle,
        }
    }

    pub fn installation(&self) -> &Installation {
        &self.installation
    }

    pub fn release(&self) -> Option<&Release> {
        self.release.as_ref()
    }

    pub fn state(&self) -> &State {
        &self.state
    }

    #[cfg(windows)]
    pub fn installing(&self) -> bool {
        false
    }

    #[cfg(windows)]
    pub fn in_progress(&self) -> bool {
        false
    }

    #[cfg(unix)]
    pub fn installing(&self) -> bool {
        matches!(self.state, State::Installing)
    }

    #[cfg(unix)]
    pub fn in_progress(&self) -> bool {
        matches!(
            self.state,
            State::Downloading(_) | State::Ready(_) | State::Installing
        )
    }

    pub fn can_check(&self) -> bool {
        !self.offline && matches!(self.state, State::Idle | State::Current | State::Failed(_))
    }

    pub fn start_automatic_check(
        &mut self,
        config: &crate::LauncherConfig,
    ) -> Option<Receiver<UpdateEvent>> {
        if !config.automatic_update_checks {
            return None;
        }
        self.start_check()
    }

    pub fn start_check(&mut self) -> Option<Receiver<UpdateEvent>> {
        if !self.can_check() {
            return None;
        }
        self.release = None;
        self.state = State::Checking;
        let frontend = self.installation.frontend();
        let package = self.installation.package();
        let (tx, rx) = async_channel::bounded(1);
        unblock(move || {
            let _ = tx.send_blocking(UpdateEvent::Checked(
                check(frontend, package).map(|release| release.map(Box::new)),
            ));
        })
        .detach();
        Some(rx)
    }

    #[cfg(unix)]
    pub fn start_download(&mut self) -> Option<Receiver<UpdateEvent>> {
        if !self.can_check() {
            return None;
        }
        let Some(Ok(target)) = self.installation.image() else {
            return None;
        };
        let release = self.release.as_ref()?;
        if !matches!(
            release.action(&self.installation),
            super::UpdateAction::DownloadAppImage
        ) {
            return None;
        }
        let release = release.clone();
        let target = target.clone();
        self.state = State::Downloading(Progress::default());
        let (tx, rx) = async_channel::bounded(1);
        unblock(move || {
            let result = download(&release, target, |reading| {
                // A slow consumer can skip intermediate samples, never the result.
                let _ = tx.try_send(UpdateEvent::Progress(reading));
            });
            let _ = tx.send_blocking(UpdateEvent::Downloaded(result));
        })
        .detach();
        Some(rx)
    }

    #[cfg(unix)]
    pub fn discard(&mut self) {
        if matches!(self.state, State::Ready(_)) {
            self.state = State::Idle;
        }
    }

    /// Call only after user confirmation and while Play is idle.
    #[cfg(unix)]
    pub fn start_install(&mut self) -> Option<Receiver<UpdateEvent>> {
        if !matches!(self.state, State::Ready(_)) {
            return None;
        }
        let State::Ready(staged) = std::mem::replace(&mut self.state, State::Installing) else {
            unreachable!()
        };
        let (tx, rx) = async_channel::bounded(1);
        unblock(move || {
            let path = staged.target_path().to_owned();
            let frontend = staged.target.frontend;
            let result = staged
                .install()
                .inspect(|_| desktop::repair_for(frontend, &path));
            let _ = tx.send_blocking(UpdateEvent::Installed(result));
        })
        .detach();
        Some(rx)
    }

    /// Apply each event from the active operation in order on the owning thread.
    pub fn apply(&mut self, event: UpdateEvent) {
        self.state = match (&self.state, event) {
            (State::Checking, UpdateEvent::Checked(result)) => match result {
                Ok(Some(release)) if release.frontend != self.installation.frontend() => {
                    State::Failed("The update belongs to a different launcher.".into())
                }
                Ok(Some(release)) => {
                    self.release = Some(*release);
                    State::Idle
                }
                Ok(None) => State::Current,
                Err(error) => State::Failed(error),
            },
            #[cfg(unix)]
            (State::Downloading(_), UpdateEvent::Progress(progress)) => {
                State::Downloading(progress)
            }
            #[cfg(unix)]
            (State::Downloading(_), UpdateEvent::Downloaded(result)) => match result {
                Ok(staged) if matches!(self.installation.image(), Some(Ok(target)) if target == &staged.target) => {
                    State::Ready(staged)
                }
                Ok(_) => State::Failed("The download targets another AppImage.".into()),
                Err(error) => State::Failed(error),
            },
            #[cfg(unix)]
            (State::Installing, UpdateEvent::Installed(result)) => match result {
                Ok(backup) => State::Installed(backup),
                Err(error) => State::Failed(error),
            },
            _ => return,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offline_and_active_updates_prevent_another_check() {
        for mut updater in [Updater::for_gpui(true), Updater::for_qml(true)] {
            assert!(updater.start_check().is_none());
            let mut cfg = crate::LauncherConfig::default();
            assert!(updater.start_automatic_check(&cfg).is_none());
            updater.offline = false;
            cfg.automatic_update_checks = false;
            assert!(updater.start_automatic_check(&cfg).is_none());
            assert!(updater.can_check());
            updater.state = State::Checking;
            assert!(updater.start_check().is_none());
            updater.apply(UpdateEvent::Checked(Ok(None)));
            assert!(matches!(updater.state(), State::Current));
            assert!(updater.can_check());
            updater.apply(UpdateEvent::Checked(Err("late response".into())));
            assert!(matches!(updater.state(), State::Current));
        }
    }

    #[cfg(unix)]
    #[test]
    fn qml_appimage_rejects_foreign_events_and_repairs_only_its_own_shortcut() {
        use crate::update::{
            AppImage,
            desktop::Shortcut,
            tests::{UPDATED, fake_image, stage},
        };
        use std::{env, fs, os::unix::process::CommandExt, process::Command};

        // Model AppRun invoking the loader with the mounted executable in argv[0].
        let Some(root) = env::var_os("AETHERGATE_QML_FIXTURE") else {
            let root = tempfile::tempdir().unwrap();
            let image = fake_image(root.path());
            let child = Command::new(env::current_exe().unwrap())
                .arg0(root.path().join("usr/bin/aethergate-qml"))
                .args(["--exact", std::thread::current().name().unwrap()])
                .env_clear()
                .env("AETHERGATE_QML_FIXTURE", root.path())
                .env("HOME", root.path())
                .env("XDG_DATA_DIRS", root.path().join("system"))
                .env("APPDIR", root.path())
                .env("APPIMAGE", image.path)
                .output()
                .unwrap();
            assert!(
                child.status.success(),
                "{}",
                String::from_utf8_lossy(&child.stdout)
            );
            return;
        };

        let mut updater = Updater::for_qml(false);
        assert!(matches!(Installation::detect(), Installation::Other));
        let Some(Ok(target)) = updater.installation().image().cloned() else {
            panic!("QML AppImage not detected")
        };
        let foreign = AppImage::open(target.path.clone(), Frontend::Gpui).unwrap();
        updater.state = State::Downloading(Progress::default());
        updater.apply(UpdateEvent::Downloaded(Ok(stage(foreign, UPDATED))));
        assert!(matches!(updater.state(), State::Failed(_)));
        assert!(updater.start_install().is_none());

        updater.state = State::Downloading(Progress::default());
        updater.apply(UpdateEvent::Downloaded(Ok(stage(target.clone(), UPDATED))));
        let events = updater.start_install().unwrap();
        updater.apply(events.recv_blocking().unwrap());
        assert!(matches!(updater.state(), State::Installed(backup) if backup.is_file()));
        assert_eq!(fs::read(&target.path).unwrap(), UPDATED);
        assert_eq!(
            desktop::shortcut_target_for(Frontend::Qml),
            Shortcut::Target(target.path)
        );
        assert_eq!(desktop::shortcut_target(), Shortcut::Missing);
        assert!(
            !PathBuf::from(root)
                .join(".local/share/ffxiv-native-launcher")
                .exists()
        );
    }

    #[cfg(unix)]
    #[test]
    fn download_events_require_a_verified_stage_before_install() {
        let mut updater = Updater::for_gpui(false);
        assert!(updater.start_download().is_none());
        updater.state = State::Downloading(Progress::default());
        assert!(updater.in_progress());
        assert!(updater.start_install().is_none());
        updater.apply(UpdateEvent::Progress(Progress {
            bytes: 1234,
            bytes_per_second: 23,
        }));
        assert!(matches!(
            updater.state(),
            State::Downloading(Progress { bytes: 1234, .. })
        ));
        updater.apply(UpdateEvent::Downloaded(Err("checksum mismatch".into())));
        assert!(!updater.in_progress());
        assert!(updater.start_install().is_none());
        assert!(
            matches!(updater.state(), State::Failed(message) if message == "checksum mismatch")
        );
        assert!(updater.can_check());
    }
}
