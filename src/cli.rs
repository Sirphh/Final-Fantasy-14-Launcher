use std::ffi::OsString;

#[derive(Debug, PartialEq, Eq)]
pub enum Start {
    Window { offline: bool },
    Quick,
    Help,
    Version,
}

pub fn parse(args: impl IntoIterator<Item = OsString>) -> Result<Start, String> {
    let mut args = args.into_iter();
    let first = args.next();
    if args.next().is_some() {
        return Err("Choose one option. See --help.".into());
    }
    match first.as_deref().map(|s| s.to_string_lossy()).as_deref() {
        None => Ok(Start::Window { offline: false }),
        Some("--offline") => Ok(Start::Window { offline: true }),
        Some("--launch") => Ok(Start::Quick),
        Some("-h" | "--help") => Ok(Start::Help),
        Some("-V" | "--version") => Ok(Start::Version),
        Some(s) => Err(format!("Unknown option: {s}. See --help.")),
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
            Start::Window { offline: true }
        );
    }
    #[test]
    fn quick_skips_window() {
        assert_eq!(parse_str(&["--launch"]).unwrap(), Start::Quick);
    }
    #[test]
    fn reject_unknown_or_conflicting_flags() {
        assert!(parse_str(&["--playyy"]).is_err());
        assert!(parse_str(&["--launch", "--offline"]).is_err());
    }
    #[test]
    fn discoverable_without_display() {
        assert_eq!(parse_str(&["-h"]).unwrap(), Start::Help);
        assert_eq!(parse_str(&["--version"]).unwrap(), Start::Version);
    }
}
