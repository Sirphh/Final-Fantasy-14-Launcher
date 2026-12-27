use std::time::Duration;

#[cfg(unix)]
mod linux;
#[cfg(unix)]
pub use linux::observe;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::observe;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Identity {
    pub pid: u32,
    pub start_ticks: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Observation {
    Found(Identity, Duration),
    Absent,
    Unavailable,
}
