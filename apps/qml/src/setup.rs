//! The active wizard edits a snapshot. Only a successful checked save changes
//! the launcher's configuration. Installation checks always use the saved route.
#[cfg(unix)]
mod linux;

use crate::Model;
#[cfg(unix)]
use aethergate_core::setup::Detection;
use aethergate_core::{
    Edition, LaunchMode, LauncherConfig, install,
    launch::External,
    lodestone,
    setup::{self, Engine},
};
use futures_lite::future::block_on;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

#[cfg(windows)]
type Detection = Result<PathBuf, String>;

#[derive(Default)]
pub(crate) struct Setup {
    pub(crate) installation: Option<install::Installation>,
    check: Check,
    installation_revision: u64,
    wizard: Option<Wizard>,
    // Independent from installation_revision, and never reset on reopening.
    revision: u64,
    operation: Operation,
}

#[derive(Default)]
enum Check {
    #[default]
    Idle,
    Checking,
    Unavailable(String),
    Checked(install::FileCheck),
}

#[derive(Default, PartialEq)]
enum Operation {
    #[default]
    Idle,
    Opening,
    Skipping,
    Saving,
    #[cfg(unix)]
    Installing,
}

struct Wizard {
    original: Option<LauncherConfig>,
    draft: LauncherConfig,
    first_run: bool,
    detected: Option<Detection>,
    error: String,
    #[cfg(unix)]
    notice: &'static str,
    #[cfg(unix)]
    linux: linux::Linux,
}

fn display(path: Option<&Path>) -> String {
    path.map(|p| p.display().to_string()).unwrap_or_default()
}

impl Wizard {
    fn new(original: Option<LauncherConfig>, first_run: bool) -> Self {
        Self {
            draft: original.clone().unwrap_or_default(),
            #[cfg(unix)]
            notice: "",
            #[cfg(unix)]
            linux: linux::Linux::new(original.is_some()),
            original,
            first_run,
            detected: None,
            error: String::new(),
        }
    }

    fn view(&self, model: &Model) -> Value {
        let mut view = json!({
            "revision": model.setup.revision.to_string(),
            "firstRun": self.first_run,
            "existing": self.original.is_some(),
            "unchanged": self.original.as_ref() == Some(&self.draft) && model.cfg == self.draft,
            "edition": self.draft.edition,
            "trial": self.draft.trial(),
            "entry": self.draft.steam_app_id(),
            "engine": format!("{:?}", Engine::selected(&self.draft)),
            "engineLabel": Engine::selected(&self.draft).label(),
            "scanning": self.detected.is_none(),
            "saving": model.setup.operation == Operation::Saving,
            "error": self.error,
            "waiting": model.launch.busy() || model.updates.installing(),
        });
        #[cfg(unix)]
        self.linux_view(&mut view, model.setup.operation == Operation::Installing);
        #[cfg(windows)]
        {
            view["step"] = json!("Account");
            view["editionConfirmed"] = json!(true);
            view["accountConfirmed"] = json!(true);
            view["ready"] = json!(matches!(self.detected, Some(Ok(_))));
            view["launcher"] = json!(match &self.detected {
                Some(Ok(path)) => format!("Found {}", path.display()),
                Some(Err(error)) => error.clone(),
                None => "Looking for the launcher…".into(),
            });
            view["needsSettings"] = json!(self.needs_settings());
        }
        view
    }

    #[cfg(windows)]
    fn needs_settings(&self) -> bool {
        self.draft.edition == Edition::Windows && matches!(self.detected, Some(Err(_)))
    }
}

impl Model {
    pub(crate) fn wizard_open(&self) -> bool {
        self.setup.wizard.is_some()
    }

    pub(crate) fn setup_busy(&self) -> bool {
        self.setup.operation != Operation::Idle
    }

    pub(crate) fn start_setup(&mut self, original: Option<LauncherConfig>) {
        let first_run = original.is_none();
        self.setup.wizard = Some(Wizard::new(original, first_run));
        self.scan_setup();
    }

    fn reopen_setup(&mut self) {
        if self.launch.busy() || self.updates.installing() {
            return;
        }
        self.setup.operation = Operation::Opening;
        self.work(LauncherConfig::try_load_existing, |model, result| {
            model.setup.operation = Operation::Idle;
            match result {
                Ok(original) => {
                    model.setup.wizard = Some(Wizard::new(original, false));
                    model.scan_setup();
                }
                Err(error) => model.status(error, true),
            }
        });
    }

    pub(crate) fn scan_setup(&mut self) {
        let Some(wizard) = &mut self.setup.wizard else {
            return;
        };
        #[cfg(unix)]
        {
            wizard.linux.approval = None;
            wizard.linux.validating = false;
        }
        wizard.detected = None;
        let draft = wizard.draft.clone();
        self.setup.revision += 1;
        let revision = self.setup.revision;
        self.work(
            move || {
                #[cfg(unix)]
                return block_on(Detection::scan_async(draft));
                #[cfg(windows)]
                return block_on(setup::detect_launcher(draft));
            },
            move |model, result| {
                if model.setup.revision == revision
                    && let Some(wizard) = &mut model.setup.wizard
                {
                    wizard.detected = Some(result);
                }
            },
        );
    }

    fn dismiss_setup(&mut self) {
        let Some(wizard) = &mut self.setup.wizard else {
            return;
        };
        #[cfg(unix)]
        if wizard.linux.approval.take().is_some() {
            self.setup.revision += 1;
            wizard.error.clear();
            return;
        }
        let remember = wizard.first_run;
        self.setup.wizard = None;
        if remember {
            self.setup.operation = Operation::Skipping;
            self.work(setup::remember_skip, |model, result| {
                model.setup.operation = Operation::Idle;
                if let Err(error) = result {
                    model.status(
                        format!("Could not remember that setup was skipped. {error}"),
                        true,
                    );
                }
            });
        }
    }

    fn save_setup(&mut self) {
        let Some(wizard) = &mut self.setup.wizard else {
            return;
        };
        if self.launch.busy() || self.updates.installing() || wizard.detected.is_none() {
            return;
        }
        #[cfg(unix)]
        if !wizard.linux.reviewed() {
            return;
        }
        #[cfg(windows)]
        let needs_settings = wizard.needs_settings();
        if wizard.original.as_ref() == Some(&wizard.draft) && wizard.draft == self.cfg {
            self.setup.wizard = None;
            #[cfg(windows)]
            if needs_settings {
                self.navigate("GameSettings");
            }
            return;
        }

        let original = wizard.original.clone();
        let draft = wizard.draft.clone();
        wizard.error.clear();
        self.setup.operation = Operation::Saving;
        self.work(
            move || block_on(setup::save(original, draft)),
            move |model, result| {
                model.setup.operation = Operation::Idle;
                match result {
                    Ok(next) => {
                        model.setup.wizard = None;
                        model.apply_config(next);
                        #[cfg(windows)]
                        if needs_settings {
                            model.navigate("GameSettings");
                        }
                    }
                    Err(error) => {
                        model.closing = None;
                        if let Some(wizard) = &mut model.setup.wizard {
                            wizard.error = format!("Settings were not saved. {error}");
                        }
                    }
                }
            },
        );
    }

    pub(crate) fn refresh_installation(&mut self) {
        self.setup.installation_revision += 1;
        self.setup.installation = None;
        self.setup.check = Check::Idle;
        let revision = self.setup.installation_revision;
        let config = self.cfg.clone();
        self.work(
            move || install::inspect(&config),
            move |model, installation| {
                if model.setup.installation_revision == revision {
                    model.setup.installation = Some(installation);
                }
            },
        );
    }

    fn check_files(&mut self, folder: Option<PathBuf>) {
        if matches!(self.setup.check, Check::Checking) {
            return;
        }
        self.setup.check = Check::Checking;
        let revision = self.setup.installation_revision;
        let cfg = self.cfg.clone();
        self.work(
            move || {
                if let Some(folder) = &folder && (!folder.is_absolute() || !folder.is_dir()) {
                    return Check::Unavailable("Choose a folder containing the game directory.".into());
                }
                match block_on(install::check_installation(cfg, folder)) {
                    Some(files) => Check::Checked(files),
                    None => Check::Unavailable(
                        "No installation path was detected. Choose the folder containing the game directory.".into()
                    ),
                }
            },
            move |model, check| {
                if model.setup.installation_revision == revision {
                    model.setup.check = check;
                }
            },
        );
    }

    pub(crate) fn setup_command(&mut self, action: &str, value: &str) {
        if self.setup_busy() || self.writing() {
            return;
        }
        if self.wizard_open() {
            match action {
                "setup.dismiss" => self.dismiss_setup(),
                "setup.save" => self.save_setup(),
                #[cfg(unix)]
                _ => self.linux_command(action, value),
                #[cfg(windows)]
                _ => self.windows_command(action, value),
            }
            return;
        }
        match action {
            "setup.open" => self.reopen_setup(),
            "setup.refresh" => self.refresh_installation(),
            "setup.check" => self.check_files(None),
            _ if action
                .strip_prefix("setup.folder.")
                .and_then(|v| v.parse().ok())
                == Some(self.setup.installation_revision) =>
            {
                self.check_files(Some(value.into()))
            }
            "setup.run" if !self.blocked() && self.cfg.edition == Edition::Windows => {
                self.tool(External::setup(self.cfg.clone(), LaunchMode::Installer))
            }
            "setup.configure"
                if !self.blocked()
                    && self.cfg.edition == Edition::Windows
                    && self.cfg.native_backend =>
            {
                self.configure_xiv(self.cfg.clone())
            }
            _ => {}
        }
    }

    fn configure_xiv(&mut self, cfg: LauncherConfig) {
        #[cfg(unix)]
        if cfg.uses_integrated_sign_in() {
            self.tool(External::configure_companion(cfg));
            return;
        }
        self.tool(External::setup(cfg, LaunchMode::Native));
    }

    #[cfg(windows)]
    fn windows_command(&mut self, action: &str, value: &str) {
        let Some(wizard) = &mut self.setup.wizard else {
            return;
        };
        let cfg = &mut wizard.draft;
        match (action, value) {
            ("setup.edition", "Steam") => cfg.edition = Edition::Steam,
            ("setup.edition", "Windows") => cfg.edition = Edition::Windows,
            ("setup.trial", "true" | "false") if cfg.edition == Edition::Steam => {
                cfg.set_trial(value == "true")
            }
            ("setup.engine", "Official") if cfg.edition == Edition::Windows => {
                Engine::Official.apply(cfg)
            }
            ("setup.engine", "External") if cfg.edition == Edition::Windows => {
                Engine::External.apply(cfg)
            }
            ("setup.scan", _) => {}
            _ => return,
        }
        Engine::selected(cfg).apply(cfg);
        wizard.error.clear();
        self.scan_setup();
    }

    pub(crate) fn setup_view(&self) -> Value {
        let game = self.setup.installation.as_ref();
        let check = match &self.setup.check {
            Check::Idle => json!({}),
            Check::Checking => json!({"checking": true}),
            Check::Unavailable(reason) => json!({"error": reason}),
            Check::Checked(files) => json!({
                "root": files.root.display().to_string(),
                "files": files.files,
            }),
        };
        json!({
            "open": self.wizard_open(),
            "busy": self.setup_busy(),
            "canOpen": !self.wizard_open() && !self.setup_busy() && !self.writing()
                && !self.launch.busy() && !self.updates.installing(),
            "wizard": self.setup.wizard.as_ref().map(|wizard| wizard.view(self)),
            "revision": self.setup.installation_revision.to_string(),
            "inspected": game.is_some(),
            "state": game.map_or("Checking local installation…", |g| g.state),
            "runtime": game.map_or("", |g| &g.runtime),
            "version": game.and_then(|g| g.version.as_deref()).unwrap_or_default(),
            "root": display(game.and_then(|g| g.root.as_deref())),
            "steam": game.and_then(|g| g.steam).map(|s| format!("{s:?}")).unwrap_or_default(),
            "installer": display(self.cfg.official_installer.as_deref()),
            "entry": self.cfg.steam_app_id(),
            "patches": lodestone::PATCHES,
            "check": check,
        })
    }
}
