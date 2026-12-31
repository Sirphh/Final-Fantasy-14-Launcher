//! One owner per launcher. Keep retry snapshots, process observations and
//! companion responses together so every frontend applies the same policy.
use super::{Claim, External, LaunchEvent, Play, prepare};
#[cfg(unix)]
use crate::integrated::{self, Event, SignInEvent};
use crate::{
    LauncherConfig,
    game_process::Observation,
    integrated::Response,
    session::{Session, WindowAction, WindowPolicy},
};
use std::sync::mpsc;

pub enum Intent {
    Play,
    ExternalFallback,
}

pub struct Prepared {
    claim: Option<Claim>,
    fallback: Option<LauncherConfig>,
    retry: bool,
    observation: Observation,
    route: Play,
}

pub enum Start {
    AlreadyRunning,
    Unconfirmed,
    /// Another launcher holds the claim. Play stays available for another attempt.
    StartingElsewhere,
    External(External),
    #[cfg(unix)]
    Integrated(async_channel::Receiver<Result<SignInEvent, String>>),
}

#[derive(PartialEq, Eq)]
#[cfg_attr(windows, allow(dead_code))]
enum Input {
    Connecting,
    Account(u32),
    Otp(u32),
    /// The companion installs an update that it can stop.
    Updating,
    Working,
    Cancelling,
}

struct Conversation {
    #[cfg(unix)]
    config: LauncherConfig,
    responses: mpsc::Sender<Response>,
    input: Input,
}

pub struct Controller {
    session: Session,
    last_stage: Session,
    policy: WindowPolicy,
    steam_attempt: Option<LauncherConfig>,
    fallback: Option<LauncherConfig>,
    conversation: Option<Conversation>,
    tool: bool,
    claim: Option<Claim>,
}

impl Default for Controller {
    fn default() -> Self {
        Self {
            session: Session::Detecting,
            last_stage: Session::Detecting,
            policy: WindowPolicy::default(),
            steam_attempt: None,
            fallback: None,
            conversation: None,
            tool: false,
            claim: None,
        }
    }
}

impl Controller {
    pub fn session(&self) -> Session {
        self.session
    }

    pub fn last_stage(&self) -> Session {
        self.last_stage
    }

    pub fn busy(&self) -> bool {
        self.tool || self.session == Session::StartingLauncher || self.conversation.is_some()
    }

    pub fn blocks_play(&self) -> bool {
        self.busy() || self.session.blocks_play()
    }

    pub fn can_fallback(&self) -> bool {
        self.fallback.is_some()
    }

    pub fn route<'a>(&'a self, saved: &'a LauncherConfig) -> &'a LauncherConfig {
        if matches!(
            self.session,
            Session::WaitingForFfxiv(_) | Session::SteamUnconfirmed
        ) {
            self.steam_attempt.as_ref().unwrap_or(saved)
        } else {
            saved
        }
    }

    /// A different selection must not replay a timed-out Steam entry.
    pub fn settings_saved(&mut self, route_changed: bool) {
        self.fallback = None;
        if route_changed && self.session == Session::SteamUnconfirmed {
            self.session = Session::Ready;
            self.steam_attempt = None;
        }
    }

    /// Claim Play synchronously. Await the returned future without borrowing
    /// the controller or holding the frontend's state lock.
    pub fn begin(
        &mut self,
        saved: &LauncherConfig,
        intent: Intent,
    ) -> Option<impl Future<Output = Prepared> + use<>> {
        if self.blocks_play() {
            return None;
        }
        // An earlier handoff can expire between two observations. Never wait for ourselves.
        self.claim = None;
        let (config, fallback) = match intent {
            Intent::Play => (self.route(saved).clone(), None),
            Intent::ExternalFallback => {
                let saved = self.fallback.take()?;
                let mut config = saved.clone();
                config.integrated_login = false;
                (config, Some(saved))
            }
        };
        let retry = self.session == Session::SteamUnconfirmed;
        self.fallback = None;
        self.session = Session::StartingLauncher;
        self.last_stage = self.session;
        Some(async move {
            // Claim Play before looking for a game, or two launchers could both find none.
            let claim = blocking::unblock(Claim::acquire).await;
            let (observation, route) = prepare(config).await;
            Prepared {
                claim,
                fallback,
                retry,
                observation,
                route,
            }
        })
    }

    /// Consume the result of this controller's pending Play. Start an external
    /// command with External::start and drain its events into apply_external.
    pub fn accept(&mut self, prepared: Prepared) -> Start {
        if !self.session.preflight(prepared.observation, prepared.retry) {
            return if self.session.running() {
                Start::AlreadyRunning
            } else {
                Start::Unconfirmed
            };
        }
        let Some(claim) = prepared.claim else {
            self.session = if prepared.retry {
                Session::SteamUnconfirmed
            } else {
                Session::Ready
            };
            self.fallback = prepared.fallback;
            return Start::StartingElsewhere;
        };
        self.claim = Some(claim);
        match prepared.route {
            Play::External {
                launcher,
                steam_attempt,
            } => {
                self.steam_attempt = steam_attempt;
                Start::External(launcher)
            }
            #[cfg(unix)]
            Play::Integrated(config) => {
                let integrated::SignIn { responses, events } = integrated::start(config.clone());
                self.conversation = Some(Conversation {
                    config,
                    responses,
                    input: Input::Connecting,
                });
                Start::Integrated(events)
            }
        }
    }

    /// Let other launchers start the game once this attempt no longer blocks Play here,
    /// or the running game is there for them to find.
    fn release_claim(&mut self) {
        if self.session.running() || !self.blocks_play() {
            self.claim = None;
        }
    }

    /// Setup commands hold the busy state until exit, without a Play handoff.
    pub fn begin_tool(&mut self) -> bool {
        if self.blocks_play() {
            return false;
        }
        self.claim = None;
        self.tool = true;
        true
    }

    /// End a setup task that ran inside this launcher instead of as a command.
    pub fn finish_tool(&mut self) {
        self.tool = false;
    }

    /// False means the event belongs to an obsolete handoff. Don't replace
    /// current diagnostics or clear a newer operation's busy state.
    pub fn apply_external(&mut self, event: &LaunchEvent) -> bool {
        let applied = self.external_event(event);
        self.release_claim();
        applied
    }

    fn external_event(&mut self, event: &LaunchEvent) -> bool {
        match event {
            LaunchEvent::Failed(_) if self.tool => self.tool = false,
            LaunchEvent::Failed(_) | LaunchEvent::Started { handoff: Some(_) }
                if self.session != Session::StartingLauncher || self.conversation.is_some() =>
            {
                return false;
            }
            LaunchEvent::Failed(_) => self.session = Session::Failed,
            LaunchEvent::Started {
                handoff: Some(session),
            } => {
                self.session = *session;
                self.last_stage = *session;
            }
            LaunchEvent::Started { handoff: None } => {}
            LaunchEvent::Exited {
                handoff: Some(session),
                result,
            } => {
                return self
                    .session
                    .launcher_exited(*session, !result.as_ref().is_ok_and(|s| s.success()));
            }
            LaunchEvent::Exited { handoff: None, .. } => self.tool = false,
        }
        true
    }

    /// Ignore scans started before a transition, and leave preflight and
    /// spawning to Play. Only a confirmed external start arms automatic close.
    pub fn observe(&mut self, snapshot: Session, observation: Observation) -> bool {
        if snapshot != self.session
            || (snapshot == Session::StartingLauncher && self.conversation.is_none())
        {
            return false;
        }
        if self
            .session
            .observe(observation, self.conversation.is_some())
        {
            self.policy.game_started();
        }
        if snapshot.running() && matches!(self.session, Session::Exited(_)) {
            self.conversation = None;
        }
        self.release_claim();
        true
    }

    pub fn window_action(&mut self, cfg: &LauncherConfig, can_close: bool) -> Option<WindowAction> {
        self.policy
            .update(self.session, cfg, can_close && !self.tool)
    }

    pub fn can_cancel(&self) -> bool {
        self.can_cancel_update()
            || self.conversation.as_ref().is_some_and(|c| {
                matches!(
                    c.input,
                    Input::Connecting | Input::Account(_) | Input::Otp(_)
                )
            })
    }

    /// Cancel would stop an update, so a key that also closes prompts must not do it.
    pub fn can_cancel_update(&self) -> bool {
        self.conversation
            .as_ref()
            .is_some_and(|c| c.input == Input::Updating)
    }

    /// Stop what the companion is doing. Returns what to tell the player until it has.
    pub fn cancel(&mut self) -> Option<&'static str> {
        let message = if self.can_cancel_update() {
            "Stopping the update. A patch that is already being installed finishes first."
        } else {
            "Cancelling sign-in…"
        };
        self.respond(Response::Cancel).then_some(message)
    }

    /// Reject a stale prompt, a duplicate submission or cancellation during work.
    pub fn respond(&mut self, response: Response) -> bool {
        let Some(conversation) = &mut self.conversation else {
            return false;
        };
        let input = match (&conversation.input, &response) {
            (
                Input::Connecting | Input::Account(_) | Input::Otp(_) | Input::Updating,
                Response::Cancel,
            ) => Input::Cancelling,
            (
                Input::Account(expected),
                Response::Account {
                    id,
                    username,
                    password,
                    ..
                },
            ) if id == expected && Response::valid_account(username, password) => Input::Working,
            (Input::Otp(expected), Response::Otp { id, code })
                if id == expected && Response::valid_otp(code) =>
            {
                Input::Working
            }
            _ => return false,
        };
        conversation.input = input;
        conversation.responses.send(response).is_ok()
    }

    /// Apply events in order. A queued prompt overtaken by Cancel must never
    /// reopen the input form, and progress must not replace the message about it.
    /// Keep tracking a game that won a cancellation race.
    #[cfg(unix)]
    pub fn companion(&mut self, update: &SignInEvent) -> bool {
        let Some(conversation) = &mut self.conversation else {
            return false;
        };
        let cancelling = conversation.input == Input::Cancelling;
        if cancelling {
            if matches!(
                update.event,
                Event::Account { .. } | Event::Otp { .. } | Event::Patch { .. }
            ) {
                return false;
            }
        } else {
            conversation.input = match update.event {
                Event::Account { id, .. } => Input::Account(id),
                Event::Otp { id } => Input::Otp(id),
                Event::Patch {
                    can_cancel: true, ..
                } => Input::Updating,
                _ => Input::Working,
            };
        }
        self.session.companion(&update.event);
        if self.session != Session::Failed {
            self.last_stage = self.session;
        }
        if update.event == Event::GameStarted && !cancelling && !update.steam_handoff_failed {
            self.policy.game_started();
        }
        self.release_claim();
        true
    }

    #[cfg(unix)]
    pub fn finish_sign_in(&mut self, disconnected: bool) {
        let Some(conversation) = self.conversation.take() else {
            return;
        };
        if disconnected {
            self.session = self.session.disconnected();
        }
        if self.session == Session::Failed {
            self.fallback = Some(conversation.config);
        }
        self.release_claim();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{LaunchMode, game_process::Identity};
    use std::time::{Duration, Instant};

    const GAME: Observation = Observation::Found(
        Identity {
            pid: 21,
            start_ticks: 140,
        },
        Duration::ZERO,
    );

    fn external(retry: bool, observation: Observation) -> Prepared {
        let cfg = LauncherConfig::default();
        Prepared {
            claim: Some(Claim::unlocked()),
            fallback: None,
            retry,
            observation,
            route: Play::External {
                launcher: External::setup(cfg.clone(), LaunchMode::Steam),
                steam_attempt: Some(cfg),
            },
        }
    }

    #[test]
    fn preflight_and_observation_only_arm_close_on_confirmed_play() {
        let cfg = LauncherConfig::default();
        let mut controller = Controller::default();
        assert!(controller.begin(&cfg, Intent::Play).is_some());
        assert!(controller.begin(&cfg, Intent::Play).is_none());
        assert!(!controller.begin_tool());
        assert!(!controller.observe(Session::Detecting, GAME));
        assert!(!controller.observe(Session::StartingLauncher, GAME));
        assert!(matches!(
            controller.accept(external(false, GAME)),
            Start::AlreadyRunning
        ));
        assert_eq!(controller.window_action(&cfg, true), None);
        assert!(controller.observe(controller.session(), Observation::Absent));
        assert!(controller.begin(&cfg, Intent::Play).is_some());
        assert!(matches!(
            controller.accept(external(false, Observation::Absent)),
            Start::External(_)
        ));
        assert!(!controller.observe(Session::StartingLauncher, GAME));
        let handoff = Session::WaitingForFfxiv(Instant::now());
        assert!(controller.apply_external(&LaunchEvent::Started {
            handoff: Some(handoff)
        }));
        assert!(controller.observe(handoff, GAME));
        assert!(!controller.apply_external(&LaunchEvent::Exited {
            handoff: Some(handoff),
            result: Err(std::io::Error::other("late exit")),
        }));
        assert!(controller.session().running());
        assert_eq!(controller.window_action(&cfg, false), None);
        assert_eq!(
            controller.window_action(&cfg, true),
            Some(WindowAction::Close)
        );
        assert_eq!(controller.window_action(&cfg, true), None);
    }

    #[test]
    fn unconfirmed_steam_retry_keeps_the_external_attempt_until_the_route_changes() {
        let saved = LauncherConfig {
            native_backend: true,
            integrated_login: true,
            ..Default::default()
        };
        let attempt = LauncherConfig {
            integrated_login: false,
            ..saved.clone()
        };
        let mut controller = Controller {
            session: Session::SteamUnconfirmed,
            steam_attempt: Some(attempt.clone()),
            ..Controller::default()
        };
        assert_eq!(controller.route(&saved), &attempt);
        assert!(controller.begin(&saved, Intent::Play).is_some());
        assert!(matches!(
            controller.accept(external(true, Observation::Unavailable)),
            Start::Unconfirmed
        ));
        controller.settings_saved(false);
        assert_eq!(controller.route(&saved), &attempt);
        controller.settings_saved(true);
        assert_eq!(controller.session(), Session::Ready);
        assert_eq!(controller.route(&saved), &saved);
    }

    #[test]
    fn an_expired_handoff_never_blocks_its_own_launcher() {
        let cfg = LauncherConfig::default();
        let started = Instant::now().checked_sub(Duration::from_secs(4)).unwrap();
        let expired = || Controller {
            session: Session::HandedOff("XIVLauncher.Core", started),
            claim: Some(Claim::unlocked()),
            ..Controller::default()
        };
        let mut controller = expired();
        assert!(controller.begin(&cfg, Intent::Play).is_some());
        assert!(controller.claim.is_none());
        let mut controller = expired();
        assert!(controller.begin_tool());
        assert!(controller.claim.is_none());
    }

    #[test]
    fn a_refused_fallback_can_be_tried_again() {
        let cfg = LauncherConfig {
            integrated_login: true,
            ..Default::default()
        };
        let mut controller = Controller {
            session: Session::Failed,
            fallback: Some(cfg.clone()),
            ..Controller::default()
        };
        assert!(controller.begin(&cfg, Intent::ExternalFallback).is_some());
        assert!(!controller.can_fallback());
        let refused = Prepared {
            claim: None,
            fallback: Some(cfg),
            ..external(false, Observation::Absent)
        };
        assert!(matches!(
            controller.accept(refused),
            Start::StartingElsewhere
        ));
        assert!(controller.can_fallback() && !controller.blocks_play());
    }

    #[test]
    fn tool_failure_does_not_change_the_game_session() {
        let mut controller = Controller::default();
        assert!(controller.begin_tool());
        assert!(controller.apply_external(&LaunchEvent::Started { handoff: None }));
        assert!(controller.blocks_play());
        assert!(controller.observe(Session::Detecting, GAME));
        assert!(controller.apply_external(&LaunchEvent::Exited {
            handoff: None,
            result: Err(std::io::Error::other("failed"))
        }));
        assert!(!controller.busy());
        assert!(controller.session().running());
        assert_eq!(
            controller.window_action(&LauncherConfig::default(), true),
            None
        );

        let mut controller = Controller::default();
        assert!(controller.begin_tool() && !controller.begin_tool());
        controller.finish_tool();
        assert!(!controller.blocks_play());
    }

    #[cfg(unix)]
    #[test]
    fn an_update_can_only_be_cancelled_if_the_companion_can_stop_it() {
        let patch = |can_cancel| SignInEvent {
            event: Event::Patch {
                progress: Some(0.5),
                bytes_per_second: None,
                remaining_bytes: Some(1),
                can_cancel,
            },
            steam_handoff_failed: false,
        };
        let status = |event| SignInEvent {
            event,
            steam_handoff_failed: false,
        };
        let (responses, input) = mpsc::channel();
        let mut controller = Controller {
            session: Session::StartingLauncher,
            conversation: Some(Conversation {
                config: LauncherConfig::default(),
                responses,
                input: Input::Connecting,
            }),
            ..Controller::default()
        };
        assert!(controller.can_cancel() && !controller.can_cancel_update());
        assert!(controller.companion(&patch(false)));
        assert!(!controller.can_cancel() && !controller.respond(Response::Cancel));
        assert!(controller.companion(&patch(true)));
        assert!(controller.can_cancel() && controller.can_cancel_update());
        // Between two updates there is a check that nothing can stop.
        assert!(controller.companion(&status(Event::Status {
            stage: integrated::Stage::Checking
        })));
        assert!(!controller.can_cancel());
        assert!(controller.companion(&patch(true)));
        assert!(controller.cancel().unwrap().contains("update"));
        assert!(matches!(input.try_recv(), Ok(Response::Cancel)));
        assert!(!controller.can_cancel() && !controller.can_cancel_update());
        assert_eq!(controller.cancel(), None);
        // The patch being installed still reports its progress.
        assert!(!controller.companion(&patch(true)));
        assert_eq!(controller.session(), Session::Downloading);
        assert!(controller.companion(&status(Event::Cancelled)));
        controller.finish_sign_in(false);
        assert_eq!(controller.session(), Session::Cancelled);
        assert!(!controller.blocks_play());
    }

    #[cfg(unix)]
    #[test]
    fn cancellation_and_failed_steam_transfer_keep_the_game_tracked_and_window_open() {
        let cfg = LauncherConfig::default();
        for (cancel, failed) in [(true, false), (false, true), (false, false)] {
            let (responses, input) = mpsc::channel();
            let mut controller = Controller {
                session: Session::StartingLauncher,
                conversation: Some(Conversation {
                    config: cfg.clone(),
                    responses,
                    input: Input::Connecting,
                }),
                ..Controller::default()
            };
            assert!(controller.can_cancel());
            if cancel {
                assert!(controller.respond(Response::Cancel));
                assert!(matches!(input.try_recv(), Ok(Response::Cancel)));
                assert!(!controller.companion(&SignInEvent {
                    event: Event::Account {
                        id: 2,
                        can_save: false,
                    },
                    steam_handoff_failed: false,
                }));
                assert!(!controller.can_cancel());
            }
            assert!(controller.companion(&SignInEvent {
                event: Event::GameStarted,
                steam_handoff_failed: failed,
            }));
            assert!(!controller.respond(Response::Cancel));
            assert_eq!(
                controller.window_action(&cfg, true),
                (!cancel && !failed).then_some(WindowAction::Close)
            );
            controller.observe(controller.session(), GAME);
            controller.finish_sign_in(true);
            assert!(controller.session().running());
            assert!(!controller.can_fallback());
        }
    }
}
