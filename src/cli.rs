use std::ffi::OsString;
#[cfg(unix)]
use std::path::{Path, PathBuf};

#[derive(Debug, PartialEq, Eq)]
pub enum Start {
    Window {
        offline: bool,
        layout_drafts: bool,
    },
    Quick,
    #[cfg(unix)]
    SteamBridge(PathBuf),
    Help,
    Version,
}

pub fn parse(args: impl IntoIterator<Item = OsString>) -> Result<Start, String> {
    let mut args = args.into_iter();
    let first = args.next();
    let second = args.next();
    if args.next().is_some() {
        return Err("Only --offline and --layout-drafts can be combined. See --help.".into());
    }
    #[cfg(unix)]
    if first.as_deref().is_some_and(|arg| arg == "--steam-bridge")
        && let Some(path) = second
            .as_deref()
            .map(Path::new)
            .filter(|path| path.is_absolute())
    {
        return Ok(Start::SteamBridge(path.to_owned()));
    }
    let first = first.as_deref().map(|s| s.to_string_lossy());
    let second = second.as_deref().map(|s| s.to_string_lossy());
    match (first.as_deref(), second.as_deref()) {
        (None, None) => Ok(Start::Window {
            offline: false,
            layout_drafts: false,
        }),
        (Some("--offline"), None) => Ok(Start::Window {
            offline: true,
            layout_drafts: false,
        }),
        (Some("--layout-drafts"), None) => Ok(Start::Window {
            offline: false,
            layout_drafts: true,
        }),
        (Some("--offline"), Some("--layout-drafts"))
        | (Some("--layout-drafts"), Some("--offline")) => Ok(Start::Window {
            offline: true,
            layout_drafts: true,
        }),
        (_, Some(_)) => {
            Err("Only --offline and --layout-drafts can be combined. See --help.".into())
        }
        (Some("--launch"), None) => Ok(Start::Quick),
        (Some("-h" | "--help"), None) => Ok(Start::Help),
        (Some("-V" | "--version"), None) => Ok(Start::Version),
        (Some(s), None) => Err(format!("Unknown option: {s}. See --help.")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn parse_str(args: &[&str]) -> Result<Start, String> {
        parse(args.iter().map(OsString::from))
    }
    #[test]
    fn offline_does_not_fetch_news() {
        assert_eq!(
            parse_str(&["--offline"]).unwrap(),
            Start::Window {
                offline: true,
                layout_drafts: false,
            }
        );
    }
    #[test]
    fn layout_drafts_can_run_offline() {
        assert_eq!(
            parse_str(&["--layout-drafts"]).unwrap(),
            Start::Window {
                offline: false,
                layout_drafts: true,
            }
        );
        for args in [
            ["--layout-drafts", "--offline"],
            ["--offline", "--layout-drafts"],
        ] {
            assert_eq!(
                parse_str(&args).unwrap(),
                Start::Window {
                    offline: true,
                    layout_drafts: true,
                }
            );
        }
    }
    #[test]
    fn quick_skips_window() {
        assert_eq!(parse_str(&["--launch"]).unwrap(), Start::Quick);
    }
    #[test]
    fn reject_unknown_or_conflicting_flags() {
        assert!(parse_str(&["--playyy"]).is_err());
        assert!(parse_str(&["--launch", "--offline"]).is_err());
        assert!(parse_str(&["--launch", "--layout-drafts"]).is_err());
        assert!(parse_str(&["--layout-drafts", "--layout-drafts"]).is_err());
    }
    #[test]
    fn discoverable_without_display() {
        assert_eq!(parse_str(&["-h"]).unwrap(), Start::Help);
        assert_eq!(parse_str(&["--version"]).unwrap(), Start::Version);
    }
}
