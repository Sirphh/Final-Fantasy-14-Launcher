use crate::LauncherConfig;
use crate::game_process::{Identity, Observation};
#[cfg(any(unix, test))]
use crate::integrated::{Event, Stage};
use std::time::{Duration, Instant};

const STEAM_WAIT: Duration = Duration::from_secs(120);

#[derive(Default)]
pub struct WindowPolicy {
    previous: Option<Session>,
    minimized: bool,
    close_pending: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub enum WindowAction {
    Close,
    Minimize,
    Restore,
}

impl WindowPolicy {
    /// Only Play can request a close. Passive discovery and reattachment
    /// still update the running state, without arming automatic closure.
    pub fn game_started(&mut self) {
        self.close_pending = true;
    }

    pub fn update(
        &mut self,
        session: Session,
        cfg: &LauncherConfig,
        can_close: bool,
    ) -> Option<WindowAction> {
        let previous = self.previous.replace(session).unwrap_or(Session::Detecting);
        if !session.running() || !cfg.close_on_game_start {
            self.close_pending = false;
        }
        if self.close_pending && can_close {
            self.close_pending = false;
            return Some(WindowAction::Close);
        }
        if session.running()
            && !previous.running()
            && previous != Session::Detecting
            && !cfg.close_on_game_start
            && cfg.minimize_on_game_start
        {
            self.minimized = true;
            Some(WindowAction::Minimize)
        } else if !session.running()
            && std::mem::take(&mut self.minimized)
            && cfg.restore_on_game_exit
        {
            Some(WindowAction::Restore)
        } else {
            None
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(windows, allow(dead_code))] // Some stages only come from the Unix companion.
pub enum Session {
    Detecting,
    Ready,
    StartingLauncher,
    Authenticating,
    Checking,
    Downloading,
    Applying,
    StartingGame,
    WaitingForFfxiv(Instant),
    SteamUnconfirmed,
    HandedOff(&'static str, Instant),
    Running {
        process: Option<Identity>,
        since: Instant,
        initial: Duration,
    },
    Exited(Duration),
    Failed,
    Cancelled,
    Unknown,
}

impl Session {
    pub fn blocks_play(self) -> bool {
        self.running()
            || matches!(self, Self::WaitingForFfxiv(_))
            || matches!(self, Self::HandedOff(_, at) if at.elapsed() < Duration::from_secs(3))
    }

    pub fn launcher_exited(&mut self, handoff: Self, failed: bool) -> bool {
        if *self != handoff {
            return false;
        }
        if failed {
            *self = Self::Failed;
        }
        true
    }

    pub fn running(self) -> bool {
        matches!(self, Self::Running { .. })
    }

    pub fn process(self) -> Option<Identity> {
        match self {
            Self::Running { process, .. } => process,
            _ => None,
        }
    }

    pub fn elapsed(self) -> Option<Duration> {
        match self {
            Self::Running { since, initial, .. } => Some(initial + since.elapsed()),
            Self::Exited(duration) => Some(duration),
            _ => None,
        }
    }

    /// A fixed vocabulary for the UI and clipboard. Keep process details,
    /// command labels, error text and sign-in data out of diagnostics.
    pub fn stage(self) -> &'static str {
        match self {
            Self::Detecting => "Checking for a running game…",
            Self::Ready => "Ready to play",
            Self::StartingLauncher => "Starting launcher…",
            Self::Authenticating => "Authenticating…",
            Self::Checking => "Checking for updates…",
            Self::Downloading => "Downloading updates…",
            Self::Applying => "Applying updates…",
            Self::StartingGame => "Starting game…",
            Self::WaitingForFfxiv(_) => "Waiting for FFXIV…",
            Self::SteamUnconfirmed => "Game start not confirmed",
            Self::HandedOff(..) => "Handed off to external launcher",
            Self::Running { .. } => "Game running",
            Self::Exited(_) => "Game exited",
            Self::Failed => "Launch failed",
            Self::Cancelled => "Launch cancelled",
            Self::Unknown => "Game status unknown",
        }
    }

    pub fn label(self) -> String {
        if let Self::HandedOff(label, _) = self {
            return format!("Handed off to {label}");
        }
        let state = self.stage();
        if let Some(elapsed) = self.elapsed() {
            let seconds = elapsed.as_secs();
            format!(
                "{state} · {:02}:{:02}:{:02}",
                seconds / 3600,
                seconds / 60 % 60,
                seconds % 60
            )
        } else {
            state.into()
        }
    }

    pub fn interval(self) -> Duration {
        match self {
            Self::Running {
                process: None,
                since,
                ..
            } if since.elapsed() >= Duration::from_secs(15) => Duration::from_secs(5),
            Self::Running { .. } | Self::StartingGame | Self::WaitingForFfxiv(_) => {
                Duration::from_secs(1)
            }
            Self::HandedOff(_, at) if at.elapsed() < Duration::from_secs(120) => {
                Duration::from_secs(1)
            }
            _ => Duration::from_secs(5),
        }
    }

    /// Returns true only when a Play handoff becomes a confirmed external
    /// session. Integrated launches need the companion's GameStarted event.
    pub fn observe(&mut self, observation: Observation, companion_live: bool) -> bool {
        let handed_off = matches!(self, Self::HandedOff(..) | Self::WaitingForFfxiv(_));
        match observation {
            Observation::Absent if *self == Self::Detecting => *self = Self::Ready,
            Observation::Found(identity, initial) => {
                if let Self::Running {
                    process: process @ None,
                    ..
                } = self
                {
                    *process = Some(identity);
                } else if self.process() != Some(identity) {
                    *self = Self::Running {
                        process: Some(identity),
                        since: Instant::now(),
                        initial,
                    };
                }
            }
            // Give the final scan a chance to confirm the game before releasing Retry.
            Observation::Absent | Observation::Unavailable if matches!(self, Self::WaitingForFfxiv(at) if at.elapsed() >= STEAM_WAIT) =>
            {
                *self = Self::SteamUnconfirmed;
            }
            Observation::Absent if self.process().is_some() => {
                *self = Self::Exited(self.elapsed().unwrap());
            }
            Observation::Unavailable
                if !companion_live
                    && (self.running() || matches!(self, Self::Ready | Self::Detecting)) =>
            {
                *self = Self::Unknown;
            }
            _ => {}
        }
        handed_off && self.running()
    }

    /// A Retry must positively rule out a late start. A game found during
    /// preflight is a passive attachment, never an auto-close signal.
    pub fn preflight(&mut self, observation: Observation, retry: bool) -> bool {
        if retry && observation == Observation::Unavailable {
            *self = Self::SteamUnconfirmed;
            return false;
        }
        self.observe(observation, false);
        !self.running()
    }

    #[cfg(any(unix, test))]
    pub fn companion(&mut self, event: &Event) {
        *self = match event {
            Event::Finished if self.running() => Self::Exited(self.elapsed().unwrap()),
            Event::Error { .. } | Event::Cancelled if self.running() => self.disconnected(),
            _ if self.running() || matches!(self, Self::Exited(_)) => return,
            Event::Status {
                stage: Stage::Preparing,
            } => Self::StartingLauncher,
            Event::Account { .. }
            | Event::Otp { .. }
            | Event::Status {
                stage: Stage::SigningIn,
            } => Self::Authenticating,
            Event::Status {
                stage: Stage::Checking,
            } => Self::Checking,
            Event::Patch {
                remaining_bytes: Some(0),
                ..
            } => Self::Applying,
            Event::Patch { .. } => Self::Downloading,
            Event::Status {
                stage: Stage::StartingGame,
            } => Self::StartingGame,
            Event::GameStarted => Self::Running {
                process: None,
                since: Instant::now(),
                initial: Duration::ZERO,
            },
            Event::Cancelled => Self::Cancelled,
            Event::Error { .. } => Self::Failed,
            Event::Hello { .. } | Event::Finished | Event::SignedOut => return,
        };
    }

    #[cfg(any(unix, test))]
    pub fn disconnected(self) -> Self {
        match self {
            Self::Running { process: None, .. } => Self::Unknown,
            Self::Running { .. } | Self::Exited(_) => self,
            _ => Self::Failed,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::integrated::Failure;

    const GAME: Identity = Identity {
        pid: 42,
        start_ticks: 100,
    };
    const FOUND: Observation = Observation::Found(GAME, Duration::from_secs(3661));

    #[test]
    fn steam_and_wine_handoffs_are_not_game_sessions() {
        for handoff in [
            Session::WaitingForFfxiv(Instant::now()),
            Session::HandedOff("Square Enix launcher", Instant::now()),
            Session::HandedOff("XIVLauncher.Core", Instant::now()),
        ] {
            let mut session = handoff;
            assert!(session.blocks_play());
            assert!(session.launcher_exited(handoff, false));
            assert!(!session.observe(Observation::Absent, false));
            assert!(!session.observe(Observation::Unavailable, false));
            assert_eq!(session, handoff);
            assert_eq!(session.elapsed(), None);
            assert!(session.observe(FOUND, false));
            assert!(!session.observe(FOUND, false));
            assert!(session.blocks_play());
            assert!(!session.launcher_exited(handoff, true));
            assert!(session.running());
            session.observe(Observation::Absent, false);
            assert!(!session.blocks_play());
            assert!(matches!(session, Session::Exited(_)));
            assert!(!session.launcher_exited(handoff, false));
            let mut failed = handoff;
            assert!(failed.launcher_exited(handoff, true));
            assert_eq!(failed, Session::Failed);
        }
    }

    #[test]
    fn slow_steam_start_blocks_repeated_play_even_after_client_exit() {
        let attempt = Session::WaitingForFfxiv(Instant::now() - Duration::from_secs(90));
        let mut session = attempt;
        assert!(session.launcher_exited(attempt, false));
        for observation in [
            Observation::Absent,
            Observation::Unavailable,
            Observation::Absent,
        ] {
            assert!(!session.observe(observation, false));
            assert_eq!(session.label(), "Waiting for FFXIV…");
            assert!(session.blocks_play());
            assert_eq!(session.interval(), Duration::from_secs(1));
        }
        assert!(session.observe(FOUND, false));
        assert!(!session.observe(FOUND, false));
    }

    #[test]
    fn steam_timeout_releases_retry_and_late_game_is_a_passive_attachment() {
        let expired = Session::WaitingForFfxiv(Instant::now() - STEAM_WAIT);
        for observation in [Observation::Absent, Observation::Unavailable] {
            let mut session = expired;
            assert!(!session.observe(observation, false));
            assert_eq!(session.label(), "Game start not confirmed");
            assert!(!session.blocks_play());
            assert!(session.interval() > expired.interval());
            assert!(!session.launcher_exited(expired, true));
            assert!(!session.observe(FOUND, false));
            assert!(session.running());
        }
        let mut last_scan = expired;
        assert!(last_scan.observe(FOUND, false));
    }

    #[test]
    fn retry_rechecks_for_a_game_and_ignores_the_old_steam_child() {
        let expired = Session::WaitingForFfxiv(Instant::now() - STEAM_WAIT);
        let mut session = Session::StartingLauncher;
        assert!(!session.preflight(Observation::Unavailable, true));
        assert_eq!(session, Session::SteamUnconfirmed);
        session = Session::StartingLauncher;
        assert!(session.preflight(Observation::Absent, true));
        session = Session::WaitingForFfxiv(Instant::now());
        assert!(!session.launcher_exited(expired, true));
        assert!(session.blocks_play());
        for retry in [true, false] {
            session = Session::StartingLauncher;
            assert!(!session.preflight(FOUND, retry));
            assert_eq!(session.process(), Some(GAME));
        }
    }

    #[test]
    fn discovering_a_game_without_a_play_handoff_never_requests_close() {
        for mut session in [
            Session::Detecting,
            Session::Ready,
            Session::Unknown,
            Session::StartingLauncher,
            Session::Failed,
            Session::Cancelled,
            Session::Exited(Duration::ZERO),
        ] {
            assert!(!session.observe(FOUND, false));
            assert!(session.running());
        }
        // A visible process must not preempt the integrated Steam handoff.
        let mut session = Session::StartingGame;
        assert!(!session.observe(FOUND, true));
        session.companion(&Event::GameStarted);
        assert_eq!(session.process(), Some(GAME));
    }

    #[test]
    fn restart_recovers_elapsed_time_and_abrupt_exit_freezes_it() {
        let mut session = Session::Detecting;
        session.observe(FOUND, false);
        assert_eq!(session.label(), "Game running · 01:01:01");
        let active = session;
        session.observe(Observation::Found(GAME, Duration::ZERO), false);
        assert_eq!(session, active);
        session.observe(Observation::Absent, false);
        let ended = session;
        session.observe(Observation::Absent, false);
        assert_eq!(session, ended);
        assert_eq!(session.label(), "Game exited · 01:01:01");
        assert!(session.interval() > active.interval());
        assert!(active.interval() >= Duration::from_secs(1));
    }

    #[test]
    fn companion_events_drive_the_integrated_lifecycle_without_proc_visibility() {
        let mut session = Session::StartingLauncher;
        for (event, expected) in [
            (
                Event::Status {
                    stage: Stage::Preparing,
                },
                Session::StartingLauncher,
            ),
            (
                Event::Account {
                    id: 1,
                    can_save: false,
                },
                Session::Authenticating,
            ),
            (Event::Otp { id: 2 }, Session::Authenticating),
            (
                Event::Status {
                    stage: Stage::SigningIn,
                },
                Session::Authenticating,
            ),
            (
                Event::Status {
                    stage: Stage::Checking,
                },
                Session::Checking,
            ),
            (
                Event::Patch {
                    progress: None,
                    remaining_bytes: Some(1024),
                    bytes_per_second: None,
                    can_cancel: false,
                },
                Session::Downloading,
            ),
            (
                Event::Patch {
                    progress: None,
                    remaining_bytes: Some(0),
                    bytes_per_second: None,
                    can_cancel: false,
                },
                Session::Applying,
            ),
            (
                Event::Status {
                    stage: Stage::StartingGame,
                },
                Session::StartingGame,
            ),
        ] {
            session.companion(&event);
            assert_eq!(session, expected);
            assert!(!session.running());
        }
        session.companion(&Event::GameStarted);
        session.observe(Observation::Absent, true);
        assert!(session.running());
        assert_eq!(session.disconnected(), Session::Unknown);
        session.companion(&Event::Finished);
        assert!(matches!(session, Session::Exited(_)));
    }

    #[test]
    fn failed_cancelled_and_disconnected_sign_in_release_play() {
        let mut session = Session::Authenticating;
        assert_eq!(session.disconnected(), Session::Failed);
        session.companion(&Event::Cancelled);
        assert_eq!(session, Session::Cancelled);
        assert!(!session.blocks_play());
        session = Session::Authenticating;
        session.companion(&Event::Error {
            code: Failure::Login,
        });
        assert_eq!(session, Session::Failed);
        assert!(!session.blocks_play());
    }

    #[test]
    fn disconnect_keeps_a_confirmed_process_but_lost_visibility_is_not_an_exit() {
        let mut session = Session::StartingGame;
        session.companion(&Event::GameStarted);
        session.observe(FOUND, true);
        session = session.disconnected();
        assert_eq!(session.process(), Some(GAME));
        assert!(session.blocks_play());
        session.observe(Observation::Unavailable, false);
        assert_eq!(session, Session::Unknown);
        session.observe(FOUND, false);
        session.observe(Observation::Absent, false);
        assert!(matches!(session, Session::Exited(_)));
    }

    #[test]
    fn auto_close_requires_a_confirmed_start_and_respects_other_work() {
        let mut policy = WindowPolicy::default();
        let mut cfg = LauncherConfig {
            minimize_on_game_start: true,
            ..Default::default()
        };
        let mut session = Session::WaitingForFfxiv(Instant::now());
        assert_eq!(policy.update(session, &cfg, true), None);
        assert!(session.observe(FOUND, false));
        policy.game_started();
        assert_eq!(policy.update(session, &cfg, false), None);
        assert_eq!(
            policy.update(session, &cfg, true),
            Some(WindowAction::Close)
        );
        assert_eq!(policy.update(session, &cfg, true), None);

        // Turning the option off while waiting must cancel the pending close.
        policy.game_started();
        cfg.close_on_game_start = false;
        assert_eq!(policy.update(session, &cfg, true), None);
        cfg.close_on_game_start = true;
        assert_eq!(policy.update(session, &cfg, true), None);
        for ended in [
            Session::Failed,
            Session::Cancelled,
            Session::Unknown,
            Session::Exited(Duration::ZERO),
        ] {
            policy.game_started();
            assert_eq!(policy.update(ended, &cfg, true), None);
            assert_eq!(policy.update(session, &cfg, true), None);
        }
    }

    #[test]
    fn minimizing_is_opt_in_edge_triggered_and_skips_reattachment() {
        let mut policy = WindowPolicy::default();
        let mut active = Session::Detecting;
        active.observe(FOUND, false);
        let ended = Session::Exited(Duration::ZERO);
        let mut cfg = LauncherConfig::default();
        assert_eq!(policy.update(active, &cfg, true), None);
        assert_eq!(policy.update(ended, &cfg, true), None);
        cfg.close_on_game_start = false;
        policy.game_started();
        assert_eq!(policy.update(active, &cfg, true), None);
        assert_eq!(policy.update(ended, &cfg, true), None);
        cfg.minimize_on_game_start = true;
        for restore in [true, false] {
            cfg.restore_on_game_exit = restore;
            assert_eq!(policy.update(Session::StartingGame, &cfg, true), None);
            policy.game_started();
            assert_eq!(
                policy.update(active, &cfg, true),
                Some(WindowAction::Minimize)
            );
            assert_eq!(policy.update(active, &cfg, true), None);
            assert_eq!(
                policy.update(ended, &cfg, true),
                restore.then_some(WindowAction::Restore)
            );
            assert_eq!(policy.update(ended, &cfg, true), None);
        }
    }
}
