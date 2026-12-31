//! Keep one foreground consumer for edits and their GPUI follow-up actions.
//! Only the shared core reads, checks or publishes the file.
use super::*;
use std::sync::atomic::{AtomicBool, Ordering};

/// GPUI runs once per process. `main` starts over in the other interface when the
/// window closes with this set.
static SWITCHING: AtomicBool = AtomicBool::new(false);

pub(super) fn switching() -> bool {
    SWITCHING.load(Ordering::Relaxed)
}

type AfterSave = Box<dyn FnOnce(&mut Launcher, &mut Context<Launcher>)>;

struct Edit {
    change: Box<dyn FnOnce(&mut LauncherConfig)>,
    artwork: Option<Arc<RenderImage>>,
    after: AfterSave,
}

pub(super) struct Settings {
    edits: async_channel::Sender<Edit>,
    has_config: bool,
    pending: usize,
    pub(super) closing: bool,
    reopening: bool,
}

impl Settings {
    pub fn new(has_config: bool, window: &Window, cx: &mut Context<Launcher>) -> Self {
        let view = cx.weak_entity();
        window.on_window_should_close(cx, move |_, cx| {
            SWITCHING.store(false, Ordering::Relaxed);
            view.update(cx, |view, _| view.settings.request_close())
                .unwrap_or(true)
        });
        let (edits, receiver) = async_channel::unbounded::<Edit>();
        cx.spawn(async move |view, cx| {
            while let Ok(edit) = receiver.recv().await {
                // Take the snapshot at the head of the queue, never at click time.
                let Ok(original) =
                    view.read_with(cx, |s, _| s.settings.has_config.then(|| s.cfg.clone()))
                else {
                    break;
                };
                let mut next = original.clone().unwrap_or_default();
                (edit.change)(&mut next);
                let result = setup::save(original, next).await;
                if view
                    .update(cx, |s, cx| {
                        s.finish_write(result.is_ok(), cx);
                        match result {
                            Ok(next) => {
                                s.apply_saved_cfg(next, edit.artwork, cx);
                                (edit.after)(s, cx);
                            }
                            Err(e) => s.status(format!("Settings not saved: {e}"), true, cx),
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        Self {
            edits,
            has_config,
            pending: 0,
            closing: false,
            reopening: false,
        }
    }

    pub fn writing(&self) -> bool {
        self.pending != 0
    }

    pub fn busy(&self) -> bool {
        self.writing() || self.reopening
    }

    pub fn request_close(&mut self) -> bool {
        self.closing = self.writing();
        !self.closing
    }
}

impl Launcher {
    pub(super) fn set_cfg(
        &mut self,
        change: impl FnOnce(&mut LauncherConfig) + 'static,
        cx: &mut Context<Self>,
    ) {
        self.set_cfg_then(change, None, |_, _| {}, cx);
    }

    pub(super) fn set_cfg_then(
        &mut self,
        change: impl FnOnce(&mut LauncherConfig) + 'static,
        artwork: Option<Arc<RenderImage>>,
        after: impl FnOnce(&mut Self, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        if self.sign_in.is_some()
            || self.launch.session() == Session::StartingLauncher
            || self.wizard.is_some()
            || self.settings.reopening
        {
            return;
        }
        let edit = Edit {
            change: Box::new(change),
            artwork,
            after: Box::new(after),
        };
        if self.settings.edits.try_send(edit).is_ok() {
            self.begin_write(cx);
        } else {
            self.status("Settings not saved: settings worker stopped.", true, cx);
        }
    }

    pub(super) fn can_switch_interface(&self) -> bool {
        !self.launch.blocks_play() && !self.updates.in_progress()
    }

    pub(super) fn choose_interface(&mut self, interface: Interface, cx: &mut Context<Self>) {
        if !self.can_switch_interface() {
            return;
        }
        self.set_cfg_then(
            move |cfg| cfg.interface = interface,
            None,
            move |s, cx| {
                if interface == Interface::Qt {
                    SWITCHING.store(true, Ordering::Relaxed);
                    if s.settings.request_close() {
                        cx.quit();
                    }
                }
            },
            cx,
        );
    }

    /// The window stays open until `finish_write`, for settings and whatever else must
    /// not end halfway.
    pub(super) fn begin_write(&mut self, cx: &mut Context<Self>) {
        self.settings.pending += 1;
        cx.notify();
    }

    pub(super) fn finish_write(&mut self, success: bool, cx: &mut Context<Self>) {
        self.settings.pending -= 1;
        if !success {
            self.settings.closing = false;
            SWITCHING.store(false, Ordering::Relaxed);
        }
        if !self.settings.writing() {
            self.saving_size = None;
            if self.settings.closing {
                cx.quit();
            }
        }
        cx.notify();
    }

    pub(super) fn reopen_setup(&mut self, cx: &mut Context<Self>) {
        if self.launch.busy()
            || self.updates.installing()
            || self.wizard.is_some()
            || self.settings.busy()
        {
            return;
        }
        self.settings.reopening = true;
        cx.notify();
        let job = unblock(LauncherConfig::try_load_existing);
        cx.spawn(async move |view, cx| {
            let result = job.await;
            let _ = view.update(cx, |s, cx| {
                s.settings.reopening = false;
                match result {
                    Ok(original) => s.start_setup(original, cx),
                    Err(error) => s.status(error, true, cx),
                }
            });
        })
        .detach();
    }

    pub(super) fn remember_skip(&mut self, cx: &mut Context<Self>) {
        self.begin_write(cx);
        let job = unblock(setup::remember_skip);
        cx.spawn(async move |view, cx| {
            let result = job.await;
            let _ = view.update(cx, |s, cx| {
                s.finish_write(result.is_ok(), cx);
                if let Err(error) = result {
                    s.status(
                        format!("Could not remember that setup was skipped. {error}"),
                        true,
                        cx,
                    );
                }
            });
        })
        .detach();
    }

    pub(super) fn apply_saved_cfg(
        &mut self,
        next: LauncherConfig,
        imported_artwork: Option<Arc<RenderImage>>,
        cx: &mut Context<Self>,
    ) {
        let route_changed = next.route_changed(&self.cfg);
        if self.layout_draft.is_none()
            && (next.theme != self.cfg.theme
                || next.artwork != self.cfg.artwork
                || next.rotate_artwork != self.cfg.rotate_artwork
                || next.custom_artwork != self.cfg.custom_artwork
                || imported_artwork.is_some())
        {
            self.backdrop.update(cx, |scene, cx| {
                scene.configure(&next, imported_artwork, cx);
            });
        }
        let pinned_world_changed = self.cfg.pinned_world != next.pinned_world;
        if next.uses_integrated_sign_in() != self.cfg.uses_integrated_sign_in() {
            self.menu = None; // It was opened with other items.
        }
        self.cfg = next;
        self.settings.has_config = true;
        if pinned_world_changed && !route_changed {
            // The selected row is the confirmation. Leave launch errors and
            // their external fallback action available while browsing Worlds.
            cx.notify();
            return;
        }
        self.launch.settings_saved(route_changed);
        if route_changed {
            self.dismiss_sign_out(cx);
            self.refresh_installation(cx);
        }
        self.status("Settings saved.", false, cx);
    }
}
