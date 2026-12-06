use std::{
    env, fs,
    io::{self, Read, Write},
    os::{
        fd::AsRawFd,
        unix::{
            fs::{MetadataExt, PermissionsExt},
            net::{UnixListener, UnixStream},
        },
    },
    path::Path,
    process::Child,
    sync::mpsc::{Receiver, TryRecvError},
    thread,
    time::{Duration, Instant},
};

use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::core::{
    CommandSpec, Edition, LaunchMode, LauncherConfig, build_command, resolve_program,
};

const VERSION: u32 = 1;
const MAX_FRAME: usize = 8192;
const OPEN_TIMEOUT: Duration = Duration::from_secs(40);
const HELLO_TIMEOUT: Duration = Duration::from_secs(5);
const IO_INTERVAL: Duration = Duration::from_millis(120);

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

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Request<'a> {
    Start {
        version: u32,
    },
    Account {
        id: u32,
        username: &'a str,
        password: &'a str,
        use_otp: bool,
        free_trial: bool,
    },
    Otp {
        id: u32,
        code: &'a str,
    },
    Cancel,
}

impl Response {
    fn request(&self) -> Request<'_> {
        match self {
            Self::Account {
                id,
                username,
                password,
                use_otp,
                free_trial,
            } => Request::Account {
                id: *id,
                username,
                password,
                use_otp: *use_otp,
                free_trial: *free_trial,
            },
            Self::Otp { id, code } => Request::Otp { id: *id, code },
            Self::Cancel => Request::Cancel,
        }
    }
}

pub fn companion(config: &LauncherConfig) -> Result<CommandSpec, String> {
    if config.edition == Edition::Windows {
        return resolve_program(&config.companion_command)
            .map(CommandSpec::new)
            .map_err(|e| {
                format!("Install the Aethergate-compatible XIVLauncher.Core companion. {e}")
            });
    }
    let plan = build_command(config, LaunchMode::Native)?;
    if plan.args.first().is_some_and(|arg| arg == "run")
        || config.steam_command != Path::new("steam")
    {
        return Err("Integrated Steam sign-in requires native Steam and the Aethergate-compatible XLM tool. Choose the external launcher for this Steam setup.".into());
    }
    Ok(plan)
}

/// Run on a worker thread. Dropping the response sender closes the private connection.
pub fn run(
    config: &LauncherConfig,
    plan: CommandSpec,
    responses: Receiver<Response>,
    mut publish: impl FnMut(Event) -> bool,
) -> Result<(), String> {
    let runtime = env::var_os("XDG_RUNTIME_DIR").filter(|path| {
        let path = Path::new(path);
        path.is_absolute()
            && fs::symlink_metadata(path).is_ok_and(|meta| {
                meta.is_dir() && meta.uid() == uid() && meta.permissions().mode() & 0o777 == 0o700
            })
    });
    let steam = config.edition == Edition::Steam;
    let directory = if let Some(runtime) = runtime {
        tempfile::Builder::new().prefix("ag-").tempdir_in(runtime)
    } else if steam {
        return Err(
            "Integrated Steam sign-in needs a private XDG_RUNTIME_DIR shared with native Steam."
                .into(),
        );
    } else {
        tempfile::Builder::new().prefix("ag-").tempdir_in("/tmp")
    }
    .map_err(|e| format!("Could not create a private launcher session. {e}"))?;
    let path = directory.path().join("xl");
    let listener = UnixListener::bind(&path)
        .and_then(|listener| {
            fs::set_permissions(&path, fs::Permissions::from_mode(0o600))?;
            listener.set_nonblocking(true)?;
            Ok(listener)
        })
        .map_err(|e| format!("Could not open the private launcher connection. {e}"))?;
    let path = path
        .to_str()
        .filter(|p| {
            p.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"/_-.".contains(&b))
        })
        .ok_or("The launcher session path contains characters Steam cannot forward safely.")?;
    let mut plan = plan;
    plan.args.push(format!("--aethergate-socket={path}").into());
    let mut child = plan.spawn()?;
    let result = wait_for_connection(&listener, &mut child, steam, &responses, &mut publish)
        .and_then(|stream| {
            // Only the first connection can use the endpoint.
            drop(listener);
            drop(directory);
            if let Some(stream) = stream {
                exchange(
                    stream,
                    steam.then(|| config.steam_app_id().parse().unwrap()),
                    responses,
                    publish,
                )
            } else {
                Ok(())
            }
        });
    // Reap asynchronously, including after a frontend disconnect or Steam passing
    // control to a long-lived client. A running patch / game owns its own lifetime.
    thread::spawn(move || {
        let _ = child.wait();
    });
    result
}

fn uid() -> u32 {
    // SAFETY: geteuid takes no arguments and has no preconditions.
    unsafe { libc::geteuid() }
}

fn private_peer(stream: &UnixStream) -> bool {
    let mut peer: libc::ucred = unsafe { std::mem::zeroed() };
    let mut len = std::mem::size_of_val(&peer) as libc::socklen_t;
    // SAFETY: both writable outputs are valid and len describes the size of peer.
    let result = unsafe {
        libc::getsockopt(
            stream.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_PEERCRED,
            (&mut peer as *mut libc::ucred).cast(),
            &mut len,
        )
    };
    result == 0 && peer.uid == uid()
}

fn wait_for_connection(
    listener: &UnixListener,
    child: &mut Child,
    steam: bool,
    responses: &Receiver<Response>,
    publish: &mut impl FnMut(Event) -> bool,
) -> Result<Option<UnixStream>, String> {
    let start = Instant::now();
    loop {
        match responses.try_recv() {
            Ok(Response::Cancel) | Err(TryRecvError::Disconnected) => {
                if !steam {
                    let _ = child.kill();
                }
                publish(Event::Cancelled);
                return Ok(None);
            }
            _ => {}
        }
        match listener.accept() {
            Ok((stream, _)) if private_peer(&stream) => return Ok(Some(stream)),
            Ok(_) => continue,
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {}
            Err(_) => return Err("Could not accept the private launcher connection.".into()),
        }
        match child.try_wait() {
            Ok(Some(code)) if !steam || !code.success() => {
                return Err(format!(
                    "The selected launcher exited before connecting ({code}). Check the companion installation."
                ));
            }
            Err(_) => return Err("Could not monitor the selected launcher.".into()),
            _ => {}
        }
        if start.elapsed() >= OPEN_TIMEOUT {
            if !steam {
                let _ = child.kill();
            }
            return Err(if steam {
                "The selected Steam library entry did not connect. Check that its compatible XLM tool is selected, then retry."
            } else {
                "XIVLauncher.Core did not connect. Check that the compatible companion is installed."
            }.into());
        }
        thread::sleep(IO_INTERVAL);
    }
}

fn write_request(stream: &mut UnixStream, request: &Request<'_>) -> Result<(), String> {
    let mut data = Zeroizing::new(Vec::with_capacity(MAX_FRAME));
    serde_json::to_writer(&mut *data, request)
        .map_err(|_| "Could not encode launcher response.")?;
    if data.len() >= MAX_FRAME {
        return Err("Launcher response was too long.".into());
    }
    data.push(b'\n');
    stream
        .write_all(&data)
        .map_err(|_| "The launcher session disconnected.".into())
}

fn exchange(
    mut stream: UnixStream,
    app_id: Option<u32>,
    responses: Receiver<Response>,
    mut publish: impl FnMut(Event) -> bool,
) -> Result<(), String> {
    stream
        .set_read_timeout(Some(IO_INTERVAL))
        .map_err(|_| "Could not initialize launcher connection.")?;
    stream
        .set_write_timeout(Some(HELLO_TIMEOUT))
        .map_err(|_| "Could not initialize launcher connection.")?;
    let deadline = Instant::now() + HELLO_TIMEOUT;
    let mut pending = Vec::new();
    let mut ready = false;
    let mut started = false;
    let mut cancelling = false;
    let mut prompt = None;
    loop {
        match responses.try_recv() {
            Ok(Response::Cancel) if !started => {
                if !ready {
                    publish(Event::Cancelled);
                    return Ok(());
                }
                write_request(&mut stream, &Request::Cancel)?;
                cancelling = true;
                prompt = None;
            }
            Ok(response) if !cancelling && response.matches_prompt(prompt) => {
                write_request(&mut stream, &response.request())?;
                prompt = None;
            }
            Err(TryRecvError::Disconnected) => return Ok(()),
            _ => {}
        }

        let mut chunk = [0; 1024];
        match stream.read(&mut chunk) {
            Ok(0) if started => return Ok(()),
            Ok(0) => {
                return Err("The launcher session disconnected before the game started.".into());
            }
            Ok(n) => pending.extend_from_slice(&chunk[..n]),
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock
                        | io::ErrorKind::TimedOut
                        | io::ErrorKind::Interrupted
                ) => {}
            Err(_) if started => return Ok(()),
            Err(_) => return Err("The launcher session disconnected.".into()),
        }
        while let Some(end) = pending.iter().position(|&byte| byte == b'\n') {
            if end >= MAX_FRAME {
                return Err("The launcher sent an oversized message.".into());
            }
            let event = serde_json::from_slice::<Event>(&pending[..end])
                .map_err(|_| "The launcher sent an incompatible protocol message.")?;
            pending.drain(..=end);
            if !ready {
                match event {
                    Event::Hello { version: VERSION, capabilities, steam_app_id }
                        if steam_app_id == app_id && [Capability::Login, Capability::Patch, Capability::CancelPrompt]
                            .iter().all(|cap| capabilities.contains(cap)) => {
                        write_request(&mut stream, &Request::Start { version: VERSION })?;
                        ready = true;
                    }
                    _ => return Err("Incompatible launcher or Steam entry. Install the companion for protocol version 1.".into()),
                }
                continue;
            }
            match event {
                Event::Hello { .. } => {
                    return Err("The launcher sent a duplicate capability message.".into());
                }
                Event::Finished if !started => {
                    return Err("The launcher ended the protocol before starting the game.".into());
                }
                Event::Account { id } if !started && !cancelling => prompt = Some((id, false)),
                Event::Otp { id } if !started && !cancelling => prompt = Some((id, true)),
                Event::Account { .. } | Event::Otp { .. } => continue,
                Event::GameStarted => started = true,
                _ => {}
            }
            let terminal = matches!(
                event,
                Event::Error { .. } | Event::Cancelled | Event::Finished
            );
            if !publish(event) || terminal {
                return Ok(());
            }
        }
        if pending.len() >= MAX_FRAME {
            return Err("The launcher sent an oversized message.".into());
        }
        if !ready && Instant::now() >= deadline {
            return Err("The launcher did not complete its capability check.".into());
        }
    }
}

impl Response {
    fn matches_prompt(&self, prompt: Option<(u32, bool)>) -> bool {
        match self {
            Self::Account { id, .. } => prompt == Some((*id, false)),
            Self::Otp { id, .. } => prompt == Some((*id, true)),
            Self::Cancel => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};
    use std::{
        io::{BufRead, BufReader},
        sync::mpsc,
    };

    const HELLO: &str =
        r#"{"type":"hello","version":1,"capabilities":["login","patch","cancel_prompt"]}"#;

    struct Peer(BufReader<UnixStream>);
    impl Peer {
        fn send(&mut self, message: &str) {
            self.0.get_mut().write_all(message.as_bytes()).unwrap();
            self.0.get_mut().write_all(b"\n").unwrap();
        }

        fn receive(&mut self) -> Value {
            let mut line = String::new();
            self.0.read_line(&mut line).unwrap();
            serde_json::from_str(&line).unwrap()
        }

        fn start(&mut self) {
            self.send(HELLO);
            assert_eq!(self.receive(), json!({"type":"start","version":1}));
        }
    }

    fn fixture(
        app_id: Option<u32>,
        backend: impl FnOnce(Peer) + Send + 'static,
        mut frontend: impl FnMut(&Event, &mpsc::Sender<Response>),
    ) -> (Result<(), String>, Vec<Event>) {
        let (stream, peer) = UnixStream::pair().unwrap();
        peer.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        let job = thread::spawn(|| backend(Peer(BufReader::new(peer))));
        let (tx, rx) = mpsc::channel();
        let mut events = Vec::new();
        let result = exchange(stream, app_id, rx, |event| {
            frontend(&event, &tx);
            events.push(event);
            true
        });
        job.join().unwrap();
        (result, events)
    }

    #[test]
    fn saved_login_streams_patch_progress_and_reports_game_handoff() {
        let (outcome, events) = fixture(
            None,
            |mut backend| {
                backend.start();
                backend.send(r#"{"type":"status","stage":"signing_in"}"#);
                backend.send(r#"{"type":"patch","progress":0.5,"remaining_bytes":2048,"bytes_per_second":512}"#);
                backend.send(r#"{"type":"patch","remaining_bytes":0}"#);
                backend.send(r#"{"type":"status","stage":"starting_game"}"#);
                backend.send(r#"{"type":"game_started"}"#);
                backend.send(r#"{"type":"finished"}"#);
            },
            |_, _| {},
        );
        outcome.unwrap();
        assert_eq!(
            events,
            [
                Event::Status {
                    stage: Stage::SigningIn
                },
                Event::Patch {
                    progress: Some(0.5),
                    remaining_bytes: Some(2048),
                    bytes_per_second: Some(512)
                },
                Event::Patch {
                    progress: None,
                    remaining_bytes: Some(0),
                    bytes_per_second: None
                },
                Event::Status {
                    stage: Stage::StartingGame
                },
                Event::GameStarted,
                Event::Finished,
            ]
        );
    }

    #[test]
    fn transmits_only_matching_account_and_otp_responses_and_reports_failure() {
        let (outcome, events) = fixture(
            None,
            |mut backend| {
                backend.start();
                backend.send(r#"{"type":"account","id":11}"#);
                assert_eq!(
                    backend.receive(),
                    json!({
                        "type": "account", "id": 11, "username": "fixture-user",
                        "password": "fixture-password", "use_otp": true, "free_trial": false
                    })
                );
                backend.send(r#"{"type":"otp","id":12}"#);
                assert_eq!(
                    backend.receive(),
                    json!({"type":"otp","id":12,"code":"123456"})
                );
                backend.send(r#"{"type":"error","code":"patch_space"}"#);
            },
            |event, tx| match event {
                Event::Account { id } => {
                    tx.send(Response::Otp {
                        id: *id,
                        code: Zeroizing::new("000000".into()),
                    })
                    .unwrap();
                    tx.send(Response::Account {
                        id: *id,
                        username: Zeroizing::new("fixture-user".into()),
                        password: Zeroizing::new("fixture-password".into()),
                        use_otp: true,
                        free_trial: false,
                    })
                    .unwrap();
                }
                Event::Otp { id } => tx
                    .send(Response::Otp {
                        id: *id,
                        code: Zeroizing::new("123456".into()),
                    })
                    .unwrap(),
                _ => {}
            },
        );
        outcome.unwrap();
        assert_eq!(
            events.last(),
            Some(&Event::Error {
                code: Failure::PatchSpace
            })
        );
    }

    #[test]
    fn capability_check_rejects_wrong_version_capabilities_and_steam_app() {
        for (app_id, hello) in [
            (None, HELLO.replace("version\":1", "version\":2")),
            (None, HELLO.replace("\"patch\"", "\"unknown\"")),
            (Some(312060), HELLO.to_owned()),
        ] {
            let (outcome, events) =
                fixture(app_id, move |mut backend| backend.send(&hello), |_, _| {});
            assert!(outcome.unwrap_err().contains("Incompatible"));
            assert!(events.is_empty());
        }
    }

    #[test]
    fn handles_cancellation_disconnect_and_oversized_messages() {
        let (outcome, events) = fixture(
            None,
            |mut backend| {
                backend.start();
                backend.send(r#"{"type":"otp","id":12}"#);
                assert_eq!(backend.receive(), json!({"type":"cancel"}));
                backend.send(r#"{"type":"cancelled"}"#);
            },
            |_, tx| tx.send(Response::Cancel).unwrap(),
        );
        outcome.unwrap();
        assert_eq!(events.last(), Some(&Event::Cancelled));

        let (outcome, _) = fixture(None, |mut backend| backend.start(), |_, _| {});
        assert!(outcome.unwrap_err().contains("disconnected"));
        let (outcome, _) = fixture(
            None,
            |mut backend| {
                backend.start();
                backend.send(&"x".repeat(MAX_FRAME));
            },
            |_, _| {},
        );
        assert!(outcome.unwrap_err().contains("oversized"));
        let (outcome, _) = fixture(
            None,
            |mut backend| {
                backend.start();
                backend.send(r#"{"type":"game_started"}"#);
            },
            |_, _| {},
        );
        outcome.unwrap();
    }
}
