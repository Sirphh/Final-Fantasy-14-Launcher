use super::{Detection, Model, Operation, Wizard, display};
use aethergate_core::{
    Edition, LaunchMode, LauncherConfig, SteamClient, install,
    launch::External,
    setup::{Engine, PathField, companion},
};
use serde_json::{Value, json};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    Account,
    Launcher,
    Review,
}

pub(super) struct Linux {
    step: Step,
    edition_confirmed: bool,
    account_confirmed: bool,
    suggest_route: bool,
    pub(super) validating: bool,
    source: Option<PathBuf>,
    pub(super) approval: Option<companion::Request>,
}

impl Linux {
    pub(super) fn new(existing: bool) -> Self {
        Self {
            step: Step::Account,
            edition_confirmed: existing,
            account_confirmed: existing,
            suggest_route: !existing,
            validating: false,
            source: None,
            approval: None,
        }
    }

    pub(super) fn reviewed(&self) -> bool {
        self.step == Step::Review && !self.validating && self.approval.is_none()
    }

    fn choose_edition(&mut self, draft: &mut LauncherConfig, edition: Edition) {
        if !self.edition_confirmed || draft.edition != edition {
            draft.edition = edition;
            self.edition_confirmed = true;
            self.account_confirmed = false;
            self.suggest_route = true;
        }
    }

    fn choose_trial(&mut self, draft: &mut LauncherConfig, trial: bool) {
        if self.edition_confirmed {
            self.suggest_route |= !self.account_confirmed || draft.trial() != trial;
            draft.set_trial(trial);
            self.account_confirmed = true;
        }
    }
}

impl Wizard {
    fn use_recommendation(&mut self) {
        if let Some(detected) = &self.detected {
            detected.apply_recommendation(&mut self.draft);
            self.linux.suggest_route = false;
        }
    }

    fn can_install(&self, detection: &Detection) -> bool {
        cfg!(target_arch = "x86_64")
            && Engine::selected(&self.draft) == Engine::Integrated
            && detection.companion_target(&self.draft).is_some()
    }

    pub(super) fn linux_view(&self, view: &mut Value, installing: bool) {
        let state = &self.linux;
        view["step"] = json!(format!("{:?}", state.step));
        view["editionConfirmed"] = json!(state.edition_confirmed);
        view["accountConfirmed"] = json!(state.account_confirmed);
        view["validating"] = json!(state.validating);
        view["installing"] = json!(installing);
        view["notice"] = json!(self.notice);
        if let Some(approval) = &state.approval {
            view["approval"] = approval_view(approval);
        }
        let Some(d) = &self.detected else { return };
        if state.step == Step::Account {
            return;
        }
        let draft = &self.draft;
        view["ready"] = json!(d.ready(draft));
        view["client"] = json!(draft.steam_client);
        view["customSteam"] = json!(draft.has_custom_steam_command());
        view["prefix"] = json!(display(draft.wine_prefix.as_deref()));
        view["boot"] = json!(display(d.wine_boot.as_deref()));
        view["installer"] = json!(display(draft.official_installer.as_deref()));
        view["command"] = json!(draft.companion_command.display().to_string());
        if state.step == Step::Review {
            return;
        }

        let entry = d.steam_entry(draft);
        let request = d.companion_request(draft, state.source.as_deref());
        let wine: Vec<_> = d
            .wine_installations
            .iter()
            .map(|found| {
                json!({
                    "prefix": found.prefix.display().to_string(),
                    "selected": Some(&found.boot) == d.wine_boot.as_ref(),
                    "game": found.game,
                })
            })
            .collect();
        let games: Vec<_> = entry
            .games
            .iter()
            .map(|p| p.display().to_string())
            .collect();
        view["detected"] = json!({
            "recommended": format!("{:?}", d.recommend_engine(draft)),
            "suggestedClient": d.recommend_client(draft),
            "steam": d.steam_available(draft),
            "proton": d.proton_ready(draft),
            "xlm": d.xlm_ready(draft),
            "bridge": entry.bridge,
            "bridgeSupported": d.supports_steam_bridge(draft),
            "games": games,
            "wine": d.wine,
            "prefixes": wine,
            "installerReady": d.installer_ready,
            "xiv": d.xivlauncher,
            "installed": d.companion_installed(draft),
            "canInstall": self.can_install(d),
            "target": d.companion_target(draft).is_some(),
            "architecture": cfg!(target_arch = "x86_64"),
            "source": display(request.as_ref().and_then(|r| r.source.as_deref())),
            "canReview": request.is_some(),
            "runtime": runtime(d),
            "installs": installations(d),
        });
    }
}

fn runtime(d: &Detection) -> [(&'static str, bool); 6] {
    [
        ("Native Steam", d.native.available),
        ("Flatpak Steam", d.flatpak.available),
        ("Wine", d.wine),
        ("Proton", d.native.proton || d.flatpak.proton),
        (
            "XIVLauncher.Core",
            d.xivlauncher.is_some()
                || d.native
                    .entries
                    .iter()
                    .chain(&d.flatpak.entries)
                    .any(|e| e.xlm.is_some()),
        ),
        (
            "Aethergate companion",
            d.companion || d.native.entries.iter().any(|e| e.companion),
        ),
    ]
}

fn installations(d: &Detection) -> Vec<String> {
    let mut installs = Vec::new();
    for (name, steam) in [("Native Steam", &d.native), ("Flatpak Steam", &d.flatpak)] {
        for (entry, kind) in steam.entries.iter().zip(["Full game", "Free trial"]) {
            let count = entry.games.len();
            if count > 0 {
                let suffix = if count == 1 { "" } else { "s" };
                installs.push(format!("{name} · {kind} · {count} installation{suffix}"));
            }
        }
    }
    let count = d.wine_installations.len();
    if count > 0 {
        let suffix = if count == 1 { "" } else { "es" };
        installs.push(format!("Wine · {count} FFXIV prefix{suffix}"));
    }
    installs
}

fn approval_view(approval: &companion::Request) -> Value {
    let data = approval
        .source
        .as_ref()
        .map(|_| companion::data_directory())
        .transpose();
    let steam = match &approval.target {
        companion::Target::Standalone => None,
        companion::Target::Steam(tool) => Some(tool),
    };
    let source = approval
        .source
        .clone()
        .or_else(|| steam.map(|tool| install::xlm_companion(tool)));
    json!({
        "source": display(source.as_deref()),
        "destination": display(data.as_ref().ok().and_then(|p| p.as_deref())),
        "steam": display(steam.map(|p| p.as_path())),
        "replaces": approval.replaces,
        "error": data.err().unwrap_or_default(),
    })
}

impl Model {
    pub(super) fn linux_command(&mut self, action: &str, value: &str) {
        let Some(wizard) = &mut self.setup.wizard else {
            return;
        };
        if wizard.linux.validating {
            return;
        }
        if wizard.linux.approval.is_some() {
            if action == "setup.install" {
                self.install_companion();
            }
            return;
        }
        wizard.error.clear();
        wizard.notice = "";
        let state = &mut wizard.linux;
        let cfg = &mut wizard.draft;
        if state.step == Step::Account {
            match (action, value) {
                ("setup.edition", "Steam") => state.choose_edition(cfg, Edition::Steam),
                ("setup.edition", "Windows") => state.choose_edition(cfg, Edition::Windows),
                ("setup.trial", "true" | "false") => state.choose_trial(cfg, value == "true"),
                ("setup.next", _) if state.account_confirmed && wizard.detected.is_some() => {
                    state.step = Step::Launcher;
                    if state.suggest_route {
                        wizard.use_recommendation();
                        self.scan_setup();
                    }
                }
                _ => {}
            }
            return;
        }
        if action == "setup.back" {
            state.step = if state.step == Step::Review {
                Step::Launcher
            } else {
                Step::Account
            };
            // Invalidate open pickers even if the user returns to this step.
            if wizard.detected.is_some() {
                self.setup.revision += 1;
            }
            return;
        }
        if state.step != Step::Launcher {
            return;
        }
        let Some(d) = &wizard.detected else { return };
        let steam = cfg.edition == Edition::Steam;
        let wine = !steam && Engine::selected(cfg) == Engine::Official;
        match (action, value) {
            ("setup.next", _) => state.step = Step::Review,
            ("setup.scan", _) => self.scan_setup(),
            ("setup.recommend", _) => {
                wizard.use_recommendation();
                self.scan_setup();
            }
            ("setup.client", choice) if steam => {
                cfg.steam_client = match choice {
                    "Auto" => SteamClient::Auto,
                    "Native" => SteamClient::Native,
                    "Flatpak" => SteamClient::Flatpak,
                    _ => return,
                };
                self.setup.revision += 1;
            }
            ("setup.engine", choice) => {
                let engine = match choice {
                    "Official" => Engine::Official,
                    "External" => Engine::External,
                    "Integrated" => Engine::Integrated,
                    _ => return,
                };
                engine.apply(cfg);
                self.setup.revision += 1;
            }
            ("setup.usePrefix", id) if wine => {
                if let Some(found) = id
                    .parse::<usize>()
                    .ok()
                    .and_then(|i| d.wine_installations.get(i))
                {
                    found.apply(cfg);
                    self.scan_setup();
                }
            }
            ("setup.run", _) if wine && d.installer_ready => {
                let tool = External::setup(cfg.clone(), LaunchMode::Installer);
                if !self.blocked() {
                    self.tool(tool);
                }
            }
            ("setup.configure", _) if !steam && !wine && d.ready(cfg) => {
                let cfg = cfg.clone();
                if !self.blocked() {
                    self.configure_xiv(cfg);
                }
            }
            ("setup.reviewInstall", _) if wizard.can_install(d) => {
                wizard.linux.approval =
                    d.companion_request(&wizard.draft, wizard.linux.source.as_deref());
                self.setup.revision += 1;
            }
            _ => {
                let Some((field, revision)) = action.rsplit_once('.') else {
                    return;
                };
                if revision.parse().ok() != Some(self.setup.revision) {
                    return;
                }
                let field = match field {
                    "setup.boot" if wine => Some(PathField::Boot),
                    "setup.prefix" if wine => Some(PathField::Prefix),
                    "setup.installer" if wine => Some(PathField::Setup),
                    "setup.source" if wizard.can_install(d) => None,
                    _ => return,
                };
                self.validate_setup_path(field, value.into());
            }
        }
    }

    fn validate_setup_path(&mut self, field: Option<PathField>, path: PathBuf) {
        let Some(wizard) = &mut self.setup.wizard else {
            return;
        };
        wizard.linux.validating = true;
        self.setup.revision += 1;
        let revision = self.setup.revision;
        self.work(
            move || match field {
                Some(field) => field.validate(&path).map(|_| path),
                None => companion::validate_source(&path).map(|()| path),
            },
            move |model, result| {
                if model.setup.revision != revision {
                    return;
                }
                let Some(wizard) = &mut model.setup.wizard else {
                    return;
                };
                wizard.linux.validating = false;
                match result {
                    Ok(path) => match field {
                        Some(field) => {
                            field.set_in_draft(&mut wizard.draft, path);
                            model.scan_setup();
                        }
                        None => wizard.linux.source = Some(path),
                    },
                    Err(error) => wizard.error = error,
                }
            },
        );
    }

    fn install_companion(&mut self) {
        if self.blocked() {
            return;
        }
        let Some(wizard) = &mut self.setup.wizard else {
            return;
        };
        let Some(request) = wizard.linux.approval.take() else {
            return;
        };
        if request.source.is_some()
            && let Err(error) = companion::data_directory()
        {
            wizard.error = error;
            return;
        }
        self.setup.operation = Operation::Installing;
        self.work(
            move || request.install(),
            |model, result| {
                model.setup.operation = Operation::Idle;
                let Some(wizard) = &mut model.setup.wizard else {
                    return;
                };
                match result {
                    Ok(binary) => {
                        if let Some(binary) = binary {
                            wizard.draft.companion_command = binary;
                        }
                        wizard.notice = "Companion components installed.";
                        model.scan_setup();
                    }
                    Err(error) => {
                        model.closing = None;
                        wizard.error = error;
                    }
                }
            },
        );
    }
}
