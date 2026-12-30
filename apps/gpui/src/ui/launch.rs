use super::header::{Bare, icon};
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
                        .child(self.selector(factor, p, cx)),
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
                    .on_click(cx.listener(move |s, _, _, cx| s.open_tool(page, cx))),
            );
        }
        panel.child(actions)
    }

    /// Open Manage Game or Game Settings. Integrity Check has no page of its
    /// own: it runs on Manage Game.
    fn open_tool(&mut self, page: Option<Page>, cx: &mut Context<Self>) {
        self.navigate(page.unwrap_or(Page::Manage), cx);
        if page.is_none() {
            self.check_integrity(None, cx);
        }
    }

    /// Home's launch block: notices, version picker, Play and three links. The
    /// picker is bare in the wide arrangement and backed in the tall one, where
    /// it covers brighter artwork. Signing in or out replaces all but the errors.
    pub(super) fn home_launch(
        &self,
        s: f32,
        wide: bool,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let prompt = self
            .sign_in
            .as_ref()
            .and_then(|state| state.prompt.as_ref());
        let form = prompt.is_some() || self.sign_out.is_some();
        // Notices and the forms don't grow with the window. In return a
        // smaller interface only shrinks them once Home is below its own size.
        let small = (zoom::zoom() * s).min(1.);
        let corner = px(8. * s);
        let notices = zoom::at(small, || {
            div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .when(!form, |notices| {
                    notices
                        .children(self.primary_preview(p, cx))
                        .children(self.world_badge(p, cx))
                        .children(self.home_status(p, cx))
                })
                .when(self.alert, |notices| {
                    notices.child(
                        self.launch_error(true, p, cx)
                            .rounded(corner)
                            .overflow_hidden(),
                    )
                })
        });
        let block = div().flex().flex_col().justify_end().child(notices);
        if form {
            return block.child(zoom::at(small, || {
                div()
                    .mt(px(8.))
                    .w_full()
                    .max_w(px(352.))
                    .ml_auto()
                    .p_4()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .rounded(corner)
                    .bg(p.plate())
                    .text_size(px(14.))
                    .children(prompt.map(|prompt| self.sign_in_prompt(prompt, true, p, cx)))
                    .children(
                        self.sign_out
                            .map(|step| self.sign_out_prompt(step, true, p, cx)),
                    )
                    .children(self.cancel_button(p, cx))
            }));
        }
        let ready = !self.play_blocked();
        let plate = (!wide).then(|| p.plate());
        block
            .child(
                self.bare_selector(
                    Menu::Game,
                    Bare {
                        scale: s,
                        height: s * if wide { 30. } else { 44. },
                        color: p.ink,
                        plate,
                        above: wide,
                    },
                    p,
                    cx,
                )
                .mt(px(8.)),
            )
            .child(
                self.play_button(s, p, cx)
                    .flex_none()
                    .mt(px(s * if wide { 8. } else { 6. }))
                    .h(px(88. * s))
                    .rounded(px(8. * s))
                    .text_size(px(18. * s))
                    .when(ready, |play| {
                        play.bg(rgb(p.play))
                            .border_color(rgb(p.play_edge))
                            .text_size(px(34. * s))
                            .pt(px(3. * s))
                            .font_weight(FontWeight::BOLD)
                    }),
            )
            .child(self.home_tools(s, wide, p, cx))
    }

    fn home_tools(&self, s: f32, wide: bool, p: &Palette, cx: &mut Context<Self>) -> Div {
        let plated = p.is_light() && !wide;
        let row = div()
            .flex_none()
            .h(px(s * if wide { 44. } else { 46. }))
            // Line the text up with Play. Controls carry a border of 1.
            .mx(px(-1.))
            .flex()
            .items_center()
            .justify_between();
        // Settings are read-only during integrated sign-in. Hold the row's
        // place so Play doesn't move.
        if self.sign_in.is_some() {
            return row;
        }
        row.children(
            [
                ("Manage Game", Some(Page::Manage)),
                ("Integrity Check", None),
                ("Game Settings", Some(Page::GameSettings)),
            ]
            .map(|(label, page)| {
                p.text_link(label, label, 13. * s, mix(p.ink, p.muted, 0.4))
                    .h(px(28. * s))
                    .flex()
                    .items_center()
                    .on_click(cx.listener(move |s, _, _, cx| s.open_tool(page, cx)))
            }),
        )
        .when(plated, |row| {
            row.mt(px(6. * s))
                .h(px(40. * s))
                .px(px(8. * s))
                .rounded(px(8. * s))
                .bg(p.plate())
        })
    }

    /// Launch progress, and whatever needs attention before Play. The mockups
    /// show nothing here, which is how it looks once the game is ready.
    fn home_status(&self, p: &Palette, cx: &mut Context<Self>) -> Option<Div> {
        let active = self.launch.busy()
            || self.sign_in.is_some()
            || !matches!(self.launch.session(), Session::Ready | Session::Detecting);
        let files = self
            .steam_files()
            .filter(|files| *files != SteamFiles::Found);
        // The official Windows launcher still has to be installed or patched.
        let missing = self.installation.as_ref().filter(|game| {
            !active
                && !self.cfg.native_backend
                && self.cfg.edition == Edition::Windows
                && game.root.is_none()
        });
        let message = (!active
            && !self.alert
            && !self.message.is_empty()
            && self.message != "Settings saved.")
            .then(|| self.message.clone());
        if !active && files.is_none() && missing.is_none() && message.is_none() {
            return None;
        }
        Some(
            div()
                .px_3()
                .py_2()
                .flex()
                .flex_col()
                .gap_1()
                .rounded(px(8.))
                .bg(p.plate())
                .when(active, |status| status.child(self.launch_status(p, cx)))
                .when_some(files, |status, files| {
                    status.child(self.steam_hint(files, p, cx))
                })
                .when_some(missing, |status, game| {
                    status.child(text(game.state, 13., p.caution))
                })
                .when_some(message, |status, message| {
                    status.child(text(message, 13., p.ink))
                })
                .children(self.cancel_button(p, cx).map(|cancel| cancel.mt_1())),
        )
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
                    .child(serif("Manage Game", 26., p.ink))
                    .child(div().flex_1())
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
