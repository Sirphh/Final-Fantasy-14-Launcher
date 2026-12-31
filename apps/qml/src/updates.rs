use crate::Model;
use aethergate_core::update::{self, State, UpdateAction, UpdateEvent};
use serde_json::{Value, json};

impl Model {
    pub(super) fn watch_updates(&self, events: async_channel::Receiver<UpdateEvent>) {
        let sender = self.sender();
        std::thread::spawn(move || {
            while let Ok(event) = events.recv_blocking() {
                if !sender.post(move |m| {
                    m.updates.apply(event);
                    match m.updates.state() {
                        State::Failed(_) => m.record("Launcher update failed"),
                        State::Current => m.record("Launcher is up to date"),
                        State::Idle if m.updates.release().is_some() => {
                            m.record("New launcher release available")
                        }
                        #[cfg(unix)]
                        State::Ready(_) => m.record("Launcher download verified"),
                        #[cfg(unix)]
                        State::Installed(_) => m.record("Launcher update installed"),
                        _ => {}
                    }
                }) {
                    break;
                }
            }
        });
    }

    pub(super) fn update_command(&mut self, action: &str) {
        if self.wizard_open() || self.setup_busy() {
            return;
        }
        let events = match action {
            "update.check" => self.updates.start_check(),
            #[cfg(unix)]
            "update.download" if !self.blocked() => self.updates.start_download(),
            #[cfg(unix)]
            "update.install" if !self.blocked() => self.updates.start_install(),
            #[cfg(unix)]
            "update.discard" => {
                self.updates.discard();
                None
            }
            _ => None,
        };
        if let Some(events) = events {
            self.watch_updates(events);
        }
    }

    pub(super) fn update_view(&self) -> Value {
        let u = &self.updates;
        let mut view = json!({"version":update::INSTALLED_VERSION, "canCheck":u.can_check(), "waiting":u.waiting()});
        let (state, message): (&str, String) = match u.state() {
            State::Idle if self.offline => ("idle", "Updates are paused in offline mode.".into()),
            State::Idle => ("idle", String::new()),
            State::Checking => ("checking", "Checking GitHub for a stable release…".into()),
            State::Current => (
                "current",
                "You’re running the latest stable release.".into(),
            ),
            State::Failed(error) => ("error", error.clone()),
            #[cfg(unix)]
            State::Downloading(p) => {
                let reading = u.release().map(|release| p.metrics(release));
                let message = if p.bytes == 0 {
                    "Connecting to GitHub and reading SHA256SUMS…"
                } else if reading.is_some_and(|r| r.remaining_bytes == Some(0)) {
                    "Verifying the download…"
                } else {
                    "Downloading AppImage…"
                };
                view["progress"] = reading.map(crate::play::metrics).into();
                ("downloading", message.into())
            }
            #[cfg(unix)]
            State::Ready(_) => ("ready", "Download verified against SHA256SUMS.".into()),
            #[cfg(unix)]
            State::Installing => ("installing", "Replacing the AppImage…".into()),
            #[cfg(unix)]
            State::Installed(backup) => (
                "installed",
                format!(
                    "Update installed. Reopen Aethergate when you’re ready. The previous AppImage is saved at {}.",
                    backup.display()
                ),
            ),
        };
        view["state"] = json!(state);
        view["message"] = json!(message);
        let Some(r) = u.release() else { return view };
        view["release"] = json!({"version":r.version.to_string(),"notes":r.notes,"page":r.page.as_str(),"bytes":r.package.as_ref().map(|a| a.size)});
        view["action"] = match u.state() {
            State::Idle | State::Failed(_) => match r.action(u.installation()) {
                UpdateAction::Missing => {
                    json!({"info":"The matching package or SHA256SUMS isn’t available for this release yet."})
                }
                #[cfg(unix)]
                UpdateAction::DownloadAppImage => json!({"download":true}),
                #[cfg(unix)]
                UpdateAction::ManualAppImage(reason) => {
                    json!({"alert":true,"info":format!("{reason} Download the AppImage from GitHub to update manually.")})
                }
                #[cfg(unix)]
                UpdateAction::PackageSource => {
                    json!({"info":"Update using your package source or choose a Linux package on GitHub."})
                }
                #[cfg(unix)]
                UpdateAction::NativePackage {
                    name,
                    verify,
                    install,
                } => {
                    json!({"info":format!("Download {name} and SHA256SUMS from GitHub into the same folder. In that folder, verify the package and run the installer if the check passes."),
                        "commands":[verify, install], "note":"Your package manager may ask for administrator approval."})
                }
                #[cfg(windows)]
                UpdateAction::Windows(asset) => {
                    json!({"url":asset.browser_download_url.as_str(),"info":format!("Verify {} against SHA256SUMS on GitHub. Close Aethergate before replacing the old executable. Your settings are stored separately.",asset.name)})
                }
            },
            #[cfg(unix)]
            State::Ready(staged) => {
                json!({"info":format!("Replace {} with the verified update and keep a backup in the same directory. Aethergate will stay open.", staged.target_path().display())})
            }
            _ => Value::Null,
        };
        view
    }
}
