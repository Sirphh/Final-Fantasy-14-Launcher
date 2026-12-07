use std::{
    env, fs,
    io::{self, Read, Write},
    os::unix::{
        fs::{MetadataExt, PermissionsExt},
        net::{UnixListener, UnixStream},
    },
    path::Path,
    sync::mpsc::{Receiver, TryRecvError},
    thread,
    time::{Duration, Instant},
};

use ffxiv_native_launcher::{core::CommandSpec, integrated::Response};

const POLL_INTERVAL: Duration = Duration::from_millis(100);
const LAUNCH_TIMEOUT: Duration = Duration::from_secs(40);

// Steam holds this connection open while the companion runs. No traffic from
// this socket is ever forwarded to the companion or the sign-in form.
pub fn hold_entry(path: &Path) -> io::Result<()> {
    let app: u32 = env::var("STEAM_COMPAT_APP_ID")
        .ok()
        .and_then(|app| app.parse().ok())
        .filter(|app| matches!(app, 39210 | 312060))
        .ok_or_else(|| io::Error::other("Unexpected Steam library entry"))?;
    let mut stream = UnixStream::connect(path)?;
    stream.write_all(&app.to_be_bytes())?;
    stream.read_exact(&mut [0]).or_else(|error| {
        if error.kind() == io::ErrorKind::UnexpectedEof {
            Ok(())
        } else {
            Err(error)
        }
    })
}

pub fn start_entry(
    mut steam: CommandSpec,
    app: &str,
    responses: &Receiver<Response>,
) -> Result<Option<UnixStream>, String> {
    // SAFETY: geteuid has no arguments or preconditions.
    let uid = unsafe { libc::geteuid() };
    let runtime = env::var_os("XDG_RUNTIME_DIR")
        .filter(|value| {
            let path = Path::new(value);
            path.is_absolute()
                && fs::symlink_metadata(path).is_ok_and(|meta| {
                    meta.is_dir() && meta.uid() == uid && meta.permissions().mode() & 0o777 == 0o700
                })
        })
        .ok_or("Integrated Steam sign-in needs a private XDG_RUNTIME_DIR.")?;
    let session = tempfile::Builder::new()
        .prefix("ag-steam-")
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir_in(runtime)
        .map_err(|e| format!("Could not create the Steam launch session. {e}"))?;
    let path = session.path().join("entry");
    let arg = path
        .to_str()
        .filter(|path| {
            path.bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"/_-.".contains(&byte))
        })
        .ok_or("The Steam launch socket path contains unsupported characters.")?;
    let listener = UnixListener::bind(&path)
        .and_then(|listener| {
            listener.set_nonblocking(true)?;
            Ok(listener)
        })
        .map_err(|e| format!("Could not open the Steam launch socket. {e}"))?;
    steam
        .args
        .push(format!("--aethergate-steam-bridge={arg}").into());
    let mut child = steam.spawn()?;
    let deadline = Instant::now() + LAUNCH_TIMEOUT;
    let expected = app
        .parse::<u32>()
        .expect("numeric Steam app ID")
        .to_be_bytes();
    let result = loop {
        if matches!(
            responses.try_recv(),
            Ok(Response::Cancel) | Err(TryRecvError::Disconnected)
        ) {
            break Ok(None);
        }
        match listener.accept() {
            Ok((mut stream, _)) => {
                let mut announced = [0; 4];
                if stream.set_read_timeout(Some(POLL_INTERVAL)).is_ok()
                    && stream.read_exact(&mut announced).is_ok()
                    && announced == expected
                {
                    break Ok(Some(stream));
                }
            }
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {}
            Err(e) => break Err(format!("Could not accept the Steam launch connection. {e}")),
        }
        match child.try_wait() {
            Ok(Some(status)) if !status.success() => {
                break Err(format!("Steam exited with {status}."));
            }
            Err(e) => break Err(format!("Could not monitor Steam. {e}")),
            _ => {}
        }
        if Instant::now() >= deadline {
            break Err("Steam did not start the sign-in bridge. Check the Aethergate hook and XLCore [XLM] in Steam.".into());
        }
        thread::sleep(POLL_INTERVAL);
    };
    thread::spawn(move || {
        let _ = child.wait();
    });
    result
}
