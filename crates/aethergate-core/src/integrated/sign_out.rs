//! Forget the companion's saved account. The companion owns the keyring entry and its
//! account list, so it removes both. Nothing here contacts Steam or the login service.
use super::{Event, SessionAction, companion, exchange, start_companion};
use crate::{Edition, LauncherConfig, install};
use std::sync::mpsc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignOut {
    Removed,
    /// An older companion keeps the account. Ask for one on each launch instead.
    Unsupported,
}

impl SignOut {
    /// What to save under this name in the settings. Without a saved login, Play asks
    /// anyway and can offer to keep the next one.
    pub fn ask_for_account(self) -> bool {
        self == Self::Unsupported
    }

    pub fn message(self) -> &'static str {
        match self {
            Self::Removed => {
                "Signed out. Aethergate will ask for your account the next time you play."
            }
            Self::Unsupported => {
                "Aethergate now asks for your account each time you play. This version of the companion can’t remove the saved password, so XIVLauncher.Core still has it. Update the companion in the setup wizard, then sign out again to remove it."
            }
        }
    }
}

/// Run on a worker while Play is idle. The keyring can ask the player to unlock it.
pub fn sign_out(config: &LauncherConfig) -> Result<SignOut, String> {
    let plan = if config.edition == Edition::Steam {
        install::integrated_steam(config)?.1
    } else {
        companion(&config.companion_command)?
    };
    let (stream, mut child, app_id) = start_companion(config, plan)?;
    let (_responses, input) = mpsc::channel();
    let mut outcome = Ok(SignOut::Unsupported);
    let result = exchange(
        stream,
        app_id,
        &mut false,
        input,
        |event| {
            outcome = match event {
                Event::SignedOut => Ok(SignOut::Removed),
                Event::Error { code } => Err(code.message().to_owned()),
                _ => return true,
            };
            false
        },
        SessionAction::SignOut,
    );
    // It has answered, or is too old for the request and may have opened its window.
    let _ = child.kill();
    let _ = child.wait();
    result.and(outcome)
}
