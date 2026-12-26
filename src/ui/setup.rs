use super::*;
use crate::setup::{self as setup_core, Detection, Engine, companion};
use ffxiv_native_launcher::core::SteamClient;

const STEAM_DOWNLOAD: &str = "https://store.steampowered.com/about/";
const STEAM_FLATHUB: &str = "https://flathub.org/apps/com.valvesoftware.Steam";
const WINE_DOWNLOAD: &str = "https://www.winehq.org/download";
const XIV_FLATHUB: &str = "https://flathub.org/apps/dev.goats.xivlauncher";
const TRIAL_DOWNLOAD: &str = "https://freetrial.finalfantasyxiv.com/na/download";
const COMPANION_GUIDE: &str =
    "https://github.com/Sirphh/Final-Fantasy-14-Launcher/blob/main/docs/integrated-sign-in.md";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    Account,
    Launcher,
    Review,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Activity {
    Idle,
    Installing,
    Saving,
}

pub(crate) struct Wizard {
    original: Option<LauncherConfig>,
    draft: LauncherConfig,
    return_to: Page,
    step: Step,
    edition_confirmed: bool,
    account_confirmed: bool,
    suggest_route: bool,
    detection: Option<Detection>,
    scan: Option<Task<()>>,
    picker: Option<Task<()>>,
    source: Option<PathBuf>,
    approval: Option<companion::Request>,
    activity: Activity,
    notice: Option<(String, bool)>,
}

impl Wizard {
    fn new(original: Option<LauncherConfig>, return_to: Page) -> Self {
        let reviewed = original.is_some();
        let draft = original.clone().unwrap_or_default();
        Self {
            original,
            draft,
            return_to,
            step: Step::Account,
            edition_confirmed: reviewed,
            account_confirmed: reviewed,
            suggest_route: !reviewed,
            detection: None,
            scan: None,
            picker: None,
            source: None,
            approval: None,
            activity: Activity::Idle,
            notice: None,
        }
    }

    fn trial(&self) -> bool {
        match self.draft.edition {
            Edition::Steam => self.draft.steam_trial,
            Edition::Windows => self.draft.windows_trial,
        }
    }

    fn engine(&self) -> Engine {
        Engine::selected(&self.draft)
    }

    fn steam_entry<'a>(&self, detected: &'a Detection) -> &'a install::SteamEntry {
        &detected.steam(self.draft.steam_client).entries[usize::from(self.draft.steam_trial)]
    }

    fn steam_available(&self, detected: &Detection) -> bool {
        if self.draft.uses_custom_steam() {
            detected.custom_steam
        } else {
            detected.steam(self.draft.steam_client).available
        }
    }

    fn recommend(&mut self) {
        let Some(detected) = &self.detection else {
            return;
        };
        if self.draft.edition == Edition::Steam
            && (!self.draft.uses_custom_steam() || !detected.custom_steam)
        {
            self.draft.steam_client = detected.recommend_client(&self.draft);
        }
        detected
            .recommend_engine(&self.draft)
            .apply(&mut self.draft);
        if self.draft.edition == Edition::Windows
            && self.engine() == Engine::Official
            && detected.wine_boot.is_none()
            && let Some(found) = detected
                .wine_installations
                .iter()
                .find(|found| found.game)
                .or_else(|| detected.wine_installations.first())
        {
            self.draft.wine_prefix = Some(found.prefix.clone());
            self.draft.official_launcher = Some(found.boot.clone());
        }
        self.suggest_route = false;
    }

    fn ready(&self, detected: &Detection) -> bool {
        match (self.draft.edition, self.engine()) {
            (Edition::Steam, Engine::Official) => {
                self.steam_available(detected)
                    && detected.steam(self.draft.steam_client).proton
                    && !self.steam_entry(detected).xlm_selected()
            }
            (Edition::Steam, Engine::External) => {
                self.steam_available(detected)
                    && self.steam_entry(detected).xlm_selected()
                    && self.steam_entry(detected).xlm.is_some()
            }
            (Edition::Steam, Engine::Integrated) => {
                self.steam_available(detected)
                    && !self.draft.uses_custom_steam()
                    && self.steam_entry(detected).integrated
            }
            (Edition::Windows, Engine::Official) => detected.wine && detected.wine_boot.is_some(),
            (Edition::Windows, Engine::External) => detected.xivlauncher.is_some(),
            (Edition::Windows, Engine::Integrated) => detected.companion,
        }
    }

    fn companion_target(&self, detected: &Detection) -> Option<companion::Target> {
        match self.draft.edition {
            Edition::Windows => Some(companion::Target::Standalone),
            Edition::Steam
                if detected.native.available
                    && !self.draft.uses_custom_steam()
                    && self.draft.steam_client != SteamClient::Flatpak =>
            {
                let entry = self.steam_entry(detected);
                let xlm = entry.xlm.as_ref().filter(|_| entry.hook_supported)?;
                Some(companion::Target::Steam(xlm.clone()))
            }
            Edition::Steam => None,
        }
    }
}

impl Launcher {
    pub(crate) fn start_setup(&mut self, original: Option<LauncherConfig>, cx: &mut Context<Self>) {
        self.wizard = Some(Wizard::new(original, self.page));
        self.scan_setup(cx);
    }

    pub(super) fn reopen_setup(&mut self, cx: &mut Context<Self>) {
        if self.busy || self.updates.installing() || self.wizard.is_some() {
            return;
        }
        match LauncherConfig::try_load_existing() {
            Ok(original) => self.start_setup(original, cx),
            Err(error) => self.status(error, true, cx),
        }
    }

    pub(super) fn dismiss_setup(&mut self, cx: &mut Context<Self>) {
        let Some(wizard) = self.wizard.as_mut() else {
            return;
        };
        if wizard.activity != Activity::Idle {
            return;
        }
        if wizard.approval.take().is_some() {
            cx.notify();
            return;
        }
        let wizard = self.wizard.take().unwrap();
        self.navigate(wizard.return_to, cx);
        if wizard.return_to == Page::Home
            && wizard.original.is_none()
            && let Err(error) = setup_core::remember_skip()
        {
            self.status(
                format!("Could not remember that setup was skipped. {error}"),
                true,
                cx,
            );
        }
    }

    pub(crate) fn scan_setup(&mut self, cx: &mut Context<Self>) {
        let Some(wizard) = self.wizard.as_mut() else {
            return;
        };
        let draft = wizard.draft.clone();
        wizard.detection = None;
        wizard.approval = None;
        let job = cx
            .background_executor()
            .spawn(async move { Detection::scan(&draft) });
        wizard.scan = Some(cx.spawn(async move |view, cx| {
            let detection = job.await;
            let _ = view.update(cx, |s, cx| {
                if let Some(wizard) = &mut s.wizard {
                    wizard.detection = Some(detection);
                    cx.notify();
                }
            });
        }));
        cx.notify();
    }

    fn next_setup_step(&mut self, cx: &mut Context<Self>) {
        let Some(wizard) = &mut self.wizard else {
            return;
        };
        if wizard.activity != Activity::Idle
            || wizard.detection.is_none()
            || wizard.picker.is_some()
        {
            return;
        }
        match wizard.step {
            Step::Account if wizard.edition_confirmed && wizard.account_confirmed => {
                wizard.step = Step::Launcher;
                if wizard.suggest_route {
                    wizard.recommend();
                    self.scan_setup(cx);
                }
            }
            Step::Launcher if wizard.approval.is_none() => wizard.step = Step::Review,
            _ => {}
        }
        cx.notify();
    }

    fn save_setup(&mut self, cx: &mut Context<Self>) {
        let Some(wizard) = &mut self.wizard else {
            return;
        };
        if wizard.step != Step::Review || wizard.activity != Activity::Idle || self.busy {
            return;
        }
        if wizard.original.as_ref() == Some(&wizard.draft) {
            self.dismiss_setup(cx);
            return;
        }
        let original = wizard.original.clone();
        let next = wizard.draft.clone();
        wizard.activity = Activity::Saving;
        wizard.notice = None;
        let job = cx
            .background_executor()
            .spawn(async move { next.save_setup(original.as_ref()).map(|()| next) });
        cx.spawn(async move |view, cx| {
            let result = job.await;
            let _ = view.update(cx, |s, cx| match result {
                Ok(next) => {
                    let wizard = s.wizard.take().unwrap();
                    s.apply_saved_cfg(next, None, cx);
                    s.navigate(wizard.return_to, cx);
                }
                Err(error) => {
                    let wizard = s.wizard.as_mut().unwrap();
                    wizard.activity = Activity::Idle;
                    wizard.notice = Some((format!("Settings were not saved. {error}"), true));
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }

    fn setup_pick(&mut self, field: Option<Field>, cx: &mut Context<Self>) {
        let Some(wizard) = self.wizard.as_mut() else {
            return;
        };
        if wizard.picker.is_some() || wizard.step != Step::Launcher {
            return;
        }
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: field.is_some_and(|field| field != Field::Prefix),
            directories: field.is_none_or(|field| field == Field::Prefix),
            multiple: false,
            prompt: Some(
                field
                    .map_or(
                        "Choose the Aethergate companion publish folder",
                        Field::prompt,
                    )
                    .into(),
            ),
        });
        wizard.picker = Some(cx.spawn(async move |view, cx| {
            let selection = rx
                .await
                .map_err(|e| e.to_string())
                .and_then(|result| result.map_err(|e| e.to_string()));
            let checked = match selection
                .map(|paths| paths.and_then(|paths| paths.into_iter().next()))
            {
                Ok(Some(path)) => {
                    cx.background_executor()
                        .spawn(async move {
                            match field {
                                Some(field) => check_selection(field, &path).map(|_| Some(path)),
                                None => companion::validate_source(&path).map(|()| Some(path)),
                            }
                        })
                        .await
                }
                Ok(None) => Ok(None),
                Err(error) => Err(format!("Could not open the file chooser. {error}")),
            };
            let _ = view.update(cx, |s, cx| {
                let Some(wizard) = &mut s.wizard else { return };
                wizard.picker.take();
                match checked {
                    Ok(Some(path)) => {
                        wizard.notice = None;
                        wizard.approval = None;
                        if let Some(field) = field {
                            field.set(&mut wizard.draft, Some(path));
                            if field == Field::Prefix {
                                wizard.draft.official_launcher = None;
                            }
                            s.scan_setup(cx);
                        } else {
                            wizard.source = Some(path);
                        }
                    }
                    Ok(None) => {}
                    Err(error) => wizard.notice = Some((error, true)),
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn setup_install_companion(&mut self, cx: &mut Context<Self>) {
        let Some(wizard) = self.wizard.as_mut() else {
            return;
        };
        if wizard.activity != Activity::Idle || self.busy || self.updates.installing() {
            return;
        }
        let Some(approval) = wizard.approval.take() else {
            return;
        };
        wizard.activity = Activity::Installing;
        wizard.notice = None;
        let job = cx
            .background_executor()
            .spawn(async move { approval.install() });
        cx.spawn(async move |view, cx| {
            let result = job.await;
            let _ = view.update(cx, |s, cx| {
                let wizard = s.wizard.as_mut().unwrap();
                wizard.activity = Activity::Idle;
                match result {
                    Ok(binary) => {
                        if let Some(binary) = binary {
                            wizard.draft.companion_command = binary;
                        }
                        wizard.notice = Some(("Companion components installed.".into(), false));
                        s.scan_setup(cx);
                    }
                    Err(error) => {
                        wizard.notice = Some((error, true));
                        cx.notify();
                    }
                }
            });
        })
        .detach();
        cx.notify();
    }

    pub(super) fn setup_wizard(
        &self,
        wizard: &Wizard,
        client: bool,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let (title, step) = match wizard.step {
            Step::Account => ("Choose your FFXIV account", "Account · 1 of 3"),
            Step::Launcher => ("Choose a launcher", "Launcher · 2 of 3"),
            Step::Review => ("Review your launch settings", "Review · 3 of 3"),
        };
        let body = match wizard.step {
            Step::Account => self.setup_account(wizard, palette, cx),
            Step::Launcher => self.setup_launcher(wizard, palette, cx),
            Step::Review => self.setup_review(wizard, palette),
        };
        let idle = wizard.activity == Activity::Idle;
        let approval = wizard.approval.as_ref();
        let can_continue = idle
            && wizard.picker.is_none()
            && wizard.detection.is_some()
            && match wizard.step {
                Step::Account => wizard.edition_confirmed && wizard.account_confirmed,
                Step::Launcher => approval.is_none_or(|request| {
                    !self.busy && (request.source.is_none() || companion::data_directory().is_ok())
                }),
                Step::Review => !self.busy,
            };
        let unchanged = wizard.original.as_ref() == Some(&wizard.draft);
        let advance = match wizard.step {
            Step::Account => "Continue",
            Step::Launcher if approval.is_some() => "Install components",
            Step::Launcher => "Review settings",
            Step::Review if unchanged => "Done",
            Step::Review if wizard.activity == Activity::Saving => "Saving…",
            Step::Review if wizard.original.is_some() => "Apply launch changes",
            Step::Review => "Save and finish",
        };
        let progress = match wizard.activity {
            Activity::Installing => Some("Installing companion components…"),
            Activity::Saving => Some("Saving the reviewed settings…"),
            Activity::Idle if self.busy => Some("Waiting for the external launcher to finish…"),
            Activity::Idle => None,
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex_none()
                    .border_b_1()
                    .border_color(rgb(palette.rule))
                    .bg(rgb(palette.surface))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .px_5()
                            .py_2()
                            .child(
                                super::header::draggable()
                                    .flex()
                                    .flex_1()
                                    .gap_3()
                                    .items_center()
                                    .child(self.brand(palette))
                                    .child(text("Setup wizard", 14., palette.muted)),
                            )
                            .when(client, |row| {
                                row.child(self.window_controls(palette.ink, palette))
                            }),
                    ),
            )
            .child(
                div()
                    .id(("wizard-scroll", wizard.step as usize))
                    .flex_1()
                    .min_h(px(0.))
                    .overflow_y_scroll()
                    .child(
                        div()
                            .w_full()
                            .max_w(px(880.))
                            .mx_auto()
                            .p_5()
                            .flex()
                            .flex_col()
                            .gap_3()
                            .child(palette.cap(step))
                            .child(serif(title, 30., palette.ink))
                            .child(body),
                    ),
            )
            .child(
                div()
                    .flex_none()
                    .border_t_1()
                    .border_color(rgb(palette.rule))
                    .bg(rgb(palette.surface))
                    .child(
                        div()
                            .w_full()
                            .max_w(px(880.))
                            .mx_auto()
                            .px_5()
                            .py_3()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .when_some(progress, |footer, progress| {
                                footer.child(text(progress, 13., palette.muted))
                            })
                            .when_some(wizard.notice.as_ref(), |footer, (message, error)| {
                                footer.child(text(
                                    message.clone(),
                                    13.,
                                    if *error { palette.alert } else { palette.ink },
                                ))
                            })
                            .when(self.alert && wizard.notice.is_none(), |footer| {
                                footer.child(text(self.message.clone(), 13., palette.alert))
                            })
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .flex_wrap()
                                    .gap_2()
                                    .when(idle, |row| {
                                        row.child(
                                            palette
                                                .button(
                                                    "setup-dismiss",
                                                    if approval.is_some() {
                                                        "Cancel install"
                                                    } else if wizard.return_to == Page::Home {
                                                        "Skip setup"
                                                    } else {
                                                        "Close wizard"
                                                    },
                                                )
                                                .on_click(
                                                    cx.listener(|s, _, _, cx| s.dismiss_setup(cx)),
                                                ),
                                        )
                                    })
                                    .child(div().flex_1())
                                    .when(
                                        idle && wizard.step != Step::Account
                                            && wizard.approval.is_none()
                                            && wizard.picker.is_none(),
                                        |row| {
                                            row.child(
                                                palette.button("setup-back", "Back").on_click(
                                                    cx.listener(|s, _, _, cx| {
                                                        let wizard = s.wizard.as_mut().unwrap();
                                                        wizard.step = if wizard.step == Step::Review
                                                        {
                                                            Step::Launcher
                                                        } else {
                                                            Step::Account
                                                        };
                                                        cx.notify();
                                                    }),
                                                ),
                                            )
                                        },
                                    )
                                    .child(if can_continue {
                                        palette.primary("setup-next", advance).px_4().on_click(
                                            cx.listener(|s, _, _, cx| {
                                                if let Some(wizard) = &s.wizard {
                                                    if wizard.approval.is_some() {
                                                        s.setup_install_companion(cx);
                                                    } else if wizard.step == Step::Review {
                                                        s.save_setup(cx);
                                                    } else {
                                                        s.next_setup_step(cx);
                                                    }
                                                }
                                            }),
                                        )
                                    } else {
                                        palette
                                            .button("setup-next-disabled", advance)
                                            .min_h(px(44.))
                                            .opacity(0.55)
                                            .tab_stop(false)
                                            .cursor_default()
                                    }),
                            ),
                    ),
            )
    }

    fn setup_account(&self, wizard: &Wizard, palette: &Palette, cx: &mut Context<Self>) -> Div {
        let choices = |first, second| div().flex().flex_none().gap_2().child(first).child(second);
        palette
            .card()
            .flex_none()
            .child(text(
                "Choose the edition linked to your Square Enix service account.",
                14.,
                palette.muted,
            ))
            .child(palette.cap("EDITION"))
            .child(choices(
                self.setup_edition(wizard, Edition::Steam, "Steam", palette, cx),
                self.setup_edition(
                    wizard,
                    Edition::Windows,
                    "Standalone Square Enix",
                    palette,
                    cx,
                ),
            ))
            .when(wizard.edition_confirmed, |card| {
                card.child(palette.cap("ACCOUNT TYPE")).child(choices(
                    self.setup_account_type(wizard, false, "Full game", palette, cx),
                    self.setup_account_type(wizard, true, "Free trial", palette, cx),
                ))
            })
            .when(wizard.detection.is_none(), |card| {
                card.child(text(
                    "Looking for launchers and game files…",
                    13.,
                    palette.muted,
                ))
            })
    }

    fn setup_edition(
        &self,
        wizard: &Wizard,
        edition: Edition,
        label: &'static str,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        palette
            .pair(
                label,
                wizard.edition_confirmed && wizard.draft.edition == edition,
            )
            .on_click(cx.listener(move |s, _, _, cx| {
                let wizard = s.wizard.as_mut().unwrap();
                if !wizard.edition_confirmed || wizard.draft.edition != edition {
                    wizard.draft.edition = edition;
                    wizard.edition_confirmed = true;
                    wizard.account_confirmed = false;
                    wizard.suggest_route = true;
                }
                cx.notify();
            }))
    }

    fn setup_account_type(
        &self,
        wizard: &Wizard,
        trial: bool,
        label: &'static str,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        palette
            .pair(label, wizard.account_confirmed && wizard.trial() == trial)
            .on_click(cx.listener(move |s, _, _, cx| {
                let wizard = s.wizard.as_mut().unwrap();
                wizard.suggest_route |= !wizard.account_confirmed || wizard.trial() != trial;
                match wizard.draft.edition {
                    Edition::Steam => wizard.draft.steam_trial = trial,
                    Edition::Windows => wizard.draft.windows_trial = trial,
                }
                wizard.account_confirmed = true;
                cx.notify();
            }))
    }

    fn setup_launcher(&self, wizard: &Wizard, palette: &Palette, cx: &mut Context<Self>) -> Div {
        let Some(detected) = &wizard.detection else {
            return palette.card().child(text(
                "Looking for launchers and game files…",
                14.,
                palette.muted,
            ));
        };
        if let Some(approval) = &wizard.approval {
            return self.setup_approval(approval, palette);
        }
        if wizard.activity != Activity::Idle {
            return palette.card().child(text(
                "Preparing the selected companion files…",
                14.,
                palette.muted,
            ));
        }
        let steam = wizard.draft.edition == Edition::Steam;
        let descriptions = if steam {
            [
                "Steam starts the official launcher using Proton. Sign-in and game updates happen there.",
                "Steam opens XIVLauncher.Core through XLCore [XLM], chosen in the game’s Steam compatibility settings.",
                "Aethergate shows sign-in and patch progress. Requires native Steam, XLCore [XLM], and the companion with its Steam bridge.",
            ]
        } else {
            [
                "Wine runs the Square Enix Windows launcher, which handles sign-in and game updates.",
                "A separate XIVLauncher.Core window handles sign-in, patches, and game setup.",
                "Aethergate shows sign-in and patch progress using the compatible XIVLauncher.Core companion.",
            ]
        };
        let recommendation = detected.recommend_engine(&wizard.draft);
        let clients = steam.then(|| self.setup_steam_clients(wizard, detected, palette, cx));
        let choices = [Engine::Official, Engine::External, Engine::Integrated]
            .into_iter()
            .zip(descriptions)
            .map(|(engine, description)| {
                let selected = wizard.engine() == engine;
                palette
                    .control(("setup-engine", engine as usize))
                    .w_full()
                    .px_3()
                    .py_2()
                    .bg(rgb(if selected {
                        palette.selected
                    } else {
                        palette.raised
                    }))
                    .border_color(rgb(if selected {
                        palette.accent
                    } else {
                        palette.rule
                    }))
                    .hover(|style| style.bg(rgb(palette.hover)))
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .child(text(engine.label(), 15., palette.ink))
                            .when(engine == recommendation, |row| {
                                row.child(palette.cap("Recommended"))
                            }),
                    )
                    .child(text(description, 13., palette.muted))
                    .on_click(cx.listener(move |s, _, _, cx| {
                        let wizard = s.wizard.as_mut().unwrap();
                        engine.apply(&mut wizard.draft);
                        wizard.notice = None;
                        cx.notify();
                    }))
            });
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(palette.card().children(clients).children(choices))
            .child(if steam {
                self.setup_steam_route(wizard, detected, palette, cx)
            } else {
                self.setup_windows_route(wizard, detected, palette, cx)
            })
            .child(self.setup_detection(wizard, detected, palette, cx))
    }

    fn setup_steam_clients(
        &self,
        wizard: &Wizard,
        detected: &Detection,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let recommendation = detected.recommend_client(&wizard.draft);
        let custom = wizard.draft.steam_command != Path::new("steam");
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(palette.cap("STEAM CLIENT"))
            .child(
                div().flex().flex_wrap().gap_2().children(
                    [
                        (
                            SteamClient::Auto,
                            if custom {
                                "Configured runner"
                            } else {
                                "Automatic"
                            },
                        ),
                        (SteamClient::Native, "Native Steam"),
                        (SteamClient::Flatpak, "Flatpak Steam"),
                    ]
                    .map(|(client, label)| {
                        palette
                            .pair(label, wizard.draft.steam_client == client)
                            .on_click(cx.listener(move |s, _, _, cx| {
                                let wizard = s.wizard.as_mut().unwrap();
                                wizard.draft.steam_client = client;
                                wizard.notice = None;
                                cx.notify();
                            }))
                    }),
                ),
            )
            .when(
                wizard.draft.steam_client != recommendation && recommendation != SteamClient::Auto,
                |section| {
                    section.child(text(
                        if recommendation == SteamClient::Flatpak {
                            "Suggested client · Flatpak Steam"
                        } else {
                            "Suggested client · Native Steam"
                        },
                        13.,
                        palette.muted,
                    ))
                },
            )
    }

    fn setup_steam_route(
        &self,
        wizard: &Wizard,
        detected: &Detection,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let entry = wizard.steam_entry(detected);
        let mut route = palette
            .card()
            .child(serif("Steam setup", 22., palette.ink))
            .child(text(
                format!(
                    "Library entry {} · {}",
                    wizard.draft.steam_app_id(),
                    if wizard.trial() {
                        "Free Trial"
                    } else {
                        "Full Game"
                    }
                ),
                14.,
                palette.ink,
            ));
        if !wizard.steam_available(detected) {
            return route
                .child(text(
                    "Install your selected Steam client from your software center or use one of these downloads. Open Steam and sign in before scanning again.",
                    13., palette.caution,
                ))
                .child(div().flex().flex_wrap().gap_3()
                    .child(palette.link("setup-steam-download", "Steam download ↗", STEAM_DOWNLOAD))
                    .child(palette.link("setup-steam-flathub", "Steam on Flathub ↗", STEAM_FLATHUB)));
        }
        if entry.games.is_empty() {
            route = route.child(text(
                "No game files found for this entry. Add the matching game or Free Trial in Steam, then select Install from your library.",
                13., palette.muted,
            ));
        } else {
            route = route
                .child(text(
                    "Game files found in this Steam client",
                    13.,
                    palette.online,
                ))
                .children(
                    entry
                        .games
                        .iter()
                        .map(|path| text(path.display().to_string(), 12., palette.muted)),
                );
        }

        match wizard.engine() {
            Engine::Official => {
                let steam = detected.steam(wizard.draft.steam_client);
                if !steam.proton || entry.xlm_selected() {
                    route = route.child(text(
                        "In Steam, open this library entry’s Properties → Compatibility and select Proton. Steam downloads it when you start the entry.",
                        13., palette.caution,
                    ));
                }
            }
            Engine::External | Engine::Integrated => {
                if entry.xlm.is_none() || !entry.xlm_selected() {
                    route = route.child(text(
                        "Install XLCore [XLM] for this Steam client. In the matching library entry’s Properties → Compatibility, select XLCore [XLM], then scan again.",
                        13., palette.caution,
                    ))
                    .child(palette.link("setup-steam-xl-guide", "XIVLauncher Steam setup ↗", XL_GUIDE));
                }
                if wizard.engine() == Engine::Integrated && !entry.integrated {
                    if wizard.draft.uses_custom_steam()
                        || !detected.native.available
                        || detected.uses_flatpak(wizard.draft.steam_client)
                    {
                        route = route.child(text(
                            "Integrated Steam sign-in requires native Steam. Choose the external launcher or switch to native Steam.",
                            13., palette.caution,
                        ));
                    } else {
                        route = route.child(self.setup_companion(wizard, detected, palette, cx));
                    }
                }
            }
        }
        route
    }

    fn setup_windows_route(
        &self,
        wizard: &Wizard,
        detected: &Detection,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        match wizard.engine() {
            Engine::Official => self.setup_wine(wizard, detected, palette, cx),
            Engine::External => palette.card()
                .child(serif("XIVLauncher.Core setup", 22., palette.ink))
                .child(text(
                    detected.xivlauncher.unwrap_or("XIVLauncher.Core was not found."),
                    14., if detected.xivlauncher.is_some() { palette.online } else { palette.caution },
                ))
                .child(text(
                    "Install XIVLauncher from your software center or Flathub. Open it once to choose your game folder, Wine setup, and matching standalone full-game or trial account.",
                    13., palette.muted,
                ))
                .when(detected.xivlauncher.is_none(), |card| {
                    card.child(palette.link("setup-xiv-flathub", "XIVLauncher on Flathub ↗", XIV_FLATHUB))
                })
                .when(detected.xivlauncher.is_some() && !self.busy, |card| {
                    card.child(self.open_xiv_setup(false, palette, cx))
                }),
            Engine::Integrated => palette.card()
                .child(serif("Integrated sign-in setup", 22., palette.ink))
                .child(text(
                    "Configure the game folder and Wine in XIVLauncher.Core first. If XIVLauncher auto-login is enabled, select the matching account there.",
                    13., palette.muted,
                ))
                .child(text(
                    "Install aria2 and libsecret from your software center if needed. Saved accounts use your desktop’s Secret Service keyring.",
                    13., palette.muted,
                ))
                .when(detected.companion, |card| card.child(text("Aethergate companion executable found", 13., palette.online)))
                .when(detected.companion && !self.busy, |card| card.child(self.open_xiv_setup(true, palette, cx)))
                .when(!detected.companion, |card| card.child(self.setup_companion(wizard, detected, palette, cx))),
        }
    }

    fn open_xiv_setup(&self, patched: bool, palette: &Palette, cx: &mut Context<Self>) -> Div {
        div().flex().child(
            palette
                .button("wizard-open-xiv", "Open XIVLauncher.Core")
                .on_click(cx.listener(move |s, _, _, cx| {
                    let draft = s.wizard.as_ref().unwrap().draft.clone();
                    if patched {
                        s.launch_planned(
                            "XIVLauncher.Core",
                            None,
                            move || integrated::companion(&draft.companion_command),
                            cx,
                        );
                    } else {
                        s.launch_config(draft, LaunchMode::Native, cx);
                    }
                })),
        )
    }

    fn setup_wine(
        &self,
        wizard: &Wizard,
        detected: &Detection,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let mut route = palette.card().child(serif("Wine setup", 22., palette.ink));
        if !detected.wine {
            route = route.child(text(
                "Install Wine from your Linux software center or follow WineHQ’s instructions for your distribution. Scan again when installed.",
                13., palette.caution,
            ))
            .child(palette.link("setup-wine-download", "Wine installation instructions ↗", WINE_DOWNLOAD));
        }
        let boot = detected.wine_boot.as_deref();
        route = route
            .child(self.setup_path(
                Field::Prefix,
                "Wine prefix",
                wizard.draft.wine_prefix.as_deref(),
                "Default Wine prefix ($WINEPREFIX or ~/.wine)",
                palette,
                cx,
            ))
            .child(self.setup_path(
                Field::Boot,
                "FFXIV boot executable",
                boot,
                "No boot executable found in the selected prefix",
                palette,
                cx,
            ));
        if !detected.wine_installations.is_empty() {
            route =
                route
                    .child(palette.cap("DETECTED WINE INSTALLATIONS"))
                    .children(detected.wine_installations.iter().enumerate().map(
                        |(index, found)| {
                            let prefix = found.prefix.clone();
                            let boot_path = found.boot.clone();
                            let selected = boot == Some(&found.boot);
                            div()
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .gap_2()
                                .child(div().flex_1().min_w(px(220.)).child(text(
                                    format!(
                                        "{} · {}",
                                        if found.game {
                                            "Game files"
                                        } else {
                                            "Boot executable"
                                        },
                                        found.prefix.display()
                                    ),
                                    13.,
                                    palette.muted,
                                )))
                                .when(!selected, |row| {
                                    row.child(
                                        palette
                                            .button(
                                                ("choose-wine-install", index),
                                                "Use this prefix",
                                            )
                                            .on_click(cx.listener(move |s, _, _, cx| {
                                                let wizard = s.wizard.as_mut().unwrap();
                                                wizard.draft.wine_prefix = Some(prefix.clone());
                                                wizard.draft.official_launcher =
                                                    Some(boot_path.clone());
                                                s.scan_setup(cx);
                                            })),
                                    )
                                })
                        },
                    ));
        }
        if boot.is_none() {
            route = route.child(text(
                "Download and select the Square Enix installer for your account. FFXIV installs into the Wine prefix shown above.",
                13., palette.muted,
            ))
            .child(palette.link(
                "setup-ffxiv-download",
                if wizard.trial() { "Square Enix Free Trial download ↗" } else { "Square Enix installer download ↗" },
                if wizard.trial() { TRIAL_DOWNLOAD } else { DOWNLOAD },
            ))
            .child(self.setup_path(Field::Setup, "FFXIV installer", wizard.draft.official_installer.as_deref(),
                "Select the downloaded ffxivsetup executable", palette, cx))
            .when(detected.installer_ready && !self.busy, |card| {
                card.child(div().flex().child(palette.button("wizard-run-setup", "Run FFXIV installer").on_click(
                    cx.listener(|s, _, _, cx| {
                        let draft = s.wizard.as_ref().unwrap().draft.clone();
                        s.launch_config(draft, LaunchMode::Installer, cx);
                    }),
                )))
            });
        }
        route
    }

    fn setup_path(
        &self,
        field: Field,
        name: &'static str,
        path: Option<&Path>,
        placeholder: &'static str,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .child(
                div()
                    .flex_1()
                    .min_w(px(220.))
                    .child(text(name, 14., palette.ink))
                    .child(text(
                        path.map_or_else(|| placeholder.to_owned(), |p| p.display().to_string()),
                        13.,
                        palette.muted,
                    )),
            )
            .child(
                palette
                    .button(("wizard-path", field as usize), "Browse…")
                    .on_click(cx.listener(move |s, _, _, cx| s.setup_pick(Some(field), cx))),
            )
    }

    fn setup_companion(
        &self,
        wizard: &Wizard,
        detected: &Detection,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let detail = div().flex().flex_col().gap_2();
        let Some(target) = wizard.companion_target(detected) else {
            return detail.child(text(
                "Install native XLCore [XLM] 0.4.0 with pre-launch hook support, then scan again to install the Aethergate bridge.",
                13., palette.caution,
            ))
            .child(palette.link("setup-xlm-hook-guide", "Aethergate Steam companion guide ↗", COMPANION_GUIDE));
        };
        if !cfg!(target_arch = "x86_64") {
            return detail.child(text(
                "The supported companion build requires x86-64 Linux.",
                13.,
                palette.caution,
            ));
        }
        let have_steam_companion =
            matches!(target, companion::Target::Steam(_)) && wizard.steam_entry(detected).companion;
        let source = if have_steam_companion {
            None
        } else {
            wizard
                .source
                .as_ref()
                .or(detected.companion_source.as_ref())
        };
        let request = companion::Request {
            target,
            source: source.cloned(),
            steam_trial: wizard.draft.steam_trial,
        };
        detail
            .child(text(
                if have_steam_companion {
                    "The XLM companion is already in place. You can add the Aethergate Steam bridge and hook."
                } else {
                    "Choose the publish folder of a compatible Aethergate companion build. Aethergate can copy it into your user data folder."
                },
                13., palette.muted,
            ))
            .when_some(source, |body, source| {
                body.child(text(source.display().to_string(), 13., palette.ink))
            })
            .child(
                div().flex().flex_wrap().gap_2()
                    .when(!have_steam_companion, |row| {
                        row.child(palette.button("choose-companion-publish", "Choose publish folder…").on_click(
                            cx.listener(|s, _, _, cx| s.setup_pick(None, cx)),
                        ))
                    })
                    .when(have_steam_companion || source.is_some(), |row| {
                        row.child(palette.button("prepare-companion-install", "Review component install…").on_click(
                            cx.listener(move |s, _, _, cx| {
                                s.wizard.as_mut().unwrap().approval = Some(request.clone());
                                cx.notify();
                            }),
                        ))
                    }),
            )
            .child(div().flex().child(palette.link("setup-build-companion", "Companion build and requirements ↗", COMPANION_GUIDE)))
    }

    fn setup_approval(&self, approval: &companion::Request, palette: &Palette) -> Div {
        let data = companion::data_directory();
        div().w_full().flex().flex_col().gap_3()
            .child(serif("Install companion components?", 24., palette.ink))
            .when_some(approval.source.as_ref(), |card, source| {
                card.child(text(format!("Publish folder · {}", source.display()), 13., palette.ink))
                    .child(text(
                        match &data {
                            Ok(path) => format!("A private copy will be installed under {}.", path.display()),
                            Err(error) => error.clone(),
                        },
                        13., palette.muted,
                    ))
            })
            .when_some(match &approval.target {
                companion::Target::Steam(path) => Some(path),
                companion::Target::Standalone => None,
            }, |card, xlm| {
                card.child(text(
                    format!("The Aethergate bridge and pre-launch hook will be placed under {}. Choose XLCore [XLM] for the entry in Steam.", xlm.display()),
                    13., palette.muted,
                ))
            })
            .child(text("Aethergate runs the selected companion to check compatibility before enabling it. The install uses your Linux user folders and needs no administrator approval.", 13., palette.muted))
    }

    fn setup_detection(
        &self,
        wizard: &Wizard,
        detected: &Detection,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let runtime = [
            ("Native Steam", detected.native.available),
            ("Flatpak Steam", detected.flatpak.available),
            ("Wine", detected.wine),
            ("Proton", detected.native.proton || detected.flatpak.proton),
            (
                "XIVLauncher.Core",
                detected.xivlauncher.is_some()
                    || detected
                        .native
                        .entries
                        .iter()
                        .chain(&detected.flatpak.entries)
                        .any(|entry| entry.xlm.is_some()),
            ),
            (
                "Aethergate companion",
                detected.companion || detected.native.entries.iter().any(|entry| entry.companion),
            ),
        ];
        let installs = [
            ("Native Steam", &detected.native),
            ("Flatpak Steam", &detected.flatpak),
        ]
        .into_iter()
        .flat_map(|(client, setup)| {
            setup
                .entries
                .iter()
                .zip(["Full Game", "Free Trial"])
                .filter(|(entry, _)| !entry.games.is_empty())
                .map(move |(entry, license)| {
                    format!(
                        "{client} · {license} · {} {}",
                        entry.games.len(),
                        if entry.games.len() == 1 {
                            "installation"
                        } else {
                            "installations"
                        }
                    )
                })
        });
        let ready = wizard.ready(detected);
        let recommended = detected.recommend_engine(&wizard.draft);
        palette
            .card()
            .child(serif("Detected software", 22., palette.ink))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_3()
                    .children(runtime.map(|(name, found)| {
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .child(palette.dot(if found { palette.online } else { palette.rule }))
                            .child(text(
                                format!("{name} · {}", if found { "Found" } else { "Not found" }),
                                12.,
                                palette.muted,
                            ))
                    })),
            )
            .children(installs.map(|install| text(install, 13., palette.muted)))
            .when(!detected.wine_installations.is_empty(), |card| {
                card.child(text(
                    format!(
                        "Wine · {} detected FFXIV {}",
                        detected.wine_installations.len(),
                        if detected.wine_installations.len() == 1 {
                            "prefix"
                        } else {
                            "prefixes"
                        }
                    ),
                    13.,
                    palette.muted,
                ))
            })
            .when(
                wizard.draft.edition == Edition::Steam && wizard.engine() == Engine::Integrated,
                |card| {
                    let bridge = wizard.steam_entry(detected).bridge;
                    card.child(text(
                        if bridge {
                            "Aethergate Steam bridge and hook found"
                        } else {
                            "Aethergate Steam bridge or hook missing"
                        },
                        13.,
                        if bridge {
                            palette.online
                        } else {
                            palette.muted
                        },
                    ))
                },
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        palette
                            .button("setup-rescan", "Scan again")
                            .on_click(cx.listener(|s, _, _, cx| s.scan_setup(cx))),
                    )
                    .when(wizard.engine() != recommended || !ready, |row| {
                        row.child(
                            palette
                                .button("setup-use-recommendation", "Use recommended settings")
                                .on_click(cx.listener(|s, _, _, cx| {
                                    s.wizard.as_mut().unwrap().recommend();
                                    s.scan_setup(cx);
                                })),
                        )
                    }),
            )
    }

    fn setup_review(&self, wizard: &Wizard, palette: &Palette) -> Div {
        let edition = match wizard.draft.edition {
            Edition::Steam => "Steam",
            Edition::Windows => "Standalone Square Enix",
        };
        let client = match wizard.draft.steam_client {
            SteamClient::Auto if wizard.draft.uses_custom_steam() => "Configured Steam runner",
            SteamClient::Auto => "Automatic Steam selection",
            SteamClient::Native => "Native Steam",
            SteamClient::Flatpak => "Flatpak Steam",
        };
        let ready = wizard
            .detection
            .as_ref()
            .is_some_and(|detected| wizard.ready(detected));
        palette.card()
            .child(text(
                format!("{edition} · {}", if wizard.trial() { "Free trial" } else { "Full game" }),
                17., palette.ink,
            ))
            .child(text(wizard.engine().label(), 15., palette.ink))
            .when(wizard.draft.edition == Edition::Steam, |card| {
                card.child(text(format!("{client} · library entry {}", wizard.draft.steam_app_id()), 14., palette.muted))
            })
            .when(wizard.draft.edition == Edition::Windows && wizard.engine() == Engine::Official, |card| {
                card.child(text(
                    wizard.draft.wine_prefix.as_ref().map_or_else(
                        || "Default Wine prefix ($WINEPREFIX or ~/.wine)".into(),
                        |prefix| format!("Wine prefix · {}", prefix.display()),
                    ),
                    13., palette.muted,
                ))
                .when_some(wizard.detection.as_ref().and_then(|detected| detected.wine_boot.as_ref()), |card, boot| {
                    card.child(text(format!("Game launcher · {}", boot.display()), 13., palette.muted))
                })
                .when_some(wizard.draft.official_installer.as_ref(), |card, installer| {
                    card.child(text(format!("Game installer · {}", installer.display()), 13., palette.muted))
                })
            })
            .when(wizard.draft.edition == Edition::Windows && wizard.engine() == Engine::Integrated, |card| {
                card.child(text(format!("Companion · {}", wizard.draft.companion_command.display()), 13., palette.muted))
            })
            .child(palette.line())
            .child(text(
                if ready {
                    "The required launcher components were detected. The game may still need installation or patches."
                } else {
                    "Some setup is still needed. You can save these choices and finish later, or go back for installation instructions."
                },
                13., if ready { palette.online } else { palette.caution },
            ))
            .when(wizard.original.is_some(), |card| {
                card.child(text("Your other Aethergate preferences stay in place.", 13., palette.muted))
            })
    }
}
