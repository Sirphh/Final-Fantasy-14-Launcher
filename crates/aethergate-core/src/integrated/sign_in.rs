//! High-level integrated sign-in. Steam receives only a process handle. The
//! companion's private protocol remains the only channel carrying credentials.
use super::{Event, Response, companion, run_with_child};
use crate::{Edition, LauncherConfig, install, steam_sign_in};
use std::sync::mpsc;

pub struct SignIn {
    /// Keep this sender for the duration of the session. Dropping it disconnects.
    pub responses: mpsc::Sender<Response>,
    /// Ordered prompt, patch and session events. Local failures and unexpected
    /// disconnects end with Err. Companion failures arrive as Event::Error.
    pub events: async_channel::Receiver<Result<SignInEvent, String>>,
}

#[derive(Debug)]
pub struct SignInEvent {
    pub event: Event,
    /// The frontend must stay open to keep Steam's library entry alive.
    pub steam_handoff_failed: bool,
}

/// Begin an integrated Play attempt after preflight. The blocking companion
/// exchange and any Steam lease transfer run outside the frontend executor.
pub fn start(config: LauncherConfig) -> SignIn {
    let (responses, input) = mpsc::channel();
    let (output, events) = async_channel::bounded(16);
    blocking::unblock(move || {
        let mut terminal = false;
        let result = run(config, input, |update| {
            terminal = update.event.is_terminal();
            output.send_blocking(Ok(update)).is_ok()
        });
        if !terminal {
            let message = result
                .err()
                .unwrap_or_else(|| "Companion disconnected. Game exit was not confirmed.".into());
            let _ = output.send_blocking(Err(message));
        }
    })
    .detach();
    SignIn { responses, events }
}

fn run(
    config: LauncherConfig,
    input: mpsc::Receiver<Response>,
    mut publish: impl FnMut(SignInEvent) -> bool,
) -> Result<(), String> {
    if !config.uses_integrated_sign_in() {
        return Err("Integrated sign-in is not selected.".into());
    }
    let (plan, lease) = if config.edition == Edition::Steam {
        let (steam, companion) = install::integrated_steam(&config)?;
        let Some(lease) = steam_sign_in::start_entry(steam, config.steam_app_id(), &input)? else {
            publish(SignInEvent {
                event: Event::Cancelled,
                steam_handoff_failed: false,
            });
            return Ok(());
        };
        (companion, Some(lease))
    } else {
        (companion(&config.companion_command)?, None)
    };
    run_with_child(&config, plan, lease, input, |event, child, lease| {
        let steam_handoff_failed = event == Event::GameStarted
            && config.close_on_game_start
            && lease.is_some_and(|stream| steam_sign_in::handoff(stream, child).is_err());
        publish(SignInEvent {
            event,
            steam_handoff_failed,
        })
    })
}
