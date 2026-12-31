use super::*;
use crate::update::{INSTALLED_VERSION, Release, State, UpdateAction, UpdateEvent};

impl Launcher {
    pub(crate) fn check_updates(&mut self, cx: &mut Context<Self>) {
        if let Some(events) = self.updates.start_check() {
            self.full_notes = false;
            self.watch_updates(events, cx);
        }
    }

    #[cfg(unix)]
    fn download_update(&mut self, cx: &mut Context<Self>) {
        if !self.play_blocked()
            && let Some(events) = self.updates.start_download()
        {
            self.watch_updates(events, cx);
        }
    }

    #[cfg(unix)]
    fn install_update(&mut self, cx: &mut Context<Self>) {
        if !self.play_blocked()
            && let Some(events) = self.updates.start_install()
        {
            self.begin_write(cx);
            self.watch_updates(events, cx);
        }
    }

    pub(crate) fn watch_updates(
        &self,
        events: async_channel::Receiver<UpdateEvent>,
        cx: &mut Context<Self>,
    ) {
        cx.notify();
        let installing = self.updates.installing();
        cx.spawn(async move |view, cx| {
            while let Ok(event) = events.recv().await {
                if view
                    .update(cx, |s, cx| {
                        s.updates.apply(event);
                        cx.notify();
                    })
                    .is_err()
                {
                    break;
                }
            }
            if installing {
                let _ = view.update(cx, |s, cx| {
                    let failed = matches!(s.updates.state(), State::Failed(_));
                    s.finish_write(!failed, cx);
                });
            }
        })
        .detach();
    }

    pub(super) fn update_settings(&self, palette: &Palette, cx: &mut Context<Self>) -> Div {
        let updates = &self.updates;
        let (status, color) = match updates.state() {
            State::Idle if self.offline => {
                ("Updates are paused in offline mode.".into(), palette.muted)
            }
            State::Idle => (String::new(), palette.muted),
            State::Checking => (
                "Checking GitHub for a stable release…".into(),
                palette.muted,
            ),
            State::Current => (
                "You’re running the latest stable release.".into(),
                palette.online,
            ),
            State::Failed(error) => (error.clone(), palette.alert),
            #[cfg(unix)]
            State::Downloading(progress) if progress.bytes == 0 => (
                "Connecting to GitHub and reading SHA256SUMS…".into(),
                palette.muted,
            ),
            #[cfg(unix)]
            State::Downloading(_) => ("Downloading AppImage…".into(), palette.muted),
            #[cfg(unix)]
            State::Ready(_) => (
                "Download verified against SHA256SUMS.".into(),
                palette.online,
            ),
            #[cfg(unix)]
            State::Installing => ("Replacing the AppImage…".into(), palette.muted),
            #[cfg(unix)]
            State::Installed(backup) => (
                format!(
                    "Update installed. Reopen Aethergate when you’re ready. The previous AppImage is saved at {}.",
                    backup.display()
                ),
                palette.online,
            ),
        };
        let check = updates.can_check();
        palette
            .card()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .flex_wrap()
                    .gap_2()
                    .child(serif("Aethergate updates", 22., palette.ink))
                    .child(palette.button_if(
                        check,
                        "check-aethergate",
                        "Check for Updates",
                        cx.listener(|s, _, _, cx| s.check_updates(cx)),
                    )),
            )
            .child(text(
                format!("Running version {INSTALLED_VERSION}"),
                14.,
                palette.ink,
            ))
            .child(
                palette
                    .toggle("Check on startup", self.cfg.automatic_update_checks)
                    .on_click(cx.listener(|s, _, _, cx| {
                        s.set_cfg(
                            |cfg| cfg.automatic_update_checks = !cfg.automatic_update_checks,
                            cx,
                        )
                    })),
            )
            .when(!status.is_empty(), |card| {
                card.child(text(status, 13., color))
            })
            .when_some(updates.release(), |card, release| {
                card.child(self.update_release(release, palette, cx))
            })
    }

    fn update_release(&self, release: &Release, palette: &Palette, cx: &mut Context<Self>) -> Div {
        let size = release.package.as_ref().map(|asset| asset.size);
        #[cfg(unix)]
        let installed = matches!(self.updates.state(), State::Installed(_));
        #[cfg(windows)]
        let installed = false;
        let summary = format!(
            "{} {}{}",
            if installed {
                "Installed version"
            } else {
                "Available version"
            },
            release.version,
            size.map(|bytes| format!(" · {}", download_size(bytes)))
                .unwrap_or_default(),
        );
        let mut lines = release.notes.lines();
        let preview = lines.by_ref().take(8).collect::<Vec<_>>().join("\n");
        let mut chars = preview.chars();
        let preview = chars.by_ref().take(900).collect::<String>();
        let truncated = chars.next().is_some() || lines.next().is_some();
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(palette.line())
            .child(text(summary, 15., palette.ink))
            .when(!release.notes.trim().is_empty(), |details| {
                details
                    .child(palette.cap("RELEASE NOTES"))
                    .child(text(
                        if self.full_notes {
                            release.notes.clone()
                        } else if truncated {
                            format!("{preview}…")
                        } else {
                            preview
                        },
                        13.,
                        palette.ink,
                    ))
                    .when(truncated, |notes| {
                        notes.child(
                            div().flex().child(
                                palette
                                    .button(
                                        "toggle-release-notes",
                                        if self.full_notes {
                                            "Show fewer notes"
                                        } else {
                                            "Show full release notes"
                                        },
                                    )
                                    .on_click(cx.listener(|s, _, _, cx| {
                                        s.full_notes = !s.full_notes;
                                        cx.notify();
                                    })),
                            ),
                        )
                    })
            })
            .child(self.update_actions(release, palette, cx))
            .child(div().flex().child(palette.link(
                "github-release",
                "View release on GitHub ↗",
                release.page.as_str(),
            )))
    }

    #[cfg(windows)]
    fn update_actions(&self, release: &Release, palette: &Palette, _: &mut Context<Self>) -> Div {
        let actions = div().flex().flex_col().gap_2();
        if let UpdateAction::Windows(asset) = release.action(self.updates.installation()) {
            actions.child(div().flex().child(palette.link("download-exe", "Download Windows .exe ↗", asset.browser_download_url.as_str())))
                .child(text(format!("Verify {} against SHA256SUMS on GitHub. Close Aethergate before replacing the old executable. Your settings are stored separately.",asset.name),13.,palette.muted))
        } else {
            actions.child(text(
                "The Windows executable or SHA256SUMS is unavailable for this release.",
                13.,
                palette.muted,
            ))
        }
    }

    #[cfg(unix)]
    fn update_actions(&self, release: &Release, palette: &Palette, cx: &mut Context<Self>) -> Div {
        let actions = div().flex().flex_col().gap_2();
        let blocked_by_game = || {
            text(
                "Finish the active game or launcher session before continuing.",
                13.,
                palette.muted,
            )
        };
        match self.updates.state() {
            State::Downloading(progress) => {
                let reading = progress.metrics(release);
                let percent = reading.fraction.unwrap_or_default();
                let metrics = if reading.remaining_bytes == Some(0) {
                    "Verifying the download…".into()
                } else if let (Some(speed), Some(eta)) = (reading.bytes_per_second, reading.eta_seconds) {
                    format!(
                        "{:.0}% · {}/s · {} remaining",
                        percent * 100.0,
                        download_size(speed),
                        format_remaining_time(eta),
                    )
                } else {
                    format!("{:.0}%", percent * 100.0)
                };
                actions
                    .child(div().h(px(4.)).w_full().bg(rgb(palette.rule)).child(
                        div()
                            .h_full()
                            .w(relative(percent as f32))
                            .bg(rgb(palette.primary_top)),
                    ))
                    .child(text(metrics, 13., palette.muted))
                    .child(div().flex().child(
                        palette.button("cancel-download", "Cancel download").on_click(
                            cx.listener(|s, _, _, cx| {
                                s.updates.discard();
                                cx.notify();
                            }),
                        ),
                    ))
            }
            State::Ready(staged) => actions
                .child(text(
                    format!(
                        "Replace {} with the verified update and keep a backup in the same directory. Aethergate will stay open.",
                        staged.target_path().display()
                    ),
                    13.,
                    palette.muted,
                ))
                .when(self.play_blocked(), |actions| actions.child(blocked_by_game()))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_2()
                        .when(!self.play_blocked(), |row| {
                            row.child(
                                palette.button("replace-appimage", "Replace AppImage").on_click(
                                    cx.listener(|s, _, _, cx| s.install_update(cx)),
                                ),
                            )
                        })
                        .child(
                            palette.button("discard-appimage", "Discard download").on_click(
                                cx.listener(|s, _, _, cx| {
                                    s.updates.discard();
                                    cx.notify();
                                }),
                            ),
                        ),
                ),
            State::Idle | State::Failed(_) => match release.action(self.updates.installation()) {
                UpdateAction::PackageSource => actions.child(text(
                    "Update using your package source or choose a Linux package on GitHub.",
                    13.,
                    palette.muted,
                )),
                UpdateAction::Missing => actions.child(text(
                    "The matching package or SHA256SUMS isn’t available for this release yet.",
                    13.,
                    palette.muted,
                )),
                UpdateAction::ManualAppImage(error) => actions.child(text(
                    format!("{error} Download the AppImage from GitHub to update manually."),
                    13.,
                    palette.alert,
                )),
                UpdateAction::DownloadAppImage if self.play_blocked() => actions.child(blocked_by_game()),
                UpdateAction::DownloadAppImage => actions.child(
                    div().flex().child(palette
                        .button("download-appimage", "Download AppImage")
                        .on_click(cx.listener(|s, _, _, cx| s.download_update(cx)))),
                ),
                UpdateAction::NativePackage { name, verify, install } => {
                    actions
                        .child(text(
                            format!(
                                "Download {name} and SHA256SUMS from GitHub into the same folder. In that folder, verify the package and run the installer if the check passes."
                            ),
                            13.,
                            palette.muted,
                        ))
                        .child(text(verify, 13., palette.ink))
                        .child(text(install, 13., palette.ink))
                        .child(text("Your package manager may ask for administrator approval.", 13., palette.muted))
                }
            },
            State::Checking | State::Current | State::Installing | State::Installed(_) => actions,
        }
    }
}
