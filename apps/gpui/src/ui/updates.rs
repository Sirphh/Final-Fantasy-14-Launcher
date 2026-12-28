use super::*;
use crate::update::{self, INSTALLED_VERSION, Installation, Release};

#[cfg(unix)]
use crate::update::{Package, Progress, Staged};

pub(crate) struct Updates {
    installation: Installation,
    release: Option<Release>,
    state: State,
    full_notes: bool,
}

enum State {
    Idle,
    Checking,
    Current,
    Failed(String),
    #[cfg(unix)]
    Downloading(Progress),
    #[cfg(unix)]
    Ready(Staged),
    #[cfg(unix)]
    Installing,
    #[cfg(unix)]
    Installed(PathBuf),
}

impl Updates {
    pub(crate) fn new(_cx: &App) -> Self {
        let installation = Installation::detect();
        #[cfg(unix)]
        if let Installation::AppImage(Ok(target)) = &installation {
            let path = target.path.clone();
            _cx.background_executor()
                .spawn(async move { update::desktop::repair(&path) })
                .detach();
        }
        Self {
            installation,
            release: None,
            state: State::Idle,
            full_notes: false,
        }
    }

    pub(crate) fn installation(&self) -> &Installation {
        &self.installation
    }

    #[cfg(windows)]
    pub(crate) fn installing(&self) -> bool {
        false
    }

    #[cfg(windows)]
    pub(crate) fn in_progress(&self) -> bool {
        false
    }

    #[cfg(unix)]
    pub(crate) fn installing(&self) -> bool {
        matches!(self.state, State::Installing)
    }

    #[cfg(unix)]
    pub(crate) fn in_progress(&self) -> bool {
        matches!(
            self.state,
            State::Downloading(_) | State::Ready(_) | State::Installing
        )
    }

    fn can_check(&self) -> bool {
        matches!(self.state, State::Idle | State::Current | State::Failed(_))
    }
}

impl Launcher {
    pub(crate) fn check_updates(&mut self, cx: &mut Context<Self>) {
        if self.offline || !self.updates.can_check() {
            return;
        }
        let package = self.updates.installation.package();
        self.updates.release = None;
        self.updates.full_notes = false;
        self.updates.state = State::Checking;
        cx.notify();
        let job = cx
            .background_executor()
            .spawn(async move { update::check(package) });
        cx.spawn(async move |view, cx| {
            let result = job.await;
            let _ = view.update(cx, |s, cx| {
                s.updates.state = match result {
                    Ok(Some(release)) => {
                        s.updates.release = Some(release);
                        State::Idle
                    }
                    Ok(None) => State::Current,
                    Err(error) => State::Failed(error),
                };
                cx.notify();
            });
        })
        .detach();
    }

    #[cfg(unix)]
    fn download_update(&mut self, cx: &mut Context<Self>) {
        if self.offline || self.play_blocked() || !self.updates.can_check() {
            return;
        }
        let (Installation::AppImage(Ok(target)), Some(release)) =
            (&self.updates.installation, &self.updates.release)
        else {
            return;
        };
        if !release.downloadable() {
            return;
        }
        let (target, release) = (target.clone(), release.clone());
        self.updates.state = State::Downloading(Progress::default());
        cx.notify();
        let (progress, events) = async_channel::bounded(1);
        let job = cx.background_executor().spawn(async move {
            update::download(&release, target, |reading| {
                let _ = progress.try_send(reading);
            })
        });
        cx.spawn(async move |view, cx| {
            while let Ok(reading) = events.recv().await {
                if view
                    .update(cx, |s, cx| {
                        s.updates.state = State::Downloading(reading);
                        cx.notify();
                    })
                    .is_err()
                {
                    return;
                }
            }
            let result = job.await;
            let _ = view.update(cx, |s, cx| {
                s.updates.state = match result {
                    Ok(staged) => State::Ready(staged),
                    Err(error) => State::Failed(error),
                };
                cx.notify();
            });
        })
        .detach();
    }

    #[cfg(unix)]
    fn install_update(&mut self, cx: &mut Context<Self>) {
        if self.play_blocked() || !matches!(self.updates.state, State::Ready(_)) {
            return;
        }
        let State::Ready(staged) = std::mem::replace(&mut self.updates.state, State::Installing)
        else {
            unreachable!();
        };
        cx.notify();
        let job = cx.background_executor().spawn(async move {
            let path = staged.target_path().to_owned();
            staged.install().inspect(|_| update::desktop::repair(&path))
        });
        cx.spawn(async move |view, cx| {
            let result = job.await;
            let _ = view.update(cx, |s, cx| {
                s.updates.state = match result {
                    Ok(backup) => State::Installed(backup),
                    Err(error) => State::Failed(error),
                };
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn update_settings(&self, palette: &Palette, cx: &mut Context<Self>) -> Div {
        let updates = &self.updates;
        let (status, color) = match &updates.state {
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
        let check = !self.offline && updates.can_check();
        palette
            .card()
            .child(serif("Aethergate updates", 22., palette.ink))
            .child(text(
                format!("Running version {INSTALLED_VERSION}"),
                14.,
                palette.ink,
            ))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(
                        palette
                            .pair(
                                if self.cfg.automatic_update_checks {
                                    "Check on startup · On"
                                } else {
                                    "Check on startup · Off"
                                },
                                self.cfg.automatic_update_checks,
                            )
                            .on_click(cx.listener(|s, _, _, cx| {
                                s.set_cfg(
                                    |cfg| {
                                        cfg.automatic_update_checks = !cfg.automatic_update_checks
                                    },
                                    cx,
                                )
                            })),
                    )
                    .child(if check {
                        palette
                            .button("check-aethergate", "Check for Updates")
                            .on_click(cx.listener(|s, _, _, cx| s.check_updates(cx)))
                    } else {
                        palette
                            .button("check-aethergate-disabled", "Check for Updates")
                            .opacity(0.55)
                            .tab_stop(false)
                            .cursor_default()
                    }),
            )
            .when(!status.is_empty(), |card| {
                card.child(text(status, 13., color))
            })
            .when_some(updates.release.as_ref(), |card, release| {
                card.child(self.update_release(release, palette, cx))
            })
    }

    fn update_release(&self, release: &Release, palette: &Palette, cx: &mut Context<Self>) -> Div {
        let size = release.package.as_ref().map(|asset| asset.size);
        #[cfg(unix)]
        let installed = matches!(self.updates.state, State::Installed(_));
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
                        if self.updates.full_notes {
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
                                        if self.updates.full_notes {
                                            "Show fewer notes"
                                        } else {
                                            "Show full release notes"
                                        },
                                    )
                                    .on_click(cx.listener(|s, _, _, cx| {
                                        s.updates.full_notes = !s.updates.full_notes;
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
        if let Some(asset) = release.package.as_ref().filter(|_| release.downloadable()) {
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
        match &self.updates.state {
            State::Downloading(progress) => {
                let size = release.package.as_ref().unwrap().size;
                let percent = progress.bytes as f64 / size as f64;
                let remaining = size.saturating_sub(progress.bytes);
                let speed = progress.bytes_per_second;
                let metrics = if remaining == 0 {
                    "Verifying the download…".into()
                } else if speed > 0 {
                    let eta = remaining.div_ceil(speed);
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
                                    if matches!(s.updates.state, State::Ready(_)) {
                                        s.updates.state = State::Idle;
                                        cx.notify();
                                    }
                                }),
                            ),
                        ),
                ),
            State::Idle | State::Failed(_) => match &self.updates.installation {
                Installation::Other => actions.child(text(
                    "Update using your package source or choose a Linux package on GitHub.",
                    13.,
                    palette.muted,
                )),
                _ if !release.downloadable() => actions.child(text(
                    "The matching package or SHA256SUMS isn’t available for this release yet.",
                    13.,
                    palette.muted,
                )),
                Installation::AppImage(Err(error)) => actions.child(text(
                    format!("{error} Download the AppImage from GitHub to update manually."),
                    13.,
                    palette.alert,
                )),
                Installation::AppImage(Ok(_)) if self.play_blocked() => actions.child(blocked_by_game()),
                Installation::AppImage(Ok(_)) => actions.child(
                    div().flex().child(palette
                        .button("download-appimage", "Download AppImage")
                        .on_click(cx.listener(|s, _, _, cx| s.download_update(cx)))),
                ),
                Installation::Native(format) => {
                    let command = match format {
                        Package::Deb => "sudo apt install",
                        Package::Rpm => "sudo dnf install",
                        Package::AppImage => unreachable!(),
                    };
                    let name = &release.package.as_ref().unwrap().name;
                    actions
                        .child(text(
                            format!(
                                "Download {name} and SHA256SUMS from GitHub into the same folder. In that folder, verify the package and run the installer if the check passes."
                            ),
                            13.,
                            palette.muted,
                        ))
                        .child(text(
                            format!("awk '$2 == \"{name}\"' SHA256SUMS | sha256sum --check -"),
                            13.,
                            palette.ink,
                        ))
                        .child(text(format!("{command} './{name}'"), 13., palette.ink))
                        .child(text("Your package manager may ask for administrator approval.", 13., palette.muted))
                }
            },
            State::Checking | State::Current | State::Installing | State::Installed(_) => actions,
        }
    }
}
