use std::{
    env, fs,
    io::{self, Read, Write},
    mem::MaybeUninit,
    os::fd::AsFd,
    os::unix::{
        fs::{MetadataExt, PermissionsExt},
        net::{UnixListener, UnixStream},
    },
    path::Path,
    process::Child,
    sync::mpsc::{Receiver, TryRecvError},
    thread,
    time::{Duration, Instant},
};

use crate::{CommandSpec, integrated::Response};
use rustix::{
    event::{PollFd, PollFlags, poll},
    io::retry_on_intr,
    net::{
        RecvAncillaryBuffer, RecvAncillaryMessage, RecvFlags, SendAncillaryBuffer,
        SendAncillaryMessage, SendFlags, recvmsg, sendmsg,
    },
    process::{Pid, PidfdFlags, pidfd_open},
};

const POLL_INTERVAL: Duration = Duration::from_millis(100);
const LAUNCH_TIMEOUT: Duration = Duration::from_secs(40);
/// The bridge answers at once, but the system is busy while a game starts.
const CONFIRM_TIMEOUT: Duration = Duration::from_secs(3);

// Steam holds this connection open while the companion runs. No traffic from
// this socket is ever forwarded to the companion or the sign-in form.
pub fn hold_entry(path: &Path) -> io::Result<()> {
    let app: u32 = env::var("STEAM_COMPAT_APP_ID")
        .ok()
        .and_then(|app| app.parse().ok())
        .filter(|app| matches!(app, 39210 | 312060))
        .ok_or_else(|| io::Error::other("Unexpected Steam library entry"))?;
    hold_session(UnixStream::connect(path)?, app)
}

// Advertise support before the frontend sends anything. Older bridges exit
// on *any* byte, so they must keep their original frontend-owned lease.
const PIDFD_SUPPORT: u8 = 1;

fn hold_session(mut stream: UnixStream, app: u32) -> io::Result<()> {
    let mut hello = [0; 5];
    hello[..4].copy_from_slice(&app.to_be_bytes());
    hello[4] = PIDFD_SUPPORT;
    stream.write_all(&hello)?;
    let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(1))];
    let mut control = RecvAncillaryBuffer::new(&mut space);
    let mut byte = [0];
    let received = retry_on_intr(|| {
        recvmsg(
            &stream,
            &mut [io::IoSliceMut::new(&mut byte)],
            &mut control,
            RecvFlags::CMSG_CLOEXEC,
        )
    });
    match received {
        // A frontend can close without consuming the capability byte.
        Err(rustix::io::Errno::CONNRESET) => return Ok(()),
        Ok(message) if message.bytes == 0 => return Ok(()),
        Err(error) => return Err(error.into()),
        Ok(_) => {}
    }
    let Some(RecvAncillaryMessage::ScmRights(mut fds)) = control.drain().next() else {
        return Err(io::Error::other("Missing companion process handle"));
    };
    let companion = fds
        .next()
        .ok_or_else(|| io::Error::other("Missing companion process handle"))?;
    // Once the handle is received, even a frontend disconnect is harmless.
    let _ = stream.write_all(&[PIDFD_SUPPORT]);
    let mut wait = [PollFd::new(&companion, PollFlags::IN)];
    retry_on_intr(|| poll(&mut wait, None))?;
    Ok(())
}

// The bridge may run in a different PID namespace. Transfer a kernel handle
// to the exact companion, never a numeric PID or the sign-in socket.
pub fn handoff(mut stream: &UnixStream, child: &Child) -> io::Result<()> {
    let mut byte = [0];
    // Sent together with the Steam entry. An older bridge never sends it.
    stream.set_read_timeout(Some(POLL_INTERVAL))?;
    stream.read_exact(&mut byte)?;
    if byte != [PIDFD_SUPPORT] {
        return Err(io::Error::other("Unsupported Steam bridge"));
    }
    let companion = pidfd_open(Pid::from_child(child), PidfdFlags::empty())?;
    let handles = [companion.as_fd()];
    let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(1))];
    let mut control = SendAncillaryBuffer::new(&mut space);
    if !control.push(SendAncillaryMessage::ScmRights(&handles)) {
        return Err(io::Error::other("Could not attach companion handle"));
    }
    sendmsg(
        stream,
        &[io::IoSlice::new(&byte)],
        &mut control,
        SendFlags::NOSIGNAL,
    )?;
    stream.set_read_timeout(Some(CONFIRM_TIMEOUT))?;
    stream.read_exact(&mut byte)?;
    if byte != [PIDFD_SUPPORT] {
        return Err(io::Error::other("Steam bridge did not confirm handoff"));
    }
    Ok(())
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::{Command, Stdio};

    #[test]
    fn bridge_survives_frontend_disconnect_until_companion_exit() {
        let (mut frontend, bridge) = UnixStream::pair().unwrap();
        frontend
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let worker = thread::spawn(move || hold_session(bridge, 39210));
        let mut app = [0; 4];
        frontend.read_exact(&mut app).unwrap();
        assert_eq!(u32::from_be_bytes(app), 39210);

        // A real child whose lifetime is controlled by the test, not a timer.
        let mut companion = Command::new("cat").stdin(Stdio::piped()).spawn().unwrap();
        handoff(&frontend, &companion).unwrap();
        drop(frontend);
        assert!(companion.try_wait().unwrap().is_none());
        assert!(!worker.is_finished());
        drop(companion.stdin.take());
        assert!(companion.wait().unwrap().success());
        worker.join().unwrap().unwrap();
    }

    #[test]
    fn a_busy_system_can_confirm_the_handoff_late() {
        let (frontend, mut bridge) = UnixStream::pair().unwrap();
        // start_entry leaves this short limit on the connection.
        frontend.set_read_timeout(Some(POLL_INTERVAL)).unwrap();
        let worker = thread::spawn(move || {
            bridge.write_all(&[PIDFD_SUPPORT]).unwrap();
            bridge.read_exact(&mut [0]).unwrap();
            thread::sleep(POLL_INTERVAL * 5);
            bridge.write_all(&[PIDFD_SUPPORT]).unwrap();
        });
        let mut companion = Command::new("cat").stdin(Stdio::piped()).spawn().unwrap();
        let result = handoff(&frontend, &companion);
        drop(companion.stdin.take());
        companion.wait().unwrap();
        worker.join().unwrap();
        result.unwrap();
    }

    #[test]
    fn legacy_bridge_keeps_its_lease_without_a_handoff() {
        let (frontend, mut bridge) = UnixStream::pair().unwrap();
        frontend.set_nonblocking(true).unwrap();
        let mut companion = Command::new("cat").stdin(Stdio::piped()).spawn().unwrap();
        assert!(handoff(&frontend, &companion).is_err());
        bridge.set_nonblocking(true).unwrap();
        assert_eq!(
            bridge.read(&mut [0]).unwrap_err().kind(),
            io::ErrorKind::WouldBlock
        );
        assert!(companion.wait().unwrap().success());
    }
}
