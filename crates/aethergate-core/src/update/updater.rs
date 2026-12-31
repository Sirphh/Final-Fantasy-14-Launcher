//! One updater per application window. Only the owner changes state. Workers
//! send progress and one final result, without holding a lock across UI work.
use super::{Installation, Release, check};
#[cfg(unix)]
use super::{
    Progress, Staged, desktop,
    download::{download, remove_unfinished},
};
use async_channel::Receiver;
use blocking::unblock;
#[cfg(unix)]
use std::{path::PathBuf, sync::Arc};

pub struct Updater {
    installation: Installation,
    offline: bool,
    release: Option<Release>,
    state: State,
    /// The worker stops once this is gone.
    #[cfg(unix)]
    download: Option<Arc<()>>,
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
    /// Detect the installed package. For an AppImage, repair its shortcut and remove
    /// what an interrupted update left behind, even in offline mode.
    pub fn new(offline: bool) -> Self {
        let installation = Installation::detect();
        #[cfg(unix)]
        if let Installation::AppImage(Ok(target)) = &installation {
            let path = target.path.clone();
            unblock(move || {
                desktop::repair(&path);
                remove_unfinished(&path);
            })
            .detach();
        }
        Self {
            installation,
            offline,
            release: None,
            state: State::Idle,
            #[cfg(unix)]
            download: None,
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

    /// A newer version was found and isn't installed yet.
    pub fn waiting(&self) -> bool {
        #[cfg(unix)]
        if matches!(self.state, State::Installed(_)) {
            return false;
        }
        self.release.is_some()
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
        let package = self.installation.package();
        let (tx, rx) = async_channel::bounded(1);
        unblock(move || {
            let _ = tx.send_blocking(UpdateEvent::Checked(
                check(package).map(|release| release.map(Box::new)),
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
        let Installation::AppImage(Ok(target)) = &self.installation else {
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
        let active = Arc::new(());
        let wanted = Arc::downgrade(&active);
        self.download = Some(active);
        let (tx, rx) = async_channel::bounded(1);
        unblock(move || {
            let result = download(&release, target, |reading| {
                // A slow consumer can skip intermediate samples, never the result.
                let _ = tx.try_send(UpdateEvent::Progress(reading));
                wanted.strong_count() > 0
            });
            if wanted.strong_count() > 0 {
                let _ = tx.send_blocking(UpdateEvent::Downloaded(result));
            }
        })
        .detach();
        Some(rx)
    }

    /// Stop a running download or drop a verified one. Either way its file is removed.
    #[cfg(unix)]
    pub fn discard(&mut self) {
        if matches!(self.state, State::Downloading(_) | State::Ready(_)) {
            self.download = None;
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
            let result = staged.install().inspect(|_| desktop::repair(&path));
            let _ = tx.send_blocking(UpdateEvent::Installed(result));
        })
        .detach();
        Some(rx)
    }

    /// Apply each event from the active operation in order on the owning thread.
    pub fn apply(&mut self, event: UpdateEvent) {
        #[cfg(unix)]
        if matches!(event, UpdateEvent::Downloaded(_)) {
            self.download = None;
        }
        self.state = match (&self.state, event) {
            (State::Checking, UpdateEvent::Checked(result)) => match result {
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
                Ok(staged) if matches!(&self.installation, Installation::AppImage(Ok(target)) if *target == staged.target) => {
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
        let mut updater = Updater::new(true);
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

    #[cfg(unix)]
    #[test]
    fn either_interface_updates_its_appimage_and_repairs_the_shortcut() {
        use crate::update::{
            AppImage,
            desktop::Shortcut,
            release_details,
            tests::{UPDATED, fake_image, github_release, stage},
        };
        use semver::Version;
        use std::{env, fs, os::unix::process::CommandExt, process::Command};

        // Model AppRun invoking the loader with the mounted executable in argv[0].
        let Some(root) = env::var_os("AETHERGATE_UPDATER_FIXTURE").map(PathBuf::from) else {
            for name in ["ffxiv-native-launcher", "aethergate-qml"] {
                let root = tempfile::tempdir().unwrap();
                let image = fake_image(root.path());
                let child = Command::new(env::current_exe().unwrap())
                    .arg0(root.path().join("usr/bin").join(name))
                    .args(["--exact", std::thread::current().name().unwrap()])
                    .env_clear()
                    .env("AETHERGATE_UPDATER_FIXTURE", root.path())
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
            }
            return;
        };

        let mut updater = Updater::new(false);
        let Installation::AppImage(Ok(target)) = updater.installation() else {
            panic!("AppImage not detected")
        };
        let target = target.clone();
        let other = root.join("Another copy.AppImage");
        fs::copy(&target.path, &other).unwrap();
        updater.state = State::Downloading(Progress::default());
        updater.apply(UpdateEvent::Downloaded(Ok(stage(
            AppImage::open(other).unwrap(),
            UPDATED,
        ))));
        assert!(matches!(updater.state(), State::Failed(_)));
        assert!(updater.start_install().is_none());

        assert!(!updater.waiting());
        let release = release_details(github_release("v9.0.0"), Version::new(9, 0, 0), None);
        updater.state = State::Checking;
        updater.apply(UpdateEvent::Checked(release.map(Box::new).map(Some)));
        assert!(updater.waiting());
        updater.state = State::Downloading(Progress::default());
        updater.apply(UpdateEvent::Downloaded(Ok(stage(target.clone(), UPDATED))));
        let events = updater.start_install().unwrap();
        updater.apply(events.recv_blocking().unwrap());
        assert!(matches!(updater.state(), State::Installed(backup) if backup.is_file()));
        assert!(!updater.waiting());
        assert_eq!(fs::read(&target.path).unwrap(), UPDATED);
        assert_eq!(desktop::shortcut_target(), Shortcut::Target(target.path));
    }

    #[cfg(unix)]
    #[test]
    fn discarding_stops_a_download_and_drops_a_late_result() {
        use crate::update::tests::{UPDATED, fake_image, stage};

        let root = tempfile::tempdir().unwrap();
        let image = fake_image(root.path());
        let mut updater = Updater::new(false);
        let active = Arc::new(());
        let wanted = Arc::downgrade(&active);
        updater.download = Some(active);
        updater.state = State::Downloading(Progress::default());
        updater.discard();
        assert!(matches!(updater.state(), State::Idle));
        assert!(!updater.in_progress());
        assert_eq!(wanted.strong_count(), 0);

        // The worker finished just before the player's click.
        updater.apply(UpdateEvent::Downloaded(Ok(stage(image, UPDATED))));
        assert!(matches!(updater.state(), State::Idle));
        assert!(updater.start_install().is_none());
        assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), 1);
    }

    #[cfg(unix)]
    #[test]
    fn download_events_require_a_verified_stage_before_install() {
        let mut updater = Updater::new(false);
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
