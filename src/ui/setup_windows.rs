//! The Windows wizard selects a native launcher. Custom paths and the installer
//! are shared with Game Settings, so setup never writes unreviewed changes.
use super::*;

pub(crate) struct Wizard {
    original: Option<LauncherConfig>,
    draft: LauncherConfig,
    return_to: Page,
    scan: Option<Task<()>>,
    detected: Option<Result<PathBuf, String>>,
    saving: bool,
    error: Option<String>,
}

impl Launcher {
    pub(crate) fn start_setup(&mut self, original: Option<LauncherConfig>, cx: &mut Context<Self>) {
        self.wizard = Some(Wizard {
            draft: original.clone().unwrap_or_default(),
            original,
            return_to: self.page,
            scan: None,
            detected: None,
            saving: false,
            error: None,
        });
        self.scan_setup(cx);
    }

    pub(super) fn reopen_setup(&mut self, cx: &mut Context<Self>) {
        if self.busy || self.wizard.is_some() {
            return;
        }
        match LauncherConfig::try_load_existing() {
            Ok(original) => self.start_setup(original, cx),
            Err(error) => self.status(error, true, cx),
        }
    }

    pub(super) fn dismiss_setup(&mut self, cx: &mut Context<Self>) {
        if self.wizard.as_ref().is_some_and(|w| w.saving) {
            return;
        }
        let Some(wizard) = self.wizard.take() else {
            return;
        };
        self.navigate(wizard.return_to, cx);
        if wizard.original.is_none()
            && let Err(error) = crate::setup::remember_skip()
        {
            self.status(
                format!("Could not remember that setup was skipped. {error}"),
                true,
                cx,
            );
        }
    }

    pub(crate) fn scan_setup(&mut self, cx: &mut Context<Self>) {
        let Some(wizard) = &mut self.wizard else {
            return;
        };
        wizard.detected = None;
        let draft = wizard.draft.clone();
        let scan = cx.background_spawn(async move {
            build_command(&draft, play_mode(&draft)).map(|plan| plan.program)
        });
        wizard.scan = Some(cx.spawn(async move |view, cx| {
            let result = scan.await;
            let _ = view.update(cx, |s, cx| {
                if let Some(wizard) = &mut s.wizard {
                    wizard.detected = Some(result);
                    cx.notify();
                }
            });
        }));
        cx.notify();
    }

    fn save_setup(&mut self, cx: &mut Context<Self>) {
        let Some(wizard) = &mut self.wizard else {
            return;
        };
        if wizard.saving || wizard.detected.is_none() {
            return;
        }
        wizard.saving = true;
        let original = wizard.original.clone();
        let draft = wizard.draft.clone();
        let job =
            cx.background_spawn(async move { draft.save_setup(original.as_ref()).map(|()| draft) });
        cx.spawn(async move |view, cx| {
            let result = job.await;
            let _ = view.update(cx, |s, cx| match result {
                Ok(next) => {
                    let wizard = s.wizard.take().unwrap();
                    let setup_needed =
                        matches!(wizard.detected, Some(Err(_))) && next.edition == Edition::Windows;
                    s.apply_saved_cfg(next, None, cx);
                    s.navigate(
                        if setup_needed {
                            Page::GameSettings
                        } else {
                            wizard.return_to
                        },
                        cx,
                    );
                }
                Err(error) => {
                    let wizard = s.wizard.as_mut().unwrap();
                    wizard.saving = false;
                    wizard.error = Some(error.to_string());
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }

    pub(super) fn setup_wizard(
        &self,
        wizard: &Wizard,
        _: bool,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let steam = wizard.draft.edition == Edition::Steam;
        let choice = |label, active, change: fn(&mut LauncherConfig)| {
            p.pair(label, active)
                .on_click(cx.listener(move |s, _, _, cx| {
                    if let Some(wizard) = &mut s.wizard
                        && !wizard.saving
                    {
                        change(&mut wizard.draft);
                        wizard.draft.integrated_login = false;
                        s.scan_setup(cx);
                    }
                }))
        };
        let account = div()
            .flex()
            .gap_2()
            .child(choice("Steam", steam, |c| c.edition = Edition::Steam))
            .child(choice("Square Enix Windows", !steam, |c| {
                c.edition = Edition::Windows
            }));
        let route = if steam {
            div()
                .flex()
                .gap_2()
                .child(choice("Full Game", !wizard.draft.steam_trial, |c| {
                    c.steam_trial = false
                }))
                .child(choice("Free Trial", wizard.draft.steam_trial, |c| {
                    c.steam_trial = true
                }))
        } else {
            div()
                .flex()
                .gap_2()
                .child(choice("Official", !wizard.draft.native_backend, |c| {
                    c.native_backend = false
                }))
                .child(choice("XIVLauncher", wizard.draft.native_backend, |c| {
                    c.native_backend = true
                }))
        };
        let mut card = p
            .card()
            .child(p.cap("ACCOUNT EDITION"))
            .child(account)
            .child(p.cap(if steam {
                "STEAM LIBRARY ENTRY"
            } else {
                "LAUNCHER"
            }))
            .child(route)
            .child(p.line());
        card = match &wizard.detected {
            None => card.child(text("Looking for the launcher…",14.,p.muted)),
            Some(Ok(path)) => card.child(text(format!("Found {}", path.display()),14.,p.online)),
            Some(Err(error)) => card.child(text(error.clone(),14.,p.caution))
                .when(steam, |c| c.child(p.link("steam-download", "Get Steam ↗", "https://store.steampowered.com/about/")))
                .when(!steam, |c| c.child(text("Continue to Game Settings to select a custom installation or download the official installer.",14.,p.muted))),
        };
        div().size_full().flex().flex_col()
            .child(div().flex().items_center().px_5().py_3().gap_3().bg(rgb(p.surface))
                .child(self.brand(p)).child(text("Setup wizard",14.,p.muted)))
            .child(div().id("windows-setup").flex_1().min_h(px(0.)).overflow_y_scroll()
                .child(div().w_full().max_w(px(790.)).mx_auto().p_5().flex().flex_col().gap_3()
                    .child(serif("Choose your FFXIV account",30.,p.ink))
                    .child(text("Choose the edition linked to your Square Enix account. Your launcher handles sign-in and game updates.",14.,p.muted))
                    .child(card)
                    .when_some(wizard.error.clone(), |c, e| c.child(text(e,14.,p.alert)))))
            .child(div().flex().items_center().justify_end().gap_3().p_4().bg(rgb(p.surface))
                .child(p.button("setup-skip", if wizard.original.is_some() { "Cancel" } else { "Skip setup" })
                    .on_click(cx.listener(|s,_,_,cx| s.dismiss_setup(cx))))
                .child(p.primary("setup-save", if wizard.saving { "Saving…" } else if !steam && matches!(wizard.detected, Some(Err(_))) { "Save and open Game Settings" } else { "Save and finish" })
                    .px_4().on_click(cx.listener(|s,_,_,cx| s.save_setup(cx)))))
    }
}
