use crate::Model;
#[cfg(unix)]
use aethergate_core::integrated::{self, Event, SignInEvent};
use aethergate_core::{
    DownloadProgress, Edition, LaunchMode, game_process,
    integrated::Response,
    launch::{self, External, Intent, LaunchEvent, Start},
    session::Session,
    setup::Engine,
};
use futures_lite::future::block_on;
use serde_json::{Value, json};
use std::time::Instant;
use zeroize::Zeroizing;

#[derive(Default)]
pub(super) struct Play {
    scanning: bool,
    last_scan: Option<Instant>,
    #[cfg(unix)]
    generation: u64,
    pub(super) integrated: bool,
    pub(super) signing_out: bool,
    prompt: Option<Prompt>,
    progress: Option<DownloadProgress>,
}

#[cfg_attr(windows, allow(dead_code))]
enum Prompt {
    Account { id: u32, can_save: bool },
    Otp(u32),
}

impl Play {
    pub(super) fn view(&self) -> Value {
        let (prompt, can_save) = match self.prompt {
            Some(Prompt::Account { can_save, .. }) => ("account", can_save),
            Some(Prompt::Otp(_)) => ("otp", false),
            None => ("", false),
        };
        json!({"active": self.integrated, "signingOut":self.signing_out, "prompt":prompt,
            "canSave":can_save, "patch":self.progress.map(metrics)})
    }
}

pub(super) fn metrics(p: DownloadProgress) -> Value {
    json!({"fraction":p.fraction, "remaining":p.remaining_bytes, "speed":p.bytes_per_second, "eta":p.eta_seconds})
}

impl Model {
    pub(super) fn route_label(&self) -> String {
        let cfg = self.launch.route(&self.cfg);
        let label = match (cfg.edition, Engine::selected(cfg)) {
            #[cfg(unix)]
            (_, Engine::Integrated) => "Integrated sign-in",
            #[cfg(unix)]
            (Edition::Steam, Engine::External) => "XLCore [XLM]",
            (Edition::Steam, _) => "Steam",
            (Edition::Windows, Engine::Official) if cfg!(unix) => "Wine",
            (_, engine) => engine.label(),
        };
        match cfg.edition {
            Edition::Windows => format!("Windows · {label}"),
            Edition::Steam if cfg.steam_trial => format!("{label} · Free Trial"),
            Edition::Steam => format!("{label} · Full Game"),
        }
    }

    pub(super) fn observe(&mut self) {
        let snapshot = self.launch.session();
        if self.play.scanning
            || self
                .play
                .last_scan
                .is_some_and(|at| at.elapsed() < snapshot.interval())
        {
            return;
        }
        self.play.scanning = true;
        self.work(
            move || game_process::observe(snapshot.process()),
            move |m, observation| {
                m.play.scanning = false;
                m.play.last_scan = Some(Instant::now());
                if m.launch.observe(snapshot, observation)
                    && snapshot.running()
                    && matches!(m.launch.session(), Session::Exited(_))
                {
                    m.play.integrated = false;
                    m.play.prompt = None;
                    m.play.progress = None;
                    m.refresh_installation();
                }
            },
        );
    }

    pub(super) fn launch_command(&mut self, action: &str) {
        if self.wizard_open() || self.setup_busy() {
            return;
        }
        match action {
            "cancel" => {
                if let Some(message) = self.launch.cancel() {
                    self.play.prompt = None;
                    self.status(message, false);
                }
            }
            "steam" => {
                let cfg = self.launch.route(&self.cfg).clone();
                self.work(
                    move || block_on(launch::open_steam(cfg)),
                    |m, result| {
                        if let Err(e) = result {
                            m.status(e, true);
                        }
                    },
                );
            }
            _ if self.blocked() => {}
            "installer" => self.tool(External::setup(self.cfg.clone(), LaunchMode::Installer)),
            #[cfg(unix)]
            "companion" => self.tool(External::configure_companion(self.cfg.clone())),
            "play" | "fallback" => {
                let intent = if action == "play" {
                    Intent::Play
                } else {
                    Intent::ExternalFallback
                };
                let Some(request) = self.launch.begin(&self.cfg, intent) else {
                    return;
                };
                self.status("", false);
                self.work(
                    move || block_on(request),
                    |m, prepared| match m.launch.accept(prepared) {
                        Start::AlreadyRunning => {
                            m.status("FINAL FANTASY XIV is already running.", false)
                        }
                        Start::Unconfirmed => {
                            m.status("Could not check for a running game. Try again.", true)
                        }
                        Start::StartingElsewhere => {
                            m.status("Another Aethergate launcher is starting the game.", false)
                        }
                        Start::External(launcher) => m.external(launcher),
                        #[cfg(unix)]
                        Start::Integrated(events) => m.sign_in(events),
                    },
                );
            }
            _ => {}
        }
    }

    pub(crate) fn tool(&mut self, launcher: External) {
        if self.writing() || self.updates.installing() || !self.launch.begin_tool() {
            return;
        }
        self.status(format!("Starting {}…", launcher.label()), false);
        self.record("Starting setup tool");
        self.external(launcher);
    }

    fn external(&self, launcher: External) {
        let label = launcher.label();
        let events = launcher.start();
        let sender = self.sender();
        std::thread::spawn(move || {
            while let Ok(event) = events.recv_blocking() {
                if !sender.post(move |m| m.external_event(label, event)) {
                    break;
                }
            }
        });
    }

    fn external_event(&mut self, label: &str, event: LaunchEvent) {
        if !self.launch.apply_external(&event) {
            return;
        }
        match event {
            LaunchEvent::Failed(e) => self.status(e, true),
            LaunchEvent::Started { handoff: None } => {
                self.status(format!("Opened {label}."), false)
            }
            LaunchEvent::Started { handoff: Some(_) } => {}
            LaunchEvent::Exited { result, .. } => {
                self.refresh_installation();
                self.scan_setup();
                match result {
                    Ok(status) if !status.success() => self.status(
                        format!("{label} exited with {status}. Check the edition and runtime."),
                        true,
                    ),
                    Err(e) => self.status(format!("Could not monitor {label}: {e}"), true),
                    _ => {}
                }
            }
        }
    }

    #[cfg(unix)]
    fn sign_in(&mut self, events: async_channel::Receiver<Result<SignInEvent, String>>) {
        self.play.generation += 1;
        let generation = self.play.generation;
        self.play.integrated = true;
        self.effects.push(("signIn", String::new()));
        let sender = self.sender();
        std::thread::spawn(move || {
            let mut failure = None;
            while let Ok(update) = events.recv_blocking() {
                match update {
                    Ok(event) => {
                        if !sender.post(move |m| {
                            if m.play.integrated && m.play.generation == generation {
                                m.companion_event(event);
                            }
                        }) {
                            return;
                        }
                    }
                    Err(error) => {
                        failure = Some(error);
                        break;
                    }
                }
            }
            sender.post(move |m| {
                if !m.play.integrated || m.play.generation != generation {
                    return;
                }
                m.launch.finish_sign_in(failure.is_some());
                m.play.integrated = false;
                m.play.prompt = None;
                m.play.progress = None;
                if let Some(error) = failure {
                    m.status(error, true);
                }
                m.refresh_installation();
            });
        });
    }

    #[cfg(unix)]
    fn companion_event(&mut self, update: SignInEvent) {
        if !self.launch.companion(&update) {
            return;
        }
        self.play.prompt = None;
        self.play.progress = None;
        self.status("", false);
        match update.event {
            Event::Account { id, can_save } => {
                self.play.prompt = Some(Prompt::Account { id, can_save })
            }
            Event::Otp { id } => self.play.prompt = Some(Prompt::Otp(id)),
            Event::Patch {
                progress,
                bytes_per_second,
                remaining_bytes,
                ..
            } => {
                self.play.progress = Some(DownloadProgress::new(
                    progress,
                    bytes_per_second,
                    remaining_bytes,
                ));
            }
            Event::Error { code } => self.status(code.message(), true),
            Event::GameStarted if update.steam_handoff_failed => self.status(
                "Steam could not take over this session. Leave Aethergate open.",
                true,
            ),
            Event::Hello { .. }
            | Event::Status { .. }
            | Event::GameStarted
            | Event::Cancelled
            | Event::Finished
            | Event::SignedOut => {}
        }
    }

    /// Forget the companion's saved account. The interface has asked for confirmation.
    #[cfg(unix)]
    pub(super) fn sign_out(&mut self) {
        if self.blocked()
            || self.wizard_open()
            || !self.cfg.uses_integrated_sign_in()
            || !self.launch.begin_tool()
        {
            return;
        }
        self.play.signing_out = true;
        self.status(
            "Signing out… Unlock your keyring if your desktop asks for it.",
            false,
        );
        let cfg = self.cfg.clone();
        self.work(
            move || integrated::sign_out(&cfg),
            |m, result| {
                m.launch.finish_tool();
                m.play.signing_out = false;
                let outcome = match result {
                    Ok(outcome) => outcome,
                    Err(error) => return m.status(error, true),
                };
                let ask = outcome.ask_for_account();
                let report = move |m: &mut Model| m.status(outcome.message(), ask);
                if m.cfg.ask_for_account == ask {
                    report(m);
                } else {
                    // A window that is closing waits for this one change.
                    let closing = m.closing.take();
                    m.edit(move |cfg| cfg.ask_for_account = ask, report);
                    m.closing = closing;
                }
            },
        );
    }

    pub(super) fn submit(
        &mut self,
        username: Zeroizing<String>,
        secret: Zeroizing<String>,
        otp: bool,
        trial: bool,
        save: bool,
    ) -> bool {
        let response = match self.play.prompt {
            Some(Prompt::Account { id, can_save }) => {
                if !Response::valid_account(&username, &secret) {
                    self.status("Enter a Square Enix ID and password.", true);
                    return false;
                }
                Response::Account {
                    id,
                    username,
                    password: secret,
                    use_otp: otp,
                    free_trial: self.cfg.edition == Edition::Windows && trial,
                    save: can_save && save,
                }
            }
            Some(Prompt::Otp(id)) => {
                if !Response::valid_otp(&secret) {
                    self.status("Enter a six-digit one-time password.", true);
                    return false;
                }
                Response::Otp { id, code: secret }
            }
            None => return false,
        };
        self.play.prompt = None;
        if self.launch.respond(response) {
            self.status("Continuing sign-in…", false);
        } else {
            self.status("Could not resume sign-in.", true);
        }
        true
    }
}
