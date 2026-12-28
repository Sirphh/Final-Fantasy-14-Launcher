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
    },
    Otp {
        id: u32,
    },
    Patch {
        progress: Option<f64>,
        bytes_per_second: Option<u64>,
        remaining_bytes: Option<u64>,
    },
    Error {
        code: Failure,
    },
    Cancelled,
    GameStarted,
    Finished,
}

impl Event {
    pub fn is_terminal(&self) -> bool {
        matches!(self, Self::Error { .. } | Self::Cancelled | Self::Finished)
    }
}

/// Sanitized patch measurements. UI layers choose their own units and labels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PatchProgress {
    pub fraction: Option<f64>,
    pub bytes_per_second: Option<u64>,
    pub remaining_bytes: Option<u64>,
    pub eta_seconds: Option<u64>,
}

impl PatchProgress {
    pub fn new(
        fraction: Option<f64>,
        bytes_per_second: Option<u64>,
        remaining_bytes: Option<u64>,
    ) -> Self {
        let speed = bytes_per_second.filter(|&n| n > 0);
        let eta_seconds = remaining_bytes
            .filter(|&n| n > 0)
            .zip(speed)
            .map(|(bytes, rate)| bytes.div_ceil(rate));
        Self {
            fraction: fraction.filter(|p| (0.0..=1.0).contains(p)),
            bytes_per_second: speed,
            remaining_bytes,
            eta_seconds,
        }
    }
}

#[derive(Deserialize, Debug, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Capability {
    Login,
    Patch,
    CancelPrompt,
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
                "XIVLauncher.Core could not download, verify, or install the update. Check the game path, aria2, and connection."
            }
            Self::PatchSpace => "XIVLauncher.Core reported insufficient free space for the update.",
            Self::Launch => {
                "XIVLauncher.Core could not start the game or the game exited with an error. Check its Wine and game settings."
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
