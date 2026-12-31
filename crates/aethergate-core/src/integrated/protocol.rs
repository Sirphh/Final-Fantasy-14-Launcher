use serde::Deserialize;
use zeroize::Zeroizing;

#[derive(Deserialize, Debug, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Event {
    Hello {
        version: u32,
        capabilities: Vec<Capability>,
        steam_app_id: Option<u32>,
    },
    Status {
        stage: Stage,
    },
    Account {
        id: u32,
        /// Offer to keep this account for the next launch.
        #[serde(default)]
        can_save: bool,
    },
    Otp {
        id: u32,
    },
    Patch {
        progress: Option<f64>,
        bytes_per_second: Option<u64>,
        remaining_bytes: Option<u64>,
        /// The companion stops the update on request. Older ones install every patch first.
        #[serde(default)]
        can_cancel: bool,
    },
    Error {
        code: Failure,
    },
    Cancelled,
    GameStarted,
    Finished,
    SignedOut,
}

impl Event {
    pub fn is_terminal(&self) -> bool {
        matches!(
            self,
            Self::Error { .. } | Self::Cancelled | Self::Finished | Self::SignedOut
        )
    }
}

pub use crate::DownloadProgress as PatchProgress;

#[derive(Deserialize, Debug, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Capability {
    Login,
    Patch,
    CancelPrompt,
    SignOut,
    #[serde(other)]
    Other,
}

#[derive(Clone, Copy, Deserialize, Debug, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    Preparing,
    Checking,
    SigningIn,
    StartingGame,
}

#[derive(Clone, Copy, Deserialize, Debug, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Failure {
    Busy,
    Setup,
    Steam,
    Login,
    NoService,
    NoTerms,
    Maintenance,
    BootConflict,
    Patch,
    PatchSpace,
    Launch,
    Keyring,
    #[serde(other)]
    Other,
}

impl Failure {
    pub fn message(self) -> &'static str {
        match self {
            Self::Busy => "Another integrated XIVLauncher.Core session is active.",
            Self::Setup => {
                "XIVLauncher.Core could not initialize. Check its setup in the external launcher."
            }
            Self::Steam => {
                "XIVLauncher.Core could not initialize the selected Steam library entry."
            }
            Self::Login => {
                "Sign-in failed. Check the account, password, one-time code, and connection."
            }
            Self::NoService => "Square Enix reported no eligible service account.",
            Self::NoTerms => "Accept the current terms in the official launcher and retry.",
            Self::Maintenance => "The login service is unavailable or in maintenance.",
            Self::BootConflict => {
                "XIVLauncher.Core reported a boot version conflict. Check the installation in the external launcher."
            }
            Self::Patch => {
                "XIVLauncher.Core could not download, verify, or install the update. Check free disk space, the game path, aria2, and the connection."
            }
            Self::PatchSpace => "XIVLauncher.Core reported insufficient free space for the update.",
            Self::Launch => {
                "XIVLauncher.Core could not start the game or the game exited with an error. Check its Wine and game settings."
            }
            Self::Keyring => {
                "XIVLauncher.Core could not use the system keyring. Unlock it and try again."
            }
            Self::Other => {
                "XIVLauncher.Core reported an error. Open the external launcher to troubleshoot."
            }
        }
    }
}

// Secret-bearing messages deliberately do not implement Debug.
pub enum Response {
    Account {
        id: u32,
        username: Zeroizing<String>,
        password: Zeroizing<String>,
        use_otp: bool,
        free_trial: bool,
        save: bool,
    },
    Otp {
        id: u32,
        code: Zeroizing<String>,
    },
    Cancel,
}

impl Response {
    pub fn valid_account(username: &str, password: &str) -> bool {
        !username.trim().is_empty() && !password.is_empty()
    }

    pub fn valid_otp(code: &str) -> bool {
        code.len() == 6 && code.bytes().all(|byte| byte.is_ascii_digit())
    }
}
