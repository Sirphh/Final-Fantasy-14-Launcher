use aethergate_core::interface::Interface;
use std::ffi::OsString;
#[cfg(unix)]
use std::path::{Path, PathBuf};

#[derive(Debug, PartialEq, Eq)]
pub enum Start {
    Window {
        offline: bool,
        layout_drafts: bool,
        /// Overrides the saved interface once.
        interface: Option<Interface>,
    },
    Quick,
    #[cfg(unix)]
    SteamBridge(PathBuf),
    Help,
    Version,
}

pub fn parse(args: impl IntoIterator<Item = OsString>) -> Result<Start, String> {
    let args: Vec<_> = args.into_iter().collect();
    #[cfg(unix)]
    if let [flag, path] = &args[..]
        && flag == "--steam-bridge"
        && Path::new(path).is_absolute()
    {
        return Ok(Start::SteamBridge(path.into()));
    }
    let args: Vec<_> = args.iter().map(|arg| arg.to_string_lossy()).collect();
    let mut args = args.iter().map(AsRef::as_ref);
    let (mut offline, mut layout_drafts, mut interface) = (false, false, None);
    let alone = args.len() == 1;
    while let Some(arg) = args.next() {
        match arg {
            "--launch" if alone => return Ok(Start::Quick),
            "-h" | "--help" if alone => return Ok(Start::Help),
            "-V" | "--version" if alone => return Ok(Start::Version),
            "--offline" if !offline => offline = true,
            "--layout-drafts" if !layout_drafts => layout_drafts = true,
            "--interface" if interface.is_none() => {
                interface = Some(match args.next() {
                    Some("standard") => Interface::Standard,
                    Some("qt") => Interface::Qt,
                    _ => return Err("Use --interface standard or --interface qt.".into()),
                });
            }
            "--launch" | "-h" | "--help" | "-V" | "--version" | "--offline" | "--layout-drafts"
            | "--interface" => {
                return Err(
                    "Only --offline, --interface and --layout-drafts can be combined. See --help."
                        .into(),
                );
            }
            _ => return Err(format!("Unknown option: {arg}. See --help.")),
        }
    }
    Ok(Start::Window {
        offline,
        layout_drafts,
        interface,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn parse_str(args: &[&str]) -> Result<Start, String> {
        parse(args.iter().map(OsString::from))
    }
    fn window(offline: bool, layout_drafts: bool, interface: Option<Interface>) -> Start {
        Start::Window {
            offline,
            layout_drafts,
            interface,
        }
    }
    #[test]
    fn offline_does_not_fetch_news() {
        assert_eq!(parse_str(&[]).unwrap(), window(false, false, None));
        assert_eq!(
            parse_str(&["--offline"]).unwrap(),
            window(true, false, None)
        );
    }
    #[test]
    fn layout_drafts_can_run_offline() {
        assert_eq!(
            parse_str(&["--layout-drafts"]).unwrap(),
            window(false, true, None)
        );
        for args in [
            ["--layout-drafts", "--offline"],
            ["--offline", "--layout-drafts"],
        ] {
            assert_eq!(parse_str(&args).unwrap(), window(true, true, None));
        }
    }
    #[test]
    fn an_interface_can_be_chosen_for_one_start() {
        assert_eq!(
            parse_str(&["--interface", "standard"]).unwrap(),
            window(false, false, Some(Interface::Standard))
        );
        assert_eq!(
            parse_str(&["--offline", "--interface", "qt"]).unwrap(),
            window(true, false, Some(Interface::Qt))
        );
        for args in [
            &["--interface"][..],
            &["--interface", "--offline"],
            &["--interface", "qt", "--interface", "qt"],
            &["--launch", "--interface", "qt"],
        ] {
            assert!(parse_str(args).is_err(), "{args:?}");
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
        assert!(parse_str(&["--offline", "--launch"]).is_err());
        assert!(parse_str(&["--launch", "--layout-drafts"]).is_err());
        assert!(parse_str(&["--layout-drafts", "--layout-drafts"]).is_err());
        assert!(parse_str(&["--steam-bridge", "relative"]).is_err());
    }
    #[test]
    fn discoverable_without_display() {
        assert_eq!(parse_str(&["-h"]).unwrap(), Start::Help);
        assert_eq!(parse_str(&["--version"]).unwrap(), Start::Version);
    }
}
