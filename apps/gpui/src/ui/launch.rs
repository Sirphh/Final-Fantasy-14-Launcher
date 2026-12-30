use super::header::icon;
use super::*;

pub(crate) enum Integrity {
    Checking,
    Unavailable(String),
    Checked(install::FileCheck),
}

impl Launcher {
    pub(super) fn launch_panel(
        &self,
        width: f32,
        height: f32,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let compact = height < 620.;
        let factor = (width / 295.).clamp(1., 1.22);
        let scale = if compact {
            1.1
        } else {
            (width / 218.).clamp(1.22, 1.6)
        };
        let mut panel = p
            .card()
            .p(px(if compact { 12. } else { 16. * factor }))
            .gap(px(if compact { 7. } else { 13. * factor }))
            .bg(linear_gradient(
                160.,
                linear_color_stop(rgb(p.raised), 0.),
                linear_color_stop(rgb(p.surface), 0.6),
            ));
        if let Some(state) = &self.sign_in {
            panel = match &state.prompt {
                Some(prompt) => panel.child(self.sign_in_prompt(prompt, true, p, cx)),
                None => panel.child(self.launch_status(p, cx)),
            }
            .children(self.cancel_button(p, cx));
        } else if let Some(step) = self.sign_out {
            panel = panel.child(self.sign_out_prompt(step, true, p, cx));
        } else {
            panel = panel
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            text("Game Version", 14. * factor, p.link)
                                .font_weight(FontWeight::MEDIUM),
                        )
                        .child(self.selector(Menu::Game, factor, p, cx)),
                )
                .child(
                    self.play_button(scale, p, cx)
                        .flex_none()
                        .rounded(px(8.))
                        .when(!self.play_blocked(), |b| {
                            b.mt(px(if compact { 0. } else { 6. }))
                                .text_size(px(18. * scale))
                                .border_color(rgb(p.accent))
                        }),
                )
                .when(
                    self.launch.session() != Session::Ready || self.launch.busy(),
                    |s| s.child(self.launch_status(p, cx)),
                )
                .child(self.installation_status(factor, p, cx));
        }
        panel = panel.when(self.alert, |s| s.child(self.launch_error(true, p, cx)));
        if self.sign_in.is_some() || self.sign_out.is_some() {
            return panel;
        }
        let mut actions = div()
            .flex()
            .flex_col()
            .pt_1()
            .border_t_1()
            .border_color(rgb(p.rule));
        for (label, path, page) in [
            (
                "Manage Game",
                "M21 7v12a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l3 4h8zM3 10h18",
                Some(Page::Manage),
            ),
            (
                "Integrity Check",
                "M12 2l8 3v6c0 5-4 9-8 11-4-2-8-6-8-11V5zM8 11l3 3 5-5",
                None,
            ),
            (
                "Game Settings",
                "M3 6h5m4 0h9M3 12h10m4 0h4M3 18h3m4 0h11M8 4h4v4H8zM13 10h4v4h-4zM6 16h4v4H6z",
                Some(Page::GameSettings),
            ),
        ] {
            actions = actions.child(
                p.control(label)
                    .h(px(if compact { 31. } else { 36. * factor }))
                    .px_2()
                    .flex()
                    .items_center()
                    .gap_3()
                    .hover(|s| s.bg(rgb(p.hover)))
                    .child(icon(path, 18. * factor, p.muted))
                    .child(text(label, 14. * factor, p.ink))
                    .on_click(cx.listener(move |s, _, _, cx| {
                        s.navigate(page.unwrap_or(Page::Manage), cx);
                        if page.is_none() {
                            s.check_integrity(None, cx);
                        }
                    })),
            );
        }
        panel.child(actions)
    }

    fn installation_status(&self, factor: f32, p: &Palette, cx: &mut Context<Self>) -> Div {
        let mut status = div().flex().flex_col().gap(px(3.)).px_1();
        let Some(game) = &self.installation else {
            return status.child(text("Checking installation…", 13., p.muted));
        };
        if let Some(version) = &game.version {
            status = status.child(
                text(format!("Build {version}"), 14. * factor, p.ink)
                    .line_clamp(1)
                    .text_ellipsis(),
            );
        }
        status = match self.steam_files() {
            Some(files) if files != SteamFiles::Found => {
                status.child(self.steam_hint(files, p, cx))
            }
            _ => status.child(text(game.state, 13. * factor, p.ink)),
        };
        let updates = if self.cfg.uses_integrated_sign_in() {
            "Checks for updates on sign-in"
        } else if cfg!(windows) && self.cfg.native_backend && self.cfg.edition == Edition::Windows {
            "Updates via XIVLauncher"
        } else if cfg!(unix) && self.cfg.native_backend {
            "Updates via XIVLauncher.Core"
        } else {
            "Updates via official launcher"
        };
        status.child(text(updates, 12. * factor, p.muted)).when(
            self.launch.session() == Session::Ready
                && !self.alert
                && !self.message.is_empty()
                && self.message != "Settings saved.",
            |s| s.child(text(self.message.clone(), 12., p.muted)),
        )
    }

    fn check_integrity(&mut self, folder: Option<PathBuf>, cx: &mut Context<Self>) {
        if matches!(self.integrity, Some(Integrity::Checking)) {
            return;
        }
        self.integrity = Some(Integrity::Checking);
        let revision = self.installation_revision;
        let cfg = self.cfg.clone();
        cx.spawn(async move |view, cx| {
            let result = install::check_installation(cfg, folder).await;
            let _ = view.update(cx, |s, cx| {
                if s.installation_revision == revision {
                    s.integrity = Some(match result {
                        Some(check) => Integrity::Checked(check),
                        None => Integrity::Unavailable(
                            "No installation path was detected. Choose the folder containing the game directory.".into(),
                        ),
                    });
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }

    fn choose_installation(&self, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Check installation folder".into()),
        });
        let revision = self.installation_revision;
        cx.spawn(async move |view, cx| {
            let result = paths.await;
            let _ = view.update(cx, |s, cx| {
                if revision != s.installation_revision {
                    return;
                }
                match result {
                    Ok(Ok(Some(paths))) => {
                        if let Some(path) = paths.into_iter().next() {
                            s.check_integrity(Some(path), cx);
                        }
                    }
                    Ok(Ok(None)) => {}
                    _ => {
                        s.integrity = Some(Integrity::Unavailable(
                            "Could not open the folder chooser.".into(),
                        ));
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    pub(super) fn manage_game(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let mut check = p
            .card()
            .child(serif("Integrity Check", 22., p.ink))
            .child(text(
                "Checks the executable and base archive headers plus the build marker. This read-only check cannot verify every file or repair the game.",
                13.,
                p.muted,
            ));
        match &self.integrity {
            Some(Integrity::Checking) => {
                check = check.child(text("Checking local files…", 14., p.link))
            }
            Some(Integrity::Unavailable(reason)) => {
                check = check.child(text(reason.clone(), 14., p.caution))
            }
            Some(Integrity::Checked(result)) => {
                let path = result.root.display().to_string();
                check = check.child(
                    text(path.clone(), 13., p.link)
                        .w_full()
                        .line_clamp(1)
                        .text_ellipsis()
                        .id("checked-installation")
                        .tooltip(character::hint(self.cfg.theme, path, vec![])),
                );
                for (name, valid) in &result.files {
                    let (label, color) = if *valid {
                        ("Detected", p.online)
                    } else {
                        ("Missing, unreadable or invalid", p.caution)
                    };
                    check = check.child(
                        div()
                            .flex()
                            .flex_wrap()
                            .justify_between()
                            .gap_1()
                            .child(text(*name, 13., p.ink))
                            .child(text(label, 13., color)),
                    );
                }
            }
            None => {}
        }
        if !matches!(self.integrity, Some(Integrity::Checking)) {
            check = check.child(
                div()
                    .flex()
                    .gap_2()
                    .flex_wrap()
                    .child(
                        p.button("check-files", "Check selected game")
                            .on_click(cx.listener(|s, _, _, cx| s.check_integrity(None, cx))),
                    )
                    .child(
                        p.button("choose-install", "Choose folder…")
                            .on_click(cx.listener(|s, _, _, cx| s.choose_installation(cx))),
                    ),
            );
        }
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .flex_wrap()
                    .child(serif("Manage Game", 26., p.ink).mr_auto())
                    .when(!self.launch.busy() && !self.updates.installing(), |s| {
                        s.child(
                            p.button("manage-setup", "Setup wizard")
                                .on_click(cx.listener(|s, _, _, cx| s.reopen_setup(cx))),
                        )
                    })
                    .when(self.cfg.edition == Edition::Steam, |s| {
                        s.child(
                            p.button("manage-steam", "Open Steam Library")
                                .on_click(cx.listener(|s, _, _, cx| s.open_steam(cx))),
                        )
                    })
                    .when(self.cfg.edition == Edition::Windows, |s| {
                        s.child(p.link("get-setup", "Official download ↗", DOWNLOAD))
                    }),
            )
            .child(self.installation(p, cx))
            .child(check)
    }
}
