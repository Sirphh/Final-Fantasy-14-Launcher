#![cfg_attr(windows, windows_subsystem = "windows")]

mod bridge;
mod content;
mod images;
mod play;
mod settings;
mod setup;
#[cfg(all(test, unix))]
mod ui_test;
mod updates;

use aethergate_core::{
    LauncherConfig, interface, launch,
    report::LaunchReport,
    session::{Session, WindowAction},
    update,
};
use bridge::Sender;
use serde_json::{Value, json};
use std::{
    collections::VecDeque,
    panic::{AssertUnwindSafe, catch_unwind},
    process::{ExitCode, abort},
    time::Instant,
};

const HELP: &str = "Aethergate · FINAL FANTASY XIV launcher (experimental Qt Quick version)
Usage: aethergate-qml [OPTION]
  --offline        Use cached public content and pause launcher update checks
  --layout-drafts  Compare home layouts (may be combined with --offline)
  --launch         Start the saved external route without a window
  --version        Show the version
  --help           Show this help";

fn main() -> ExitCode {
    let mut args = std::env::args_os().skip(1).collect::<Vec<_>>();
    let supervised = args.first().is_some_and(|arg| arg == interface::SUPERVISED);
    if supervised {
        args.remove(0);
    }
    #[cfg(unix)]
    if let [flag, path] = &args[..]
        && flag == "--steam-bridge"
        && std::path::Path::new(path).is_absolute()
    {
        return result(
            aethergate_core::steam_sign_in::hold_entry(path.as_ref())
                .map_err(|e| format!("Steam sign-in bridge: {e}")),
        );
    }
    match &args[..] {
        [flag] if flag == "--launch" => return result(launch::quick_launch()),
        [flag] if flag == "--version" || flag == "-V" => {
            println!("Aethergate QML {}", env!("CARGO_PKG_VERSION"))
        }
        [flag] if flag == "--help" || flag == "-h" => println!("{HELP}"),
        _ => {
            let offline = args.iter().any(|a| a == "--offline");
            let drafts = args.iter().any(|a| a == "--layout-drafts");
            if args.len() != usize::from(offline) + usize::from(drafts) {
                eprintln!("Unknown or conflicting options. See --help.");
                return ExitCode::from(2);
            }
            #[cfg(unix)]
            if [
                "DISPLAY",
                "WAYLAND_DISPLAY",
                "WAYLAND_SOCKET",
                "QT_QPA_PLATFORM",
            ]
            .iter()
            .all(|key| std::env::var_os(key).is_none())
            {
                eprintln!("No graphical session. Set DISPLAY or WAYLAND_DISPLAY, or use --launch.");
                return ExitCode::FAILURE;
            }
            let entry = interface::entry_point();
            cxx_qt::init_crate!(aethergate_qml);
            let status = bridge::ffi::run(offline, drafts, &"import QtQuick\nMain {}".into()) as u8;
            // A supervisor opens the standard interface itself.
            if status == interface::SWITCHED
                && !supervised
                && let Some(entry) = entry
            {
                return result(
                    interface::reopen(&entry, &args)
                        .map_err(|e| format!("Could not reopen {}: {e}", entry.display())),
                );
            }
            return ExitCode::from(status);
        }
    }
    ExitCode::SUCCESS
}

fn result(r: Result<(), String>) -> ExitCode {
    match r {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

/// Run a job on a thread of its own. If it panics, its result never arrives, and the
/// window would wait for it for good. End this program instead, as a panic on Qt's thread
/// does. The standard interface then opens in its place.
fn spawn(job: impl FnOnce() + Send + 'static) {
    std::thread::spawn(move || {
        if catch_unwind(AssertUnwindSafe(job)).is_err() {
            abort();
        }
    });
}

/// What happens after the window closes.
#[derive(Clone, Copy, PartialEq)]
enum Closing {
    Quit,
    /// Open the standard interface.
    Switch,
}

/// The QObject's Rust state. Only the Qt owner thread mutates this model.
/// Workers own snapshots and return their results via Sender::post.
pub(crate) struct Model {
    sender: Sender,
    cfg: LauncherConfig,
    offline: bool,
    drafts: bool,
    /// The standard interface is installed beside this one.
    standard: bool,
    settings: settings::Settings,
    setup: setup::Setup,
    content: content::Content,
    updates: update::Updater,
    launch: launch::Controller,
    play: play::Play,
    effects: Vec<(&'static str, String)>,
    message: String,
    error: bool,
    history: VecDeque<String>,
    last_stage: &'static str,
    started: Instant,
    closing: Option<Closing>,
}

impl Model {
    fn new(
        sender: Sender,
        offline: bool,
        drafts: bool,
        startup: Result<aethergate_core::setup::Startup, String>,
        updates: update::Updater,
    ) -> Self {
        let mut model = Self {
            sender,
            offline,
            drafts,
            standard: interface::entry_point().is_some(),
            updates,
            cfg: Default::default(),
            settings: Default::default(),
            setup: Default::default(),
            content: Default::default(),
            launch: Default::default(),
            play: Default::default(),
            effects: Vec::new(),
            message: String::new(),
            error: false,
            history: VecDeque::new(),
            last_stage: "",
            started: Instant::now(),
            closing: None,
        };
        match startup {
            Ok(start) => {
                model.cfg = start.config;
                model.settings.has_config = start.has_config;
                if start.first_run && !drafts {
                    model.start_setup(None);
                }
            }
            Err(e) => model.status(format!("Settings could not be read: {e}"), true),
        }
        model.load_artwork();
        model.refresh_installation();
        model.start_content();
        model.observe();
        if let Some(events) = model.updates.start_automatic_check(&model.cfg) {
            model.watch_updates(events);
        }
        model
    }

    fn sender(&self) -> Sender {
        self.sender.clone()
    }

    fn work<T: Send + 'static>(
        &self,
        job: impl FnOnce() -> T + Send + 'static,
        done: impl FnOnce(&mut Model, T) + Send + 'static,
    ) {
        let sender = self.sender();
        spawn(move || {
            let result = job();
            sender.post(move |model| done(model, result));
        });
    }

    #[cfg(windows)]
    fn navigate(&mut self, page: &'static str) {
        self.effects.push(("navigate", page.into()));
    }

    fn status(&mut self, message: impl Into<String>, error: bool) {
        self.message = message.into();
        self.error = error;
        if error {
            self.closing = None;
        }
    }

    // Only fixed, non-sensitive labels belong in the session log. Arbitrary
    // messages are transient, never copied, saved or used as log entries.
    fn record(&mut self, label: &'static str) {
        let t = self.started.elapsed().as_secs();
        self.history.push_front(format!(
            "{:02}:{:02}:{:02}   {label}",
            t / 3600,
            t / 60 % 60,
            t % 60
        ));
        self.history.truncate(100);
    }

    fn blocked(&self) -> bool {
        self.launch.blocks_play()
            || self.setup_busy()
            || self.writing()
            || self.updates.installing()
    }

    fn command(&mut self, action: &str, value: &str) {
        match action {
            "requestClose" => self.closing = Some(Closing::Quit),
            "report" => {
                let report = LaunchReport::new(
                    &self.cfg,
                    self.updates.installation(),
                    self.launch.session(),
                    self.launch.last_stage(),
                );
                self.work(
                    move || report.collect(),
                    |m, text| {
                        bridge::ffi::copy_report(&text.as_str().into());
                        m.effects.push(("copied", String::new()));
                    },
                );
            }
            "interface" => self.choose_interface(value),
            #[cfg(unix)]
            "signOut" => self.sign_out(),
            _ if action.starts_with("setup.") => self.setup_command(action, value),
            _ if action.starts_with("content.") => self.content_command(action, value),
            _ if action.starts_with("notes.") => self.notes_command(action, value),
            _ if action.starts_with("update.") => self.update_command(action),
            "play" | "fallback" | "steam" | "cancel" | "installer" | "companion" => {
                self.launch_command(action)
            }
            _ => self.preference(action, value),
        }
    }

    fn tick(&mut self, active: bool) {
        self.observe();
        self.content_tick(active);
    }

    fn window_effects(&mut self) {
        let stage = self.launch.session().stage();
        if self.last_stage != stage {
            self.last_stage = stage;
            self.record(stage);
        }
        let safe = !self.writing()
            && !self.setup_busy()
            && !self.updates.installing()
            && !self.play.signing_out;
        if let Some(closing) = self.closing
            && safe
        {
            self.effects.push(match closing {
                Closing::Quit => ("close", String::new()),
                Closing::Switch => ("exit", interface::SWITCHED.to_string()),
            });
            return;
        }
        let auto_close = safe && !self.wizard_open() && !self.updates.in_progress();
        if let Some(action) = self.launch.window_action(&self.cfg, auto_close) {
            let name = match action {
                WindowAction::Close => "close",
                WindowAction::Minimize => "minimize",
                WindowAction::Restore => "restore",
            };
            self.effects.push((name, String::new()));
        }
    }

    fn state_view(&self) -> Value {
        let session = self.launch.session();
        let busy = self.launch.busy() || self.play.integrated;
        json!({
            "offline":self.offline,"linux":cfg!(unix),"drafts":self.drafts,
            "message":self.message,"error":self.error,"history":self.history,
            "blocked":self.blocked(),"canEdit":self.can_edit(),"saving":self.writing(),
            "stage":session.label(),"running":session.running(),"retry":session == Session::SteamUnconfirmed,
            "ready":session == Session::Ready && !busy,
            "active":busy || !matches!(session, Session::Ready | Session::Detecting),
            "handedOff":matches!(session, Session::HandedOff(..)),"updating":self.updates.installing(),
            "opening":self.setup_busy(),
            "fallback": self.launch.can_fallback(),"waiting":matches!(session, Session::WaitingForFfxiv(_)),
            "cancel":self.launch.can_cancel(),"cancelUpdate":self.launch.can_cancel_update(),
            "play":self.play.view(),"route":self.route_label(),
            "closing":self.closing.is_some(),
            "busy":self.launch.blocks_play(),
            "standard":self.standard,"canSwitch":self.can_switch_interface(),
        })
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::spawn;
    use std::{env, os::unix::process::ExitStatusExt, process::Command, thread, time::Duration};

    #[test]
    fn a_panicking_worker_ends_the_program() {
        const CHILD: &str = "AETHERGATE_TEST_CHILD";
        if env::var_os(CHILD).is_some() {
            spawn(|| panic!("expected"));
            thread::sleep(Duration::from_secs(20));
            return;
        }
        let output = Command::new(env::current_exe().unwrap())
            .args([
                "--exact",
                "tests::a_panicking_worker_ends_the_program",
                "--nocapture",
            ])
            .env(CHILD, "1")
            .output()
            .unwrap();
        const SIGABRT: i32 = 6;
        assert_eq!(output.status.signal(), Some(SIGABRT));
        assert!(String::from_utf8_lossy(&output.stderr).contains("expected"));
    }
}
