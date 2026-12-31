use super::*;
use std::{
    fs,
    io::{self, BufRead, Read},
    os::unix::{ffi::OsStrExt, fs::MetadataExt},
    path::Path,
};

fn game_name(name: &[u8]) -> bool {
    name.eq_ignore_ascii_case(b"ffxiv_dx11.exe") || name.eq_ignore_ascii_case(b"ffxiv.exe")
}

fn game_comm(path: &Path) -> io::Result<bool> {
    let comm = fs::read(path.join("comm"))?;
    Ok(game_name(comm.strip_suffix(b"\n").unwrap_or(&comm)))
}

fn game_image(path: &Path) -> io::Result<bool> {
    let exe = fs::read_link(path.join("exe"))?;
    let name = exe.file_name().unwrap_or_default().as_bytes();
    if game_name(name) {
        return Ok(true);
    }
    if !matches!(
        name,
        b"wine" | b"wine64" | b"wine-preloader" | b"wine64-preloader"
    ) {
        return Ok(false);
    }
    if game_comm(path)? {
        return Ok(true);
    }
    let mut first = Vec::new();
    io::BufReader::new(fs::File::open(path.join("cmdline"))?.take(4096))
        .read_until(0, &mut first)?;
    Ok(first.strip_suffix(&[0]).is_some_and(|arg| {
        game_name(
            arg.rsplit(|byte| matches!(byte, b'/' | b'\\'))
                .next()
                .unwrap_or_default(),
        )
    }))
}

fn identity(path: &Path, pid: u32) -> io::Result<Option<Identity>> {
    let stat = fs::read(path.join("stat"))?;
    let end = stat
        .iter()
        .rposition(|byte| *byte == b')')
        .ok_or_else(|| io::Error::other("Missing process name"))?;
    let mut fields = stat[end + 1..]
        .split(|byte| byte.is_ascii_whitespace())
        .filter(|field| !field.is_empty());
    if matches!(fields.next(), Some(b"Z" | b"X" | b"x")) {
        return Ok(None);
    }
    let start_ticks = fields
        .nth(18)
        .and_then(|field| str::from_utf8(field).ok()?.parse().ok())
        .ok_or_else(|| io::Error::other("Missing process start time"))?;
    Ok(Some(Identity { pid, start_ticks }))
}

/// A process can end between two reads. Its folder is missing then, and files that are
/// already open report that there is no such process.
fn gone(error: &io::Error) -> bool {
    error.kind() == io::ErrorKind::NotFound || error.raw_os_error() == Some(libc::ESRCH)
}

fn age(root: &Path, process: Identity) -> Option<Duration> {
    let ticks = unsafe { libc::sysconf(libc::_SC_CLK_TCK) };
    if ticks <= 0 {
        return None;
    }
    let uptime = fs::read_to_string(root.join("uptime")).ok()?;
    let seconds = uptime.split_whitespace().next()?.parse::<f64>().ok()?;
    Duration::try_from_secs_f64((seconds - process.start_ticks as f64 / ticks as f64).max(0.)).ok()
}

fn find(root: &Path, known: Option<Identity>) -> io::Result<Option<Identity>> {
    let uid = fs::metadata(root.join("self"))?.uid();
    if let Some(known) = known {
        let path = root.join(known.pid.to_string());
        match identity(&path, known.pid) {
            Ok(Some(current)) if current == known => return Ok(Some(current)),
            Err(error) if !gone(&error) => return Err(error),
            _ => {}
        }
    }
    let mut result = Ok(None);
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        let Some(pid) = entry
            .file_name()
            .to_str()
            .and_then(|name| name.parse().ok())
        else {
            continue;
        };
        if !entry.metadata().is_ok_and(|meta| meta.uid() == uid) {
            continue;
        }
        let path = entry.path();
        match game_image(&path) {
            Ok(true) => match identity(&path, pid) {
                Ok(Some(process)) => return Ok(Some(process)),
                Err(error) if !gone(&error) => result = Err(error),
                _ => {}
            },
            Err(error) if game_comm(&path).unwrap_or(false) => match identity(&path, pid) {
                Ok(None) => {}
                Err(stat_error) if gone(&stat_error) => {}
                _ => result = Err(error),
            },
            _ => {}
        }
    }
    result
}

pub fn observe(known: Option<Identity>) -> Observation {
    observe_at(Path::new("/proc"), known)
}

fn observe_at(root: &Path, known: Option<Identity>) -> Observation {
    match find(root, known) {
        Ok(Some(process)) => {
            let elapsed = if Some(process) == known {
                Duration::ZERO
            } else {
                age(root, process).unwrap_or_default()
            };
            Observation::Found(process, elapsed)
        }
        Ok(None) => Observation::Absent,
        Err(_) => Observation::Unavailable,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    fn fixture() -> tempfile::TempDir {
        let root = tempfile::tempdir().unwrap();
        fs::create_dir(root.path().join("self")).unwrap();
        fs::write(root.path().join("uptime"), "5000.00 1200.00\n").unwrap();
        root
    }

    fn process(root: &Path, pid: u32, image: &str, comm: &str, command: &[u8]) {
        let path = root.join(pid.to_string());
        fs::create_dir(&path).unwrap();
        symlink(image, path.join("exe")).unwrap();
        fs::write(path.join("comm"), format!("{comm}\n")).unwrap();
        fs::write(path.join("cmdline"), command).unwrap();
        stat(root, pid, 'S', 100);
    }

    fn stat(root: &Path, pid: u32, state: char, start: u64) {
        fs::write(
            root.join(pid.to_string()).join("stat"),
            format!(
                "{pid} (name ) with spaces) {state} {}{start} 999",
                "0 ".repeat(18)
            ),
        )
        .unwrap();
    }

    #[test]
    fn wrappers_launchers_and_incidental_arguments_are_not_the_game() {
        let directory = fixture();
        let root = directory.path();
        process(
            root,
            10,
            "/bin/steam",
            "steam",
            b"steam\0-applaunch\x0039210\0",
        );
        process(
            root,
            11,
            "/bin/wine",
            "ffxivboot.exe",
            b"ffxivboot.exe\0ffxiv_dx11.exe\0",
        );
        process(root, 12, "/bin/wine64", "wine64", b"wine64\0ffxiv.exe\0");
        process(
            root,
            13,
            "/bin/xivlauncher-core",
            "ffxiv.exe",
            b"ffxiv.exe\0",
        );
        process(
            root,
            14,
            "/bin/wine64",
            "wine64",
            b"/game/myffxiv_dx11.exe\0",
        );
        assert_eq!(observe_at(root, None), Observation::Absent);
    }

    #[test]
    fn recognizes_game_images_and_wine_process_names_or_first_argument() {
        for (image, comm, command) in [
            ("/games/ffxiv.exe", "renamed", ""),
            ("/proton/bin/wine64-preloader", "FFXIV_DX11.EXE", ""),
            ("/bin/wine", "main", "C:\\game\\ffxiv_dx11.exe\0"),
            ("/bin/wine64", "main", "/a path/GAME/FFXIV.EXE\0"),
        ] {
            let directory = fixture();
            let root = directory.path();
            process(root, 10, image, comm, command.as_bytes());
            let Observation::Found(identity, elapsed) = observe_at(root, None) else {
                panic!("missed {image}")
            };
            assert_eq!(
                identity,
                Identity {
                    pid: 10,
                    start_ticks: 100
                }
            );
            assert!(elapsed.as_secs() >= 4900);
        }
    }

    #[test]
    fn a_process_that_ends_while_it_is_read_is_gone() {
        let mut child = std::process::Command::new("cat")
            .stdin(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        let mut stat = fs::File::open(format!("/proc/{}/stat", child.id())).unwrap();
        drop(child.stdin.take());
        child.wait().unwrap();
        let error = stat.read_to_end(&mut Vec::new()).unwrap_err();
        assert!(gone(&error), "{error}");
    }

    #[test]
    fn tracks_identity_not_pid_and_rechecks_for_surviving_sessions() {
        let directory = fixture();
        let root = directory.path();
        let known = Identity {
            pid: 42,
            start_ticks: 100,
        };
        process(root, 42, "/game/ffxiv.exe", "ffxiv.exe", b"");
        assert_eq!(find(root, Some(known)).unwrap(), Some(known));
        fs::remove_file(root.join("42/exe")).unwrap();
        assert_eq!(observe_at(root, None), Observation::Unavailable);
        stat(root, 42, 'Z', 100);
        assert_eq!(observe_at(root, Some(known)), Observation::Absent);
        fs::remove_dir_all(root.join("42")).unwrap();
        process(root, 42, "/bin/steam", "steam", b"");
        stat(root, 42, 'R', 200);
        assert_eq!(observe_at(root, Some(known)), Observation::Absent);
        process(root, 43, "/game/ffxiv_dx11.exe", "game", b"");
        assert_eq!(find(root, Some(known)).unwrap().unwrap().pid, 43);
        fs::write(root.join("43/stat"), "malformed").unwrap();
        assert_eq!(observe_at(root, None), Observation::Unavailable);
        assert_eq!(
            observe_at(&root.join("missing"), Some(known)),
            Observation::Unavailable
        );
    }
}
