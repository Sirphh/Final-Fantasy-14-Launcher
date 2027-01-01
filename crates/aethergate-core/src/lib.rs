//! UI-independent services shared by Aethergate frontends.
#![cfg_attr(all(unix, not(test)), forbid(unsafe_code))]

pub mod artwork;
pub mod bulletin;
mod command;
mod config;
pub mod date;
mod files;
pub mod game_process;
mod http;
#[doc(hidden)]
pub use http::stand_in;
pub mod install;
#[cfg(unix)]
pub mod integrated;
#[cfg(windows)]
#[path = "integrated/protocol.rs"]
pub mod integrated;
pub mod interface;
pub mod launch;
pub mod lodestone;
mod progress;
pub use progress::DownloadProgress;
pub mod report;
pub mod session;
pub mod setup;
#[cfg(unix)]
pub mod steam_sign_in;
pub mod update;
pub mod worlds;

pub use artwork::Artwork;
#[cfg(windows)]
pub use command::WindowsChild;
pub use command::{
    CommandSpec, LaunchMode, build_command, is_boot, is_setup, play_mode, resolve_program,
};
pub use config::{Characters, Edition, LauncherConfig, SteamClient, Theme, config_path};
