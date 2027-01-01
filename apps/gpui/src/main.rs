#![cfg_attr(windows, windows_subsystem = "windows")]

mod artwork;
mod cli;
mod settings;
mod sign_in;
mod theme;
mod ui;
#[cfg(all(test, unix, feature = "ui-tests"))]
mod ui_test;
mod zoom;

use aethergate_core::integrated::Response;
#[cfg(unix)]
use aethergate_core::integrated::{self, Event};
#[cfg(unix)]
use aethergate_core::steam_sign_in;
use aethergate_core::{
    Edition, LaunchMode, LauncherConfig,
    interface::{self, Closed, Interface},
    launch::{self, External, Intent, LaunchEvent, Start},
    setup::{Engine, PathField as Field},
};
use aethergate_core::{
    bulletin, game_process, install, lodestone, report, session, setup, update, worlds,
};
// GPUI has one worker for each core and decodes pictures on them. Whatever may wait for
// the network, a disk or another program has to leave them alone.
use blocking::unblock;
use gpui::{prelude::*, *};
use session::Session;
use std::{
    cell::Cell,
    collections::HashMap,
    ffi::OsString,
    path::PathBuf,
    process::ExitCode,
    sync::Arc,
    time::{Duration, Instant},
};

const NAME: &str = "Aethergate · FINAL FANTASY XIV Launcher";
const HELP: &str = "Aethergate — unofficial launcher for FINAL FANTASY XIV\n\nUsage: ffxiv-native-launcher [OPTION]\n  (no option)      Open the native launcher\n  --offline        Open without fetching Lodestone content or Aethergate updates\n  --interface NAME Open the standard or qt interface once, whatever Settings say\n  --layout-drafts  Compare draft layouts (can be combined with --offline)\n  --launch         Start the saved play route without opening the UI\n  --version        Print version\n  --help           Show this help";
const FEATURE_INTERVAL: Duration = Duration::from_secs(9);

#[derive(Copy, Clone, PartialEq, Eq)]
enum Page {
    Home,
    News,
    Patches,
    Manage,
    GameSettings,
    Worlds,
    Character,
    Settings,
}

#[derive(Copy, Clone, PartialEq, Eq)]
enum HomeLayout {
    Current,
    PlayFirst,
    NewsDesk,
    CompactConsole,
}

/// How this window was started.
#[derive(Clone, Copy)]
struct Opening {
    offline: bool,
    layout_drafts: bool,
    /// The Qt interface is installed beside this one.
    qt: bool,
    qt_failed: bool,
}

struct Launcher {
    cfg: LauncherConfig,
    settings: settings::Settings,
    characters: ui::CharacterView,
    updates: update::Updater,
    full_notes: bool,
    wizard: Option<ui::Wizard>,
    page: Page,
    layout_draft: Option<HomeLayout>,
    menu: Option<ui::OpenMenu>,
    offline: bool,
    qt: bool,
    feed: bulletin::Feed,
    thumbnails: HashMap<String, artwork::Picture>,
    loading_thumbnails: bool,
    promotions: lodestone::Promotions<Arc<RenderImage>>,
    events: Vec<artwork::Event>,
    promotions_loading: bool,
    notes: lodestone::notes::Reader<artwork::Picture>,
    feature: usize,
    feature_revision: usize,
    feature_changed: Instant,
    feature_hovered: bool,
    feature_paused: bool,
    worlds: worlds::WorldFeed,
    world_scroll: ScrollHandle,
    pinned_anchor: ScrollAnchor,
    reveal_pin: bool,
    /// Where the interface size bar is held, from 0 to 1.
    size_drag: Option<f32>,
    /// An interface size on its way to the settings file.
    saving_size: Option<u16>,
    installation: Option<install::Installation>,
    installation_revision: usize,
    integrity: Option<ui::Integrity>,
    message: String,
    alert: bool,
    launch: launch::Controller,
    /// Whether the last frame showed how long the game has been running.
    clock_shown: Cell<bool>,
    report_copied: Option<(&'static str, Instant)>,
    sign_in: Option<SignIn>,
    sign_out: Option<SignOut>,
    emblem: Arc<Image>,
    backdrop: Entity<artwork::Backdrop>,
    artwork_pick: Option<Task<()>>,
    root_focus: FocusHandle,
}

#[cfg_attr(windows, allow(dead_code))] // Signing out requires the Unix companion.
#[derive(Clone, Copy, PartialEq, Eq)]
enum SignOut {
    Confirm,
    Working,
}

struct SignIn {
    #[cfg(unix)]
    attempt: Instant,
    prompt: Option<Prompt>,
    focus_prompt: bool,
    progress: Option<f64>,
    details: String,
}

#[cfg_attr(windows, allow(dead_code))] // Prompts require the Unix companion.
enum Prompt {
    Account {
        id: u32,
        username: Entity<sign_in::Input>,
        password: Entity<sign_in::Input>,
        use_otp: bool,
        windows_trial: Option<bool>,
        /// None if the companion cannot keep the account.
        save: Option<bool>,
    },
    Otp {
        id: u32,
        code: Entity<sign_in::Input>,
    },
}

impl Prompt {
    fn first(&self) -> &Entity<sign_in::Input> {
        match self {
            Self::Account { username, .. } => username,
            Self::Otp { code, .. } => code,
        }
    }
}

fn embedded(bytes: &[u8]) -> Arc<Image> {
    Arc::new(Image::from_bytes(ImageFormat::Png, bytes.to_vec()))
}

impl Launcher {
    fn new(
        opening: Opening,
        startup: Result<setup::Startup, String>,
        updates: update::Updater,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let Opening {
            offline,
            layout_drafts,
            qt,
            qt_failed,
        } = opening;
        let (cfg, first_run, has_config, message, alert) = match startup {
            Ok(setup::Startup {
                config,
                first_run,
                has_config,
            }) => {
                let message = if qt_failed {
                    "The Qt interface closed unexpectedly, so Aethergate opened the standard one. Start Aethergate from a terminal to see the cause."
                } else {
                    ""
                };
                (config, first_run, has_config, message.into(), qt_failed)
            }
            Err(e) => (
                LauncherConfig::default(),
                false,
                false,
                format!("Settings could not be read: {e}"),
                true,
            ),
        };
        // GPUI's Wayland backend needs an explicit xdg_toplevel title.
        window.set_window_title(NAME);
        let root_focus = cx.focus_handle();
        window.focus(&root_focus);
        let backdrop = cx.new(|cx| {
            let mut backdrop = artwork::Backdrop::default();
            if !layout_drafts {
                backdrop.configure(&cfg, None, cx);
            }
            backdrop
        });
        cx.observe(&backdrop, |_, _, cx| cx.notify()).detach();
        // Keys go nowhere once the focused control is gone, such as a prompt after Enter.
        cx.on_focus_lost(window, |s, window, _| window.focus(&s.root_focus))
            .detach();
        let world_scroll = ScrollHandle::new();
        let mut view = Self {
            cfg,
            characters: ui::CharacterView::default(),
            updates,
            settings: settings::Settings::new(has_config, window, cx),
            full_notes: false,
            wizard: None,
            page: Page::Home,
            layout_draft: layout_drafts.then_some(HomeLayout::Current),
            menu: None,
            offline,
            qt,
            feed: bulletin::Feed::default(),
            thumbnails: HashMap::new(),
            loading_thumbnails: false,
            promotions: lodestone::Promotions::default(),
            events: vec![],
            promotions_loading: false,
            notes: Default::default(),
            feature: 0,
            feature_revision: 0,
            feature_changed: Instant::now(),
            feature_hovered: false,
            feature_paused: false,
            worlds: worlds::WorldFeed::default(),
            pinned_anchor: ScrollAnchor::for_handle(world_scroll.clone()),
            world_scroll,
            reveal_pin: false,
            size_drag: None,
            saving_size: None,
            installation: None,
            installation_revision: 0,
            integrity: None,
            message,
            alert,
            launch: launch::Controller::default(),
            clock_shown: Cell::default(),
            report_copied: None,
            sign_in: None,
            sign_out: None,
            emblem: embedded(include_bytes!("../../../assets/crystal.png")),
            backdrop,
            artwork_pick: None,
            root_focus,
        };
        if first_run && !layout_drafts {
            view.start_setup(None, cx);
        }
        view.refresh_installation(cx);
        view.load_character_directory(cx);
        Self::monitor_game(window, cx);
        view.refresh_promotions(cx);
        view.refresh(cx);
        if let Some(events) = view.updates.start_automatic_check(&view.cfg) {
            view.watch_updates(events, cx);
        }
        if !offline {
            view.refresh_worlds(cx);
            Self::start_timers(cx);
        }
        view
    }

    fn monitor_game(window: &mut Window, cx: &mut Context<Self>) {
        cx.observe_in(&cx.entity(), window, |view, _, window, cx| {
            // External sign-in may overlap a separate setup or update operation.
            let can_close =
                view.wizard.is_none() && !view.settings.busy() && !view.updates.in_progress();
            match view.launch.window_action(&view.cfg, can_close) {
                Some(session::WindowAction::Close) => cx.quit(),
                Some(session::WindowAction::Minimize) => window.minimize_window(),
                Some(session::WindowAction::Restore) => window.activate_window(),
                None => {}
            }
        })
        .detach();

        let executor = cx.background_executor().clone();
        cx.spawn(async move |view, cx| {
            let mut last_scan = None;
            let mut blocked = false;
            loop {
                let Ok(snapshot) = view.read_with(cx, |view, _| view.launch.session()) else {
                    break;
                };
                if last_scan.is_none_or(|at: Instant| at.elapsed() >= snapshot.interval()) {
                    let observation = executor
                        .spawn(async move { game_process::observe(snapshot.process()) })
                        .await;
                    last_scan = Some(Instant::now());
                    if view
                        .update(cx, |view, cx| {
                            if !view.launch.observe(snapshot, observation) {
                                return;
                            }
                            let session = view.launch.session();
                            if snapshot.running() && matches!(session, Session::Exited(_)) {
                                view.sign_in = None;
                                view.refresh_installation(cx);
                            }
                            if session.running() && view.clock_shown.get()
                                || session != snapshot
                                || blocked != view.launch.blocks_play()
                            {
                                cx.notify();
                            }
                            blocked = view.launch.blocks_play();
                        })
                        .is_err()
                    {
                        break;
                    }
                } else if snapshot.running() {
                    let _ = view.update(cx, |view, cx| {
                        if view.clock_shown.get() {
                            cx.notify();
                        }
                    });
                }
                executor.timer(Duration::from_secs(1)).await;
            }
        })
        .detach();
    }

    fn refresh_promotions(&mut self, cx: &mut Context<Self>) {
        if self.promotions_loading {
            return;
        }
        self.promotions_loading = true;
        self.notes.forget_closed();
        let offline = self.offline;
        cx.notify();
        let job = unblock(move || {
            let promotions = lodestone::promotions(offline).map_art(artwork::render_image);
            let events = artwork::events(&promotions.features);
            (promotions, events)
        });
        cx.spawn(async move |view, cx| {
            let (latest, events) = job.await;
            let _ = view.update(cx, |s, cx| {
                s.promotions_loading = false;
                if let Some(old) = s.promotions.refresh(latest) {
                    artwork::release(old.into_iter().filter_map(|feature| feature.art), cx);
                    for event in std::mem::replace(&mut s.events, events) {
                        event.art.release(cx);
                    }
                    // These make room for events on Home.
                    let unused = [artwork::Bundled::Pictomancer, artwork::Bundled::Crossroads];
                    for picture in unused.into_iter().take(s.events.len()) {
                        picture.release(cx);
                    }
                    s.feature = 0;
                    s.feature_changed = Instant::now();
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn start_timers(cx: &mut Context<Self>) {
        let executor = cx.background_executor().clone();
        cx.spawn(async move |view, cx| {
            let mut displayed_minute = None;
            loop {
                executor.timer(Duration::from_secs(1)).await;
                let alive = view.update(cx, |s, cx| {
                    if (s.page == Page::News || (s.layout_draft.is_some() && s.page == Page::Home))
                        && !s.feature_hovered
                        && !s.feature_paused
                        && s.feature_changed.elapsed() >= FEATURE_INTERVAL
                        && s.promotions.features.len() > 1
                    {
                        s.change_feature(true, cx);
                    }
                    if s.page == Page::Home && s.cfg.pinned_world.is_some() {
                        let minute = s.worlds.age_minutes(Instant::now());
                        if displayed_minute != minute {
                            displayed_minute = minute;
                            cx.notify();
                        }
                    }
                    let playing = s.launch.session().running() && cx.active_window().is_none();
                    if s.worlds.refresh_due(playing) {
                        s.refresh_worlds(cx);
                    }
                });
                if alive.is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    fn change_feature(&mut self, forward: bool, cx: &mut Context<Self>) {
        let count = self.promotions.features.len();
        if count < 2 {
            return;
        }
        self.feature = if forward {
            (self.feature + 1) % count
        } else {
            (self.feature + count - 1) % count
        };
        self.feature_revision = self.feature_revision.wrapping_add(1);
        self.feature_changed = Instant::now();
        cx.notify();
    }

    fn refresh_worlds(&mut self, cx: &mut Context<Self>) {
        if !self.worlds.begin(self.offline) {
            return;
        }
        let job = unblock(lodestone::worlds);
        cx.spawn(async move |view, cx| {
            let result = job.await;
            let _ = view.update(cx, |s, cx| {
                s.worlds.finish(result, Instant::now());
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn refresh_installation(&mut self, cx: &mut Context<Self>) {
        self.installation = None;
        self.integrity = None;
        self.installation_revision = self.installation_revision.wrapping_add(1);
        let revision = self.installation_revision;
        let config = self.cfg.clone();
        let job = unblock(move || install::inspect(&config));
        cx.spawn(async move |view, cx| {
            let installation = job.await;
            let _ = view.update(cx, |s, cx| {
                if s.installation_revision == revision {
                    s.installation = Some(installation);
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        if !self.feed.begin() {
            return;
        }
        let offline = self.offline;
        self.loading_thumbnails = !offline;
        let job = unblock(move || bulletin::fetch(offline));
        cx.spawn(async move |view, cx| {
            let result = job.await;
            let fresh = view.update(cx, |s, cx| {
                let fresh = s.feed.finish(result, offline);
                s.loading_thumbnails = fresh.is_some();
                cx.notify();
                fresh
            });
            if let Ok(Some((revision, stories))) = fresh {
                let art = unblock(move || {
                    let banners = lodestone::thumbnails(&stories).into_iter();
                    banners
                        .map(|(url, banner)| (url, artwork::render_image(banner)))
                        .map(|(url, banner)| (url, artwork::Picture::new(banner)))
                        .collect()
                })
                .await;
                let _ = view.update(cx, |s, cx| {
                    if !s.feed.is_current(revision) {
                        return;
                    }
                    s.loading_thumbnails = false;
                    for (_, banner) in std::mem::replace(&mut s.thumbnails, art) {
                        banner.release(cx);
                    }
                    cx.notify();
                });
            }
        })
        .detach();
        cx.notify();
    }
    fn status(&mut self, msg: impl Into<String>, err: bool, cx: &mut Context<Self>) {
        self.message = msg.into();
        self.alert = err;
        cx.notify();
    }
    fn navigate(&mut self, page: Page, cx: &mut Context<Self>) {
        if page == Page::Character && self.sign_in.is_some() {
            return;
        }
        self.menu = None;
        self.page = page;
        self.reveal_pin = false;
        if page == Page::Worlds {
            self.world_scroll.set_offset(Point::default());
        }
        if page == Page::Character {
            self.open_character(cx);
        }
        self.feature_hovered = false;
        self.feature_changed = Instant::now();
        cx.notify();
    }
    fn pick(&mut self, field: Field, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: field != Field::Prefix,
            directories: field == Field::Prefix,
            multiple: false,
            prompt: Some(field.prompt().into()),
        });
        let picker = cx.spawn(async move |view, cx| {
            let choice = rx
                .await
                .map_err(|e| e.to_string())
                .and_then(|r| r.map_err(|e| e.to_string()))
                .map(|paths| paths.and_then(|paths| paths.into_iter().next()));
            let path = match choice {
                Ok(Some(path)) => path,
                Ok(None) => return,
                Err(e) => {
                    let _ = view.update(cx, |s, cx| {
                        s.status(format!("Couldn't open the file chooser: {e}"), true, cx);
                    });
                    return;
                }
            };
            let (path, checked) = unblock(move || {
                let checked = field
                    .validate(&path)
                    .map(|custom| custom.map(artwork::Custom::from));
                (path, checked)
            })
            .await;
            let _ = view.update(cx, |s, cx| match checked {
                Ok(custom) => {
                    s.set_cfg_then(move |cfg| field.set(cfg, Some(path)), custom, |_, _| {}, cx);
                }
                Err(err) => s.status(err, true, cx),
            });
        });
        if field == Field::Artwork {
            self.artwork_pick = Some(picker);
        } else {
            picker.detach();
        }
    }

    fn reset_field(&mut self, field: Field, cx: &mut Context<Self>) {
        if field == Field::Artwork {
            self.artwork_pick.take();
        }
        self.set_cfg(move |cfg| field.set(cfg, None), cx);
    }

    fn copy_launch_report(&mut self, id: &'static str, cx: &mut Context<Self>) {
        let report = report::LaunchReport::new(
            &self.cfg,
            self.updates.installation(),
            self.launch.session(),
            self.launch.last_stage(),
        );
        let job = unblock(move || report.collect());
        cx.spawn(async move |view, cx| {
            let text = job.await;
            let copied = (id, Instant::now());
            let _ = view.update(cx, |s, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(text));
                // Feedback must leave any launch error and fallback action intact.
                s.report_copied = Some(copied);
                cx.notify();
            });
            cx.background_executor().timer(Duration::from_secs(3)).await;
            let _ = view.update(cx, |s, cx| {
                if s.report_copied == Some(copied) {
                    s.report_copied = None;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn play(&mut self, cx: &mut Context<Self>) {
        self.request_play(Intent::Play, cx);
    }

    fn open_steam(&mut self, cx: &mut Context<Self>) {
        let cfg = self.launch.route(&self.cfg).clone();
        cx.spawn(async move |view, cx| {
            if let Err(error) = launch::open_steam(cfg).await {
                let _ = view.update(cx, |s, cx| s.status(error, true, cx));
            }
        })
        .detach();
    }

    fn play_blocked(&self) -> bool {
        self.launch.blocks_play() || self.settings.busy() || self.updates.installing()
    }

    fn request_play(&mut self, intent: Intent, cx: &mut Context<Self>) {
        if self.play_blocked() || self.wizard.is_some() {
            return;
        }
        let Some(request) = self.launch.begin(&self.cfg, intent) else {
            return;
        };
        self.sign_out = None;
        self.status("", false, cx);
        cx.spawn(async move |view, cx| {
            let prepared = request.await;
            let _ = view.update(cx, |view, cx| match view.launch.accept(prepared) {
                Start::AlreadyRunning => {
                    view.status("Already running. No new launcher started.", false, cx)
                }
                Start::Unconfirmed => {
                    view.status("Couldn’t check for a running game. Try again.", true, cx)
                }
                Start::StartingElsewhere => view.status(
                    "Another Aethergate launcher is starting the game.",
                    false,
                    cx,
                ),
                Start::External(launcher) => view.launch_planned(launcher, cx),
                #[cfg(unix)]
                Start::Integrated(events) => view.start_sign_in(events, cx),
            });
        })
        .detach();
    }

    #[cfg(unix)]
    fn start_sign_in(
        &mut self,
        events: async_channel::Receiver<Result<integrated::SignInEvent, String>>,
        cx: &mut Context<Self>,
    ) {
        if self.page == Page::Character {
            self.navigate(Page::Home, cx);
        }
        let attempt = Instant::now();
        self.sign_in = Some(SignIn {
            attempt,
            prompt: None,
            focus_prompt: false,
            progress: None,
            details: String::new(),
        });
        cx.notify();
        cx.spawn(async move |view, cx| {
            let mut failure = None;
            while let Ok(update) = events.recv().await {
                let update = match update {
                    Ok(update) => update,
                    Err(message) => {
                        failure = Some(message);
                        break;
                    }
                };
                if view
                    .update(cx, |s, cx| {
                        if s.sign_in
                            .as_ref()
                            .is_some_and(|session| session.attempt == attempt)
                        {
                            s.sign_in_event(update, cx);
                        }
                    })
                    .is_err()
                {
                    return;
                }
            }
            let _ = view.update(cx, |s, cx| {
                if s.sign_in
                    .as_ref()
                    .is_none_or(|session| session.attempt != attempt)
                {
                    return;
                }
                s.sign_in = None;
                s.launch.finish_sign_in(failure.is_some());
                if let Some(message) = failure {
                    s.status(message, true, cx);
                }
                s.refresh_installation(cx);
            });
        })
        .detach();
    }

    #[cfg(unix)]
    fn sign_in_event(&mut self, update: integrated::SignInEvent, cx: &mut Context<Self>) {
        let Some(session) = &mut self.sign_in else {
            return;
        };
        if !self.launch.companion(&update) {
            return;
        }
        let event = update.event;
        session.prompt = None;
        session.progress = None;
        session.details.clear();
        let message = match event {
            Event::Hello { .. } => return,
            Event::Status { .. } => "",
            Event::Account { id, can_save } => {
                session.prompt = Some(Prompt::Account {
                    id,
                    username: cx.new(|cx| sign_in::Input::new(false, false, cx)),
                    password: cx.new(|cx| sign_in::Input::new(true, false, cx)),
                    use_otp: false,
                    windows_trial: (self.cfg.edition == Edition::Windows)
                        .then_some(self.cfg.windows_trial),
                    save: can_save.then_some(false),
                });
                session.focus_prompt = true;
                "Sign in to Square Enix"
            }
            Event::Otp { id } => {
                session.prompt = Some(Prompt::Otp {
                    id,
                    code: cx.new(|cx| sign_in::Input::new(true, true, cx)),
                });
                session.focus_prompt = true;
                "Enter your six-digit one-time password"
            }
            Event::Patch {
                progress,
                bytes_per_second,
                remaining_bytes,
                ..
            } => {
                let patch =
                    integrated::PatchProgress::new(progress, bytes_per_second, remaining_bytes);
                session.progress = patch.fraction;
                let mut metrics = Vec::new();
                if let Some(progress) = session.progress {
                    metrics.push(format!("{:.0}%", progress * 100.0));
                }
                if let Some(remaining) = patch.remaining_bytes {
                    metrics.push(format!("{} remaining", download_size(remaining)));
                }
                if let Some(speed) = patch.bytes_per_second {
                    metrics.push(format!("{}/s", download_size(speed)));
                    if let Some(seconds) = patch.eta_seconds {
                        let eta = format_remaining_time(seconds);
                        metrics.push(format!("ETA {eta}"));
                    }
                }
                session.details = metrics.join(" · ");
                ""
            }
            Event::Error { code } => {
                self.status(code.message(), true, cx);
                return;
            }
            Event::GameStarted if update.steam_handoff_failed => {
                "Aethergate will stay open because the Steam bridge could not take over the session."
            }
            Event::GameStarted | Event::Cancelled | Event::Finished | Event::SignedOut => "",
        };
        self.status(message, false, cx);
    }

    fn submit_prompt(&mut self, cx: &mut Context<Self>) {
        let Some(session) = &mut self.sign_in else {
            return;
        };
        let response = match &session.prompt {
            Some(Prompt::Account {
                id,
                username,
                password,
                use_otp,
                windows_trial,
                save,
            }) => {
                if !Response::valid_account(username.read(cx).value(), password.read(cx).value()) {
                    self.status("Enter your Square Enix ID and password.", true, cx);
                    return;
                }
                Response::Account {
                    id: *id,
                    username: username.update(cx, |input, _| input.take()),
                    password: password.update(cx, |input, _| input.take()),
                    use_otp: *use_otp,
                    free_trial: windows_trial.unwrap_or(false),
                    save: save.unwrap_or(false),
                }
            }
            Some(Prompt::Otp { id, code }) => {
                if !Response::valid_otp(code.read(cx).value()) {
                    self.status("Enter all six digits of your one-time password.", true, cx);
                    return;
                }
                Response::Otp {
                    id: *id,
                    code: code.update(cx, |input, _| input.take()),
                }
            }
            None => return,
        };
        session.prompt = None;
        if self.launch.respond(response) {
            self.status("Continuing sign-in…", false, cx);
        } else {
            self.status("Could not resume sign-in.", true, cx);
        }
    }

    fn cancel_sign_in(&mut self, cx: &mut Context<Self>) {
        if let Some(session) = &mut self.sign_in
            && let Some(message) = self.launch.cancel()
        {
            session.prompt = None;
            self.status(message, false, cx);
        }
    }

    /// Ask before forgetting the account. The launch panel shows the question.
    fn request_sign_out(&mut self, cx: &mut Context<Self>) {
        if self.launch.blocks_play() || !self.cfg.uses_integrated_sign_in() {
            return;
        }
        if self.page == Page::Character {
            self.navigate(Page::Home, cx);
        }
        self.sign_out = Some(SignOut::Confirm);
        self.status("", false, cx);
    }

    fn dismiss_sign_out(&mut self, cx: &mut Context<Self>) {
        if self.sign_out == Some(SignOut::Confirm) {
            self.sign_out = None;
            cx.notify();
        }
    }

    #[cfg(windows)]
    fn confirm_sign_out(&mut self, _: &mut Context<Self>) {}

    #[cfg(unix)]
    fn confirm_sign_out(&mut self, cx: &mut Context<Self>) {
        if self.play_blocked() || !self.launch.begin_tool() {
            return;
        }
        self.sign_out = Some(SignOut::Working);
        self.begin_write(cx);
        let cfg = self.cfg.clone();
        let job = unblock(move || integrated::sign_out(&cfg));
        cx.spawn(async move |view, cx| {
            let result = job.await;
            let _ = view.update(cx, |s, cx| {
                s.launch.finish_tool();
                s.sign_out = None;
                let outcome = match result {
                    Ok(outcome) => outcome,
                    Err(error) => {
                        s.finish_write(false, cx);
                        return s.status(error, true, cx);
                    }
                };
                let ask = outcome.ask_for_account();
                let report = move |s: &mut Self, cx: &mut Context<Self>| {
                    s.status(outcome.message(), ask, cx)
                };
                if s.cfg.ask_for_account == ask {
                    report(s, cx);
                } else {
                    s.set_cfg_then(move |cfg| cfg.ask_for_account = ask, None, report, cx);
                }
                // The window stays if the companion still has the password.
                s.finish_write(!ask, cx);
            });
        })
        .detach();
    }

    fn launch(&mut self, mode: LaunchMode, cx: &mut Context<Self>) {
        self.launch_config(self.cfg.clone(), mode, cx);
    }

    fn launch_config(&mut self, cfg: LauncherConfig, mode: LaunchMode, cx: &mut Context<Self>) {
        self.launch_planned(External::setup(cfg, mode), cx);
    }

    fn launch_planned(&mut self, launcher: External, cx: &mut Context<Self>) {
        let label = launcher.label();
        if !launcher.is_play() {
            if self.settings.busy() || self.updates.installing() || !self.launch.begin_tool() {
                return;
            }
            self.status(format!("Starting {label}…"), false, cx);
        }
        let events = launcher.start();
        cx.spawn(async move |view, cx| {
            while let Ok(event) = events.recv().await {
                if view
                    .update(cx, |s, cx| s.external_event(label, event, cx))
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
    }

    fn external_event(&mut self, label: &str, event: LaunchEvent, cx: &mut Context<Self>) {
        if !self.launch.apply_external(&event) {
            return;
        }
        match event {
            LaunchEvent::Failed(error) => self.status(error, true, cx),
            LaunchEvent::Started { handoff: Some(_) } => cx.notify(),
            LaunchEvent::Started { handoff: None } => {
                self.status(format!("Handed off to {label}."), false, cx)
            }
            LaunchEvent::Exited { result, .. } => {
                self.refresh_installation(cx);
                self.scan_setup(cx);
                match result {
                    Ok(code) if !code.success() => self.status(
                        format!("{label} exited with {code}. Check the selected runtime and edition in Settings."),
                        true, cx,
                    ),
                    Err(error) => self.status(format!("Couldn't monitor {label}: {error}"), true, cx),
                    _ => cx.notify(),
                }
            }
        }
    }
}

fn download_size(bytes: u64) -> String {
    let mut size = bytes as f64;
    for unit in ["B", "KiB", "MiB", "GiB"] {
        if size < 1024.0 || unit == "GiB" {
            return if unit == "B" {
                format!("{bytes} B")
            } else {
                format!("{size:.1} {unit}")
            };
        }
        size /= 1024.0;
    }
    unreachable!()
}

#[cfg(unix)]
fn format_remaining_time(seconds: u64) -> String {
    if seconds < 60 {
        format!("{seconds}s")
    } else if seconds < 3600 {
        format!("{}m {}s", seconds / 60, seconds % 60)
    } else {
        format!("{}h {}m", seconds / 3600, seconds % 3600 / 60)
    }
}

fn main() -> ExitCode {
    let mode = match cli::parse(std::env::args_os().skip(1)) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(2);
        }
    };
    match mode {
        cli::Start::Version => println!("Aethergate {}", env!("CARGO_PKG_VERSION")),
        cli::Start::Help => println!("{HELP}"),
        #[cfg(unix)]
        cli::Start::SteamBridge(path) => {
            if let Err(error) = steam_sign_in::hold_entry(&path) {
                eprintln!("Steam sign-in bridge: {error}");
                return ExitCode::FAILURE;
            }
        }
        cli::Start::Quick => {
            if let Err(error) = launch::quick_launch() {
                eprintln!("{error}");
                return ExitCode::FAILURE;
            }
        }
        cli::Start::Window {
            offline,
            layout_drafts,
            interface,
        } => {
            let mut arguments: Vec<OsString> = Vec::new();
            if offline {
                arguments.push("--offline".into());
            }
            if layout_drafts {
                arguments.push("--layout-drafts".into());
            }
            // Find both before a window opens. A package update can replace them later.
            let entry = interface::entry_point();
            let qt = Interface::Qt.program();
            let mut qt_failed = false;
            if interface.unwrap_or_else(Interface::saved) == Interface::Qt
                && let Some(program) = &qt
            {
                match interface::run_qt(program, &arguments) {
                    Closed::Finished => return ExitCode::SUCCESS,
                    Closed::Switched => {}
                    Closed::Failed => qt_failed = true,
                }
            }
            #[cfg(unix)]
            if std::env::var_os("DISPLAY").is_none()
                && std::env::var_os("WAYLAND_DISPLAY").is_none()
            {
                eprintln!("No graphical session: set DISPLAY or WAYLAND_DISPLAY, or use --launch.");
                return ExitCode::FAILURE;
            }
            Application::new().run(move |cx| {
                cx.on_window_closed(|cx| {
                    if cx.windows().is_empty() {
                        // GPUI's X11 client panics if the app quits while it still
                        // handles the close request.
                        cx.spawn(async |cx| cx.update(|cx| cx.quit())).detach();
                    }
                })
                .detach();
                // Load the saved theme before the first frame, without doing disk
                // I/O or package detection on GPUI's event loop.
                let startup = cx
                    .background_executor()
                    .spawn(async move { (setup::startup(), update::Updater::new(offline)) });
                let opening = Opening {
                    offline,
                    layout_drafts,
                    qt: qt.is_some(),
                    qt_failed,
                };
                cx.spawn(async move |cx| {
                    let (startup, updates) = startup.await;
                    let _ = cx.update(|cx| {
                        if !ui::fonts::choose(cx) {
                            eprintln!(
                                "Aethergate found no font to show text with. Install one, such as DejaVu Sans."
                            );
                            std::process::exit(1);
                        }
                        let minimum = size(px(760.), px(470.));
                        let mut initial = size(px(1280.), px(800.));
                        if let Some(display) = cx.primary_display() {
                            let area = display.bounds().size;
                            initial.width = (area.width * 0.96).clamp(minimum.width, initial.width);
                            initial.height =
                                (area.height * 0.92).clamp(minimum.height, initial.height);
                        }
                        let bounds = Bounds::centered(None, initial, cx);
                        let opts = WindowOptions {
                            window_bounds: Some(WindowBounds::Windowed(bounds)),
                            window_decorations: (cfg!(unix) && !layout_drafts)
                                .then_some(WindowDecorations::Client),
                            window_min_size: Some(minimum),
                            app_id: Some("aethergate".into()),
                            titlebar: Some(TitlebarOptions {
                                title: Some(NAME.into()),
                                ..Default::default()
                            }),
                            ..Default::default()
                        };
                        if let Err(e) = cx.open_window(opts, |win, cx| {
                            cx.new(|cx| Launcher::new(opening, startup, updates, win, cx))
                        }) {
                            eprintln!("Could not open Aethergate: {e}");
                            std::process::exit(1);
                        }
                        cx.activate(true);
                    });
                })
                .detach();
            });
            if settings::switching()
                && let Some(entry) = entry
                && let Err(error) = interface::reopen(&entry, &arguments)
            {
                eprintln!("Could not reopen {}: {error}", entry.display());
                return ExitCode::FAILURE;
            }
        }
    }
    ExitCode::SUCCESS
}
