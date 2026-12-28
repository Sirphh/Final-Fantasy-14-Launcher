//! UI-independent services shared by Aethergate frontends.
pub mod artwork;
pub mod bulletin;
mod command;
mod config;
mod files;
pub mod game_process;
pub mod install;
#[cfg(unix)]
pub mod integrated;
#[cfg(windows)]
#[path = "integrated/protocol.rs"]
pub mod integrated;
pub mod launch;
pub mod lodestone;
pub mod report;
pub mod session;
#[cfg_attr(windows, path = "setup/skip.rs")]
pub mod setup;
#[cfg(unix)]
pub mod steam_sign_in;
pub mod update;
pub mod worlds;

#[cfg(windows)]
pub use command::WindowsChild;
pub use command::{CommandSpec, LaunchMode, build_command, is_boot, is_setup, play_mode};
pub use config::{
    Characters, Edition, ExpansionArtwork, LauncherConfig, SteamClient, Theme, config_path,
};
