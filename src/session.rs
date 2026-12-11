use crate::game_process::{Identity, Observation};
use ffxiv_native_launcher::integrated::{Event, Stage};
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct WindowPolicy {
    previous: Option<Session>,
    minimized: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub enum WindowAction {
    Minimize,
    Restore,
}

impl WindowPolicy {
    pub fn update(
        &mut self,
        session: Session,
        minimize: bool,
        restore: bool,
    ) -> Option<WindowAction> {
        let previous = self.previous.replace(session).unwrap_or(Session::Detecting);
        if session.running() && !previous.running() && previous != Session::Detecting && minimize {
            self.minimized = true;
            Some(WindowAction::Minimize)
        } else if !session.running() && std::mem::take(&mut self.minimized) && restore {
            Some(WindowAction::Restore)
        } else {
            None
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Session {
    Detecting,
    Ready,
    StartingLauncher,
    Authenticating,
    Checking,
    Downloading,
    Applying,
    StartingGame,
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

    pub fn label(self) -> String {
        match self {
            Self::Detecting => "Checking for a running game…",
            Self::Ready => "Ready to play",
            Self::StartingLauncher => "Starting launcher…",
            Self::Authenticating => "Authenticating…",
            Self::Checking => "Checking for updates…",
            Self::Downloading => "Downloading updates…",
            Self::Applying => "Applying updates…",
            Self::StartingGame => "Starting game…",
            Self::HandedOff(label, _) => return format!("Handed off to {label}"),
            Self::Running { .. } | Self::Exited(_) => {
                let state = if self.running() {
                    "Game running"
                } else {
                    "Game exited"
                };
                let seconds = self.elapsed().unwrap().as_secs();
                return format!(
                    "{state} · {:02}:{:02}:{:02}",
                    seconds / 3600,
                    seconds / 60 % 60,
                    seconds % 60
                );
            }
            Self::Failed => "Launch failed",
            Self::Cancelled => "Sign-in cancelled",
            Self::Unknown => "Game status unknown",
        }
        .into()
    }

    pub fn interval(self) -> Duration {
        match self {
            Self::Running {
                process: None,
                since,
                ..
            } if since.elapsed() >= Duration::from_secs(15) => Duration::from_secs(5),
            Self::Running { .. } | Self::StartingGame => Duration::from_secs(1),
            Self::HandedOff(_, at) if at.elapsed() < Duration::from_secs(120) => {
                Duration::from_secs(1)
            }
            _ => Duration::from_secs(5),
        }
    }

    pub fn observe(&mut self, observation: Observation, companion_live: bool) {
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
    }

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
            Event::Hello { .. } | Event::Finished => return,
        };
    }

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
    use ffxiv_native_launcher::integrated::Failure;

    const GAME: Identity = Identity {
        pid: 42,
        start_ticks: 100,
    };
    const FOUND: Observation = Observation::Found(GAME, Duration::from_secs(3661));

    #[test]
    fn steam_and_wine_handoffs_are_not_game_sessions() {
        for launcher in ["Steam", "Square Enix launcher", "XIVLauncher.Core"] {
            let handoff = Session::HandedOff(launcher, Instant::now());
            let mut session = handoff;
            assert!(session.blocks_play());
            assert!(session.launcher_exited(handoff, false));
            session.observe(Observation::Absent, false);
            assert_eq!(session, handoff);
            assert_eq!(session.elapsed(), None);
            session.observe(FOUND, false);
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
            (Event::Account { id: 1 }, Session::Authenticating),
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
                },
                Session::Downloading,
            ),
            (
                Event::Patch {
                    progress: None,
                    remaining_bytes: Some(0),
                    bytes_per_second: None,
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
    fn window_behavior_is_opt_in_edge_triggered_and_skips_reattachment() {
        let mut policy = WindowPolicy::default();
        let mut active = Session::Detecting;
        active.observe(FOUND, false);
        let ended = Session::Exited(Duration::ZERO);
        assert_eq!(policy.update(active, true, true), None);
        assert_eq!(policy.update(ended, true, true), None);
        assert_eq!(policy.update(active, false, true), None);
        assert_eq!(policy.update(ended, true, true), None);
        for restore in [true, false] {
            assert_eq!(policy.update(Session::StartingGame, true, restore), None);
            assert_eq!(
                policy.update(active, true, restore),
                Some(WindowAction::Minimize)
            );
            assert_eq!(policy.update(active, true, restore), None);
            assert_eq!(
                policy.update(ended, true, restore),
                restore.then_some(WindowAction::Restore)
            );
            assert_eq!(policy.update(ended, true, true), None);
        }
    }
}
