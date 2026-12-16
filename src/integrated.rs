use std::{
    io::{self, Read, Write},
    os::{fd::OwnedFd, unix::net::UnixStream},
    path::Path,
    process::Stdio,
    sync::mpsc::{Receiver, TryRecvError},
    thread,
    time::{Duration, Instant},
};

use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::core::{CommandSpec, Edition, LauncherConfig, resolve_program};

const VERSION: u32 = 2;
const MAX_FRAME: usize = 8192;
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

pub fn companion(program: &Path) -> Result<CommandSpec, String> {
    resolve_program(program)
        .map(CommandSpec::new)
        .map_err(|e| format!("Install the Aethergate-compatible XIVLauncher.Core companion. {e}"))
}

/// Run on a worker thread. The selected companion inherits the only peer endpoint.
pub fn run(
    config: &LauncherConfig,
    plan: CommandSpec,
    steam_lease: Option<UnixStream>,
    responses: Receiver<Response>,
    mut publish: impl FnMut(Event) -> bool,
) -> Result<(), String> {
    run_with_child(config, plan, steam_lease, responses, |event, _, _| {
        publish(event)
    })
}

/// Allow the frontend to transfer the Steam lease at confirmed game start.
/// Keep the original lease until child exit if the frontend stays open.
pub fn run_with_child(
    config: &LauncherConfig,
    plan: CommandSpec,
    steam_lease: Option<UnixStream>,
    responses: Receiver<Response>,
    mut publish: impl FnMut(Event, &std::process::Child, Option<&UnixStream>) -> bool,
) -> Result<(), String> {
    let (stream, mut child, app_id) = start_companion(config, plan)?;
    let mut ready = false;
    let result = exchange(
        stream,
        app_id,
        &mut ready,
        responses,
        |event| publish(event, &child, steam_lease.as_ref()),
        SessionAction::Play,
    );
    if !ready {
        // Also close an older companion that ignored the new option and opened its GUI.
        let _ = child.kill();
    }
    thread::spawn(move || {
        let _ = child.wait();
        drop(steam_lease);
    });
    result
}

/// Verify an explicitly selected companion. Close the socket after Hello, before
/// sending Start or allowing the companion to sign in or patch the game.
pub fn verify_companion(config: &LauncherConfig, plan: CommandSpec) -> Result<(), String> {
    let (stream, mut child, app_id) = start_companion(config, plan)?;
    let (_sender, responses) = std::sync::mpsc::channel();
    let result = exchange(
        stream,
        app_id,
        &mut false,
        responses,
        |_| false,
        SessionAction::Verify,
    );
    let _ = child.kill();
    let _ = child.wait();
    result
}

fn start_companion(
    config: &LauncherConfig,
    mut plan: CommandSpec,
) -> Result<(UnixStream, std::process::Child, Option<u32>), String> {
    let (stream, peer) = UnixStream::pair()
        .map_err(|e| format!("Could not create a private launcher connection. {e}"))?;
    plan.args.push("--aethergate-stdin".into());
    let app_id = if config.edition == Edition::Steam {
        let app = config.steam_app_id();
        plan.args
            .push(format!("--aethergate-steam-app={app}").into());
        Some(app.parse().expect("numeric Steam app ID"))
    } else {
        None
    };
    let child = plan.spawn_with_stdin(Stdio::from(OwnedFd::from(peer)))?;
    Ok((stream, child, app_id))
}

enum WriteError {
    Disconnected,
    Other(String),
}

fn send_request(stream: &mut UnixStream, request: &Request<'_>) -> Result<(), WriteError> {
    let mut data = Zeroizing::new(Vec::with_capacity(MAX_FRAME));
    serde_json::to_writer(&mut *data, request)
        .map_err(|_| WriteError::Other("Could not encode launcher response.".into()))?;
    if data.len() >= MAX_FRAME {
        return Err(WriteError::Other("Launcher response was too long.".into()));
    }
    data.push(b'\n');
    stream.write_all(&data).map_err(|error| {
        if matches!(
            error.kind(),
            io::ErrorKind::BrokenPipe | io::ErrorKind::ConnectionReset
        ) {
            WriteError::Disconnected
        } else {
            WriteError::Other("The launcher session disconnected.".into())
        }
    })
}

fn write_request(stream: &mut UnixStream, request: &Request<'_>) -> Result<(), String> {
    send_request(stream, request).map_err(|error| match error {
        WriteError::Disconnected => "The launcher session disconnected.".into(),
        WriteError::Other(message) => message,
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SessionAction {
    Play,
    Verify,
}

fn exchange(
    mut stream: UnixStream,
    app_id: Option<u32>,
    ready: &mut bool,
    responses: Receiver<Response>,
    mut publish: impl FnMut(Event) -> bool,
    action: SessionAction,
) -> Result<(), String> {
    stream
        .set_read_timeout(Some(IO_INTERVAL))
        .map_err(|_| "Could not initialize launcher connection.")?;
    stream
        .set_write_timeout(Some(HELLO_TIMEOUT))
        .map_err(|_| "Could not initialize launcher connection.")?;
    let deadline = Instant::now() + HELLO_TIMEOUT;
    let mut pending = Vec::new();
    let mut started = false;
    let mut cancelling = false;
    let mut prompt = None;
    loop {
        loop {
            match responses.try_recv() {
                Ok(Response::Cancel) if !started => {
                    if !*ready {
                        publish(Event::Cancelled);
                        return Ok(());
                    }
                    if !cancelling {
                        match send_request(&mut stream, &Request::Cancel) {
                            Ok(()) => {}
                            Err(WriteError::Disconnected) => {
                                // The companion may have already sent a terminal event before closing;
                                // let the read pass surface that event or report the disconnect.
                            }
                            Err(WriteError::Other(message)) => return Err(message),
                        }
                        cancelling = true;
                        prompt = None;
                    }
                }
                Ok(response) if !cancelling && response.matches_prompt(prompt) => {
                    write_request(&mut stream, &response.request())?;
                    prompt = None;
                }
                Ok(_) => {}
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return Ok(()),
            }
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
            if !*ready {
                match event {
                    Event::Hello {
                        version: VERSION,
                        capabilities,
                        steam_app_id,
                    } if steam_app_id == app_id
                        && [
                            Capability::Login,
                            Capability::Patch,
                            Capability::CancelPrompt,
                        ]
                        .iter()
                        .all(|cap| capabilities.contains(cap)) =>
                    {
                        if action == SessionAction::Verify {
                            return Ok(());
                        }
                        write_request(&mut stream, &Request::Start { version: VERSION })?;
                        *ready = true;
                    }
                    _ => {
                        return Err(
                            "Incompatible launcher. Rebuild the companion for protocol version 2."
                                .into(),
                        );
                    }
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
        if !*ready && Instant::now() >= deadline {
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
        fs,
        io::{BufRead, BufReader},
        os::unix::fs::PermissionsExt,
        sync::mpsc,
    };

    const HELLO: &str =
        r#"{"type":"hello","version":2,"capabilities":["login","patch","cancel_prompt"]}"#;

    struct Peer(BufReader<UnixStream>);
    impl Peer {
        fn write_frame(&mut self, message: &str) -> io::Result<()> {
            let mut frame = Vec::with_capacity(message.len() + 1);
            frame.extend_from_slice(message.as_bytes());
            frame.push(b'\n');
            self.0.get_mut().write_all(&frame)
        }

        fn send(&mut self, message: &str) {
            self.write_frame(message).unwrap();
        }

        fn allow_disconnect(result: io::Result<()>) {
            if let Err(error) = result {
                assert!(
                    matches!(
                        error.kind(),
                        io::ErrorKind::BrokenPipe | io::ErrorKind::ConnectionReset
                    ),
                    "unexpected socket write error: {error}"
                );
            }
        }

        fn send_frame_allowing_disconnect(&mut self, message: &str) {
            Self::allow_disconnect(self.write_frame(message));
        }

        fn send_bytes_allowing_disconnect(&mut self, bytes: &[u8]) {
            Self::allow_disconnect(self.0.get_mut().write_all(bytes));
        }

        fn receive(&mut self) -> Value {
            let mut line = String::new();
            let bytes = self.0.read_line(&mut line).unwrap();
            assert!(bytes > 0, "frontend disconnected unexpectedly");
            serde_json::from_str(&line).unwrap()
        }

        fn start(&mut self) {
            self.send(HELLO);
            assert_eq!(self.receive(), json!({"type":"start","version":VERSION}));
        }
    }

    fn fixture(
        backend: impl FnOnce(Peer) + Send + 'static,
        mut frontend: impl FnMut(&Event, &mpsc::Sender<Response>),
    ) -> (Result<(), String>, Vec<Event>) {
        let (stream, peer) = UnixStream::pair().unwrap();
        peer.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        peer.set_write_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let job = thread::spawn(|| backend(Peer(BufReader::new(peer))));
        let (tx, rx) = mpsc::channel();
        let mut events = Vec::new();
        let result = exchange(
            stream,
            None,
            &mut false,
            rx,
            |event| {
                frontend(&event, &tx);
                events.push(event);
                true
            },
            SessionAction::Play,
        );
        job.join().unwrap();
        (result, events)
    }

    #[test]
    fn setup_capability_check_closes_without_starting_a_session() {
        let (stream, peer) = UnixStream::pair().unwrap();
        peer.set_read_timeout(Some(Duration::from_secs(1))).unwrap();
        let mut peer = Peer(BufReader::new(peer));
        peer.send(HELLO);
        let (_sender, responses) = mpsc::channel();
        exchange(
            stream,
            None,
            &mut false,
            responses,
            |_| panic!("setup must not start a sign-in session"),
            SessionAction::Verify,
        )
        .unwrap();
        assert_eq!(peer.0.read_line(&mut String::new()).unwrap(), 0);
    }

    #[test]
    fn launched_companion_uses_the_inherited_socket_for_both_directions() {
        let directory = tempfile::tempdir().unwrap();
        let executable = directory.path().join("companion");
        fs::write(
            &executable,
            format!(
                r#"#!/bin/sh
set -eu
[ "$#" -eq 1 ] && [ "$1" = "--aethergate-stdin" ] || exit 2
printf '%s\n' '{HELLO}' >&0
IFS= read -r start
[ "$start" = '{{"type":"start","version":{VERSION}}}' ] || exit 2
printf '%s\n' '{{"type":"game_started"}}' '{{"type":"finished"}}' >&0
"#
            ),
        )
        .unwrap();
        fs::set_permissions(&executable, fs::Permissions::from_mode(0o700)).unwrap();
        let config = LauncherConfig {
            edition: Edition::Windows,
            companion_command: executable,
            ..LauncherConfig::default()
        };
        let (_responses, input) = mpsc::channel();
        let mut events = Vec::new();
        run(
            &config,
            companion(&config.companion_command).unwrap(),
            None,
            input,
            |event| {
                events.push(event);
                true
            },
        )
        .unwrap();
        assert_eq!(events, [Event::GameStarted, Event::Finished]);
    }

    #[test]
    fn saved_login_streams_patch_progress_and_reports_game_handoff() {
        let (outcome, events) = fixture(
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
    fn capability_check_rejects_old_version_and_missing_capabilities() {
        for hello in [
            HELLO.replace("version\":2", "version\":1"),
            HELLO.replace("\"patch\"", "\"unknown\""),
        ] {
            let (outcome, events) = fixture(move |mut backend| backend.send(&hello), |_, _| {});
            assert!(outcome.unwrap_err().contains("Incompatible"));
            assert!(events.is_empty());
        }
    }

    #[test]
    fn disconnect_after_game_start_does_not_invent_a_finished_event() {
        let (result, events) = fixture(
            |mut backend| {
                backend.start();
                backend.send(r#"{"type":"game_started"}"#);
            },
            |_, _| {},
        );
        result.unwrap();
        assert_eq!(events, [Event::GameStarted]);
    }

    #[test]
    fn handles_cancellation_disconnect_and_oversized_messages() {
        let (outcome, events) = fixture(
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

        let (outcome, _) = fixture(|mut backend| backend.start(), |_, _| {});
        assert!(outcome.unwrap_err().contains("disconnected"));
        let (outcome, _) = fixture(
            |mut backend| {
                backend.start();
                backend.send_frame_allowing_disconnect(&"x".repeat(MAX_FRAME));
            },
            |_, _| {},
        );
        assert!(outcome.unwrap_err().contains("oversized"));
        let (outcome, _) = fixture(
            |mut backend| {
                backend.start();
                backend.send(r#"{"type":"game_started"}"#);
            },
            |_, _| {},
        );
        outcome.unwrap();
    }

    #[test]
    fn rejects_oversized_messages_across_split_writes_and_at_frame_boundary() {
        let status = r#"{"type":"status","stage":"preparing"}"#;
        let max_valid = format!("{}{status}", " ".repeat(MAX_FRAME - 1 - status.len()));
        assert_eq!(max_valid.len() + 1, MAX_FRAME);
        let (outcome, events) = fixture(
            move |mut backend| {
                backend.start();
                backend.send(&max_valid);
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
                    stage: Stage::Preparing
                },
                Event::GameStarted,
                Event::Finished,
            ]
        );

        let too_long = format!("{}{status}", " ".repeat(MAX_FRAME - status.len()));
        assert_eq!(too_long.len() + 1, MAX_FRAME + 1);
        let (outcome, _) = fixture(
            move |mut backend| {
                backend.start();
                backend
                    .send_bytes_allowing_disconnect(format!("{status}\n{too_long}\n").as_bytes());
            },
            |_, _| {},
        );
        assert!(outcome.unwrap_err().contains("oversized"));

        // Reproduces the split-write race where exchange closes the socket as soon as
        // MAX_FRAME bytes arrive without a newline, before the peer writes the delimiter.
        let (outcome, _) = fixture(
            |mut backend| {
                backend.start();
                backend.send_bytes_allowing_disconnect(&vec![b'x'; MAX_FRAME]);
                assert_eq!(backend.0.read_line(&mut String::new()).unwrap(), 0);
                let error = backend.write_frame("").unwrap_err();
                assert!(matches!(
                    error.kind(),
                    io::ErrorKind::BrokenPipe | io::ErrorKind::ConnectionReset
                ));
                backend.send_bytes_allowing_disconnect(b"\n");
            },
            |_, _| {},
        );
        assert!(outcome.unwrap_err().contains("oversized"));
    }

    #[test]
    fn handles_early_cancellation_and_disconnect_during_cancel() {
        let (stream, peer) = UnixStream::pair().unwrap();
        peer.set_read_timeout(Some(Duration::from_secs(1))).unwrap();
        let mut peer = Peer(BufReader::new(peer));
        let (tx, rx) = mpsc::channel();
        tx.send(Response::Cancel).unwrap();
        let mut events = Vec::new();
        exchange(
            stream,
            None,
            &mut false,
            rx,
            |event| {
                events.push(event);
                true
            },
            SessionAction::Play,
        )
        .unwrap();
        assert_eq!(events, [Event::Cancelled]);
        assert_eq!(peer.0.read_line(&mut String::new()).unwrap(), 0);

        for send_error in [true, false] {
            let (trigger_tx, trigger_rx) = mpsc::channel();
            let (closed_tx, closed_rx) = mpsc::channel();
            let (outcome, events) = fixture(
                move |mut backend| {
                    backend.start();
                    backend.send(r#"{"type":"otp","id":1}"#);
                    trigger_rx.recv().unwrap();
                    if send_error {
                        backend.send(r#"{"type":"error","code":"login"}"#);
                    }
                    drop(backend);
                    closed_tx.send(()).unwrap();
                },
                |event, tx| {
                    if matches!(event, Event::Otp { .. }) {
                        tx.send(Response::Cancel).unwrap();
                        trigger_tx.send(()).unwrap();
                        closed_rx.recv().unwrap();
                    }
                },
            );
            if send_error {
                outcome.unwrap();
                assert_eq!(
                    events.last(),
                    Some(&Event::Error {
                        code: Failure::Login
                    })
                );
            } else {
                assert!(outcome.unwrap_err().contains("disconnected"));
            }
        }
    }
}
