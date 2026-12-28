//! One updater per application window. Only the owner changes state. Workers
//! send progress and one final result, without holding a lock across UI work.
use super::{Installation, Release, check};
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
        let installation = Installation::detect();
        #[cfg(unix)]
        if let Installation::AppImage(Ok(target)) = &installation {
            let path = target.path.clone();
            unblock(move || desktop::repair(&path)).detach();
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
            let result = staged.install().inspect(|_| desktop::repair(&path));
            let _ = tx.send_blocking(UpdateEvent::Installed(result));
        })
        .detach();
        Some(rx)
    }

    /// Apply each event from the active operation in order on the owning thread.
    pub fn apply(&mut self, event: UpdateEvent) {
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
                Ok(staged) => State::Ready(staged),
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
        let mut updater = Updater::for_gpui(true);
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
