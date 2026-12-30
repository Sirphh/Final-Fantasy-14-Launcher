//! Play preflight, external launcher lifetime and display-free quick launch.
mod claim;
mod controller;
use crate::{
    CommandSpec, Edition, LaunchMode, LauncherConfig, build_command,
    game_process::{self, Observation},
    play_mode,
    session::Session,
};
use async_channel::Receiver;
use blocking::unblock;
use claim::Claim;
pub use controller::{Controller, Intent, Prepared, Start};
use std::{io, process::ExitStatus, sync::mpsc::RecvTimeoutError, time::Instant};

/// The selected route is a snapshot. Retrying Steam must use the same external
/// settings even if the original attempt was an integrated fallback.
pub enum Play {
    External {
        launcher: External,
        steam_attempt: Option<LauncherConfig>,
    },
    #[cfg(unix)]
    Integrated(LauncherConfig),
}

/// Check the returned observation with [Session::preflight] before starting
/// the route. Planning can probe Flatpak, so the process scan must come last.
pub async fn prepare(mut config: LauncherConfig) -> (Observation, Play) {
    unblock(move || {
        #[cfg(unix)]
        if config.uses_integrated_sign_in() {
            return (game_process::observe(None), Play::Integrated(config));
        }
        let mode = play_mode(&config);
        let command = build_command(&config, mode);
        let launcher = External {
            label: launcher_label(&config, mode),
            play: Some(config.edition),
            plan: Box::new(move || command),
        };
        config.integrated_login = false;
        let steam_attempt = (config.edition == Edition::Steam).then_some(config);
        (
            game_process::observe(None),
            Play::External {
                launcher,
                steam_attempt,
            },
        )
    })
    .await
}

/// A one-shot command. Setup and installer launches never arm Play's window policy.
pub struct External {
    label: &'static str,
    play: Option<Edition>,
    plan: Box<dyn FnOnce() -> Result<CommandSpec, String> + Send>,
}

/// A successful spawn produces Started then Exited. Failed covers planning
/// and spawn failures. An external launcher exit need not mean the game exited.
#[derive(Debug)]
pub enum LaunchEvent {
    Failed(String),
    Started {
        handoff: Option<Session>,
    },
    Exited {
        handoff: Option<Session>,
        result: io::Result<ExitStatus>,
    },
}

impl External {
    pub fn setup(config: LauncherConfig, mode: LaunchMode) -> Self {
        Self {
            label: launcher_label(&config, mode),
            play: None,
            plan: Box::new(move || build_command(&config, mode)),
        }
    }

    /// Open the compatible launcher's own settings, without a login exchange.
    #[cfg(unix)]
    pub fn configure_companion(config: LauncherConfig) -> Self {
        Self {
            label: "XIVLauncher.Core",
            play: None,
            plan: Box::new(move || crate::integrated::companion(&config.companion_command)),
        }
    }

    pub fn label(&self) -> &'static str {
        self.label
    }

    pub fn is_play(&self) -> bool {
        self.play.is_some()
    }

    /// Starts immediately. Dropping the receiver never abandons a spawned child.
    pub fn start(self) -> Receiver<LaunchEvent> {
        let (tx, events) = async_channel::bounded(2);
        unblock(move || {
            let mut child = match (self.plan)().and_then(|plan| plan.spawn()) {
                Ok(child) => child,
                Err(error) => {
                    let _ = tx.send_blocking(LaunchEvent::Failed(error));
                    return;
                }
            };
            let handoff = self.play.map(|edition| handoff(edition, self.label));
            let _ = tx.send_blocking(LaunchEvent::Started { handoff });
            let _ = tx.send_blocking(LaunchEvent::Exited {
                handoff,
                result: child.wait(),
            });
        })
        .detach();
        events
    }
}

/// Show the library without starting a second Play attempt or waiting for Steam to exit.
pub async fn open_steam(config: LauncherConfig) -> Result<(), String> {
    unblock(move || {
        let mut child = config.open_steam_library()?.spawn()?;
        unblock(move || child.wait()).detach();
        Ok(())
    })
    .await
}

/// Blocking CLI entry point. Always hand off externally, even for integrated routes.
pub fn quick_launch() -> Result<(), String> {
    let claim = Claim::acquire()
        .ok_or("Another Aethergate launcher is starting the game. No new launcher started.")?;
    if let Observation::Found(..) = game_process::observe(None) {
        return Err("FINAL FANTASY XIV is already running. No new launcher started.".into());
    }
    let config = LauncherConfig::try_load()?;
    let mode = play_mode(&config);
    let mut child = build_command(&config, mode)?.spawn()?;
    let mut session = handoff(config.edition, launcher_label(&config, mode));
    // Apply the same waiting period as a window. Steam can keep running for hours.
    let (running, ended) = std::sync::mpsc::channel::<()>();
    let waiting = std::thread::spawn(move || {
        while session.blocks_play()
            && !session.running()
            && ended.recv_timeout(session.interval()) == Err(RecvTimeoutError::Timeout)
        {
            session.observe(game_process::observe(None), false);
        }
        drop(claim);
    });
    let result = child.wait();
    drop(running);
    let _ = waiting.join();
    let code = result.map_err(|e| e.to_string())?;
    if code.success() {
        Ok(())
    } else {
        Err(format!("Launcher exited with {code}"))
    }
}

fn handoff(edition: Edition, label: &'static str) -> Session {
    match edition {
        Edition::Steam => Session::WaitingForFfxiv(Instant::now()),
        Edition::Windows => Session::HandedOff(label, Instant::now()),
    }
}

fn launcher_label(cfg: &LauncherConfig, mode: LaunchMode) -> &'static str {
    match mode {
        LaunchMode::Steam => "Steam",
        LaunchMode::Official => "Square Enix launcher",
        LaunchMode::Installer => "Square Enix installer",
        LaunchMode::Native if cfg.edition == Edition::Steam => "Steam",
        LaunchMode::Native if cfg!(windows) => "XIVLauncher",
        LaunchMode::Native => "XIVLauncher.Core",
    }
}
