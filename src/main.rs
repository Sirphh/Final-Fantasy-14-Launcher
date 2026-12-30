#![cfg_attr(windows, windows_subsystem = "windows")]

mod artwork;
mod bulletin;
mod cli;
mod files;
mod game_process;
mod install;
mod lodestone;
mod report;
mod session;
#[cfg_attr(windows, path = "setup/skip.rs")]
mod setup;
mod sign_in;
#[cfg(unix)]
mod steam_sign_in;
mod theme;
mod ui;
mod update;
mod worlds;
mod zoom;

use ffxiv_native_launcher::core::{
    CommandSpec, Edition, LaunchMode, LauncherConfig, build_command, is_boot, is_setup,
};
use ffxiv_native_launcher::integrated::Response;
#[cfg(unix)]
use ffxiv_native_launcher::integrated::{self, Event};
use game_process::Observation;
use gpui::{prelude::*, *};
use session::Session;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    process::ExitCode,
    sync::{Arc, mpsc},
    time::{Duration, Instant},
};

const NAME: &str = "Aethergate · FINAL FANTASY XIV Launcher";
const HELP: &str = "Aethergate — unofficial launcher for FINAL FANTASY XIV\n\nUsage: ffxiv-native-launcher [OPTION]\n  (no option)      Open the native launcher\n  --offline        Open without fetching Lodestone content or Aethergate updates\n  --layout-drafts  Compare draft layouts (can be combined with --offline)\n  --launch         Start the saved play route without opening the UI\n  --version        Print version\n  --help           Show this help";
const FEATURE_INTERVAL: Duration = Duration::from_secs(9);
const WORLD_INTERVAL: Duration = Duration::from_secs(180);
const GAME_LOGO: &[u8] = include_bytes!("../assets/artwork/ffxiv-online.png");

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

#[derive(Copy, Clone, PartialEq, Eq)]
enum Field {
    Boot,
    Setup,
    Prefix,
    Artwork,
}
impl Field {
    fn prompt(self) -> &'static str {
        match self {
            Self::Boot => "Choose ffxivboot.exe or ffxivboot64.exe",
            Self::Setup => "Choose the downloaded FFXIV setup .exe",
            Self::Prefix => "Choose a Wine prefix folder",
            Self::Artwork => "Choose a PNG or JPEG for the Home background",
        }
    }
    fn path(self, cfg: &LauncherConfig) -> &Option<PathBuf> {
        match self {
            Self::Boot => &cfg.official_launcher,
            Self::Setup => &cfg.official_installer,
            Self::Prefix => &cfg.wine_prefix,
            Self::Artwork => &cfg.custom_artwork,
        }
    }
    fn set(self, cfg: &mut LauncherConfig, path: Option<PathBuf>) {
        match self {
            Self::Boot => cfg.official_launcher = path,
            Self::Setup => cfg.official_installer = path,
            Self::Prefix => cfg.wine_prefix = path,
            Self::Artwork => cfg.custom_artwork = path,
        }
    }
}

struct Launcher {
    cfg: LauncherConfig,
    characters: ui::CharacterView,
    updates: ui::Updates,
    wizard: Option<ui::Wizard>,
    page: Page,
    layout_draft: Option<HomeLayout>,
    menu: Option<ui::OpenMenu>,
    offline: bool,
    loading: bool,
    stories: Vec<bulletin::Story>,
    thumbnails: HashMap<String, artwork::Picture>,
    loading_thumbnails: bool,
    feed_error: Option<String>,
    promotions: lodestone::Promotions,
    events: Vec<artwork::Event>,
    promotions_loading: bool,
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
    installation: Option<install::Installation>,
    installation_revision: usize,
    integrity: Option<ui::Integrity>,
    message: String,
    alert: bool,
    busy: bool,
    session: Session,
    last_launch_stage: Session,
    report_copied: Option<(&'static str, Instant)>,
    steam_attempt: Option<LauncherConfig>,
    window_policy: session::WindowPolicy,
    sign_in: Option<SignIn>,
    integrated_fallback: Option<LauncherConfig>,
    emblem: Arc<Image>,
    game_logo: Arc<Image>,
    artwork: artwork::HomeArt,
    home_fonts: ui::HomeFonts,
    backdrop: Entity<artwork::Backdrop>,
    artwork_pick: Option<Task<()>>,
    root_focus: FocusHandle,
}

struct SignIn {
    #[cfg(unix)]
    attempt: Instant,
    responses: mpsc::Sender<Response>,
    prompt: Option<Prompt>,
    can_cancel: bool,
    cancel_requested: bool,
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

fn play_mode(cfg: &LauncherConfig) -> LaunchMode {
    if cfg.native_backend {
        LaunchMode::Native
    } else if cfg.edition == Edition::Steam {
        LaunchMode::Steam
    } else {
        LaunchMode::Official
    }
}
fn embedded(bytes: &[u8]) -> Arc<Image> {
    Arc::new(Image::from_bytes(ImageFormat::Png, bytes.to_vec()))
}

impl Launcher {
    fn new(
        offline: bool,
        layout_drafts: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let (cfg, first_run, message, alert) = match LauncherConfig::try_load_existing() {
            Ok(Some(cfg)) => (cfg, false, String::new(), false),
            Ok(None) => (
                LauncherConfig::default(),
                !setup::skipped(),
                String::new(),
                false,
            ),
            Err(e) => (
                LauncherConfig::default(),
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
        let world_scroll = ScrollHandle::new();
        let mut view = Self {
            cfg,
            characters: ui::CharacterView::default(),
            updates: ui::Updates::new(cx),
            wizard: None,
            page: Page::Home,
            layout_draft: layout_drafts.then_some(HomeLayout::Current),
            menu: None,
            offline,
            loading: false,
            stories: vec![],
            thumbnails: HashMap::new(),
            loading_thumbnails: false,
            feed_error: None,
            promotions: lodestone::Promotions::default(),
            events: vec![],
            promotions_loading: false,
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
            installation: None,
            installation_revision: 0,
            integrity: None,
            message,
            alert,
            busy: false,
            session: Session::Detecting,
            last_launch_stage: Session::Detecting,
            report_copied: None,
            steam_attempt: None,
            window_policy: session::WindowPolicy::default(),
            sign_in: None,
            integrated_fallback: None,
            emblem: embedded(include_bytes!("../assets/crystal.png")),
            game_logo: embedded(GAME_LOGO),
            artwork: artwork::HomeArt::new(),
            home_fonts: ui::HomeFonts::new(cx),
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
        if !offline {
            if view.cfg.automatic_update_checks {
                view.check_updates(cx);
            }
            view.refresh_worlds(cx);
            Self::start_timers(cx);
        }
        view
    }

    fn monitor_game(window: &mut Window, cx: &mut Context<Self>) {
        cx.observe_in(&cx.entity(), window, |view, _, window, cx| {
            // External sign-in may overlap a separate setup or update operation.
            let can_close = view.wizard.is_none()
                && !view.updates.in_progress()
                && (!view.busy || view.sign_in.is_some());
            match view
                .window_policy
                .update(view.session, &view.cfg, can_close)
            {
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
                let Ok(snapshot) = view.read_with(cx, |view, _| view.session) else {
                    break;
                };
                if last_scan.is_none_or(|at: Instant| at.elapsed() >= snapshot.interval()) {
                    let observation = executor
                        .spawn(async move { game_process::observe(snapshot.process()) })
                        .await;
                    last_scan = Some(Instant::now());
                    if view
                        .update(cx, |view, cx| {
                            if view.session != snapshot {
                                return;
                            }
                            // Play has its own preflight scan. Don't race it or consume
                            // a fast game start before the spawn result is committed.
                            if snapshot == Session::StartingLauncher && view.sign_in.is_none() {
                                return;
                            }
                            if view.session.observe(observation, view.sign_in.is_some()) {
                                view.window_policy.game_started();
                            }
                            if snapshot.running() && matches!(view.session, Session::Exited(_)) {
                                if view.sign_in.take().is_some() {
                                    view.busy = false;
                                }
                                view.refresh_installation(cx);
                            }
                            if view.session.running()
                                || view.session != snapshot
                                || blocked != view.session.blocks_play()
                            {
                                cx.notify();
                            }
                            blocked = view.session.blocks_play();
                        })
                        .is_err()
                    {
                        break;
                    }
                } else if snapshot.running() && view.update(cx, |_, cx| cx.notify()).is_err() {
                    break;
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
        let offline = self.offline;
        cx.notify();
        let job = cx.background_executor().spawn(async move {
            let promotions = lodestone::promotions(offline);
            let events = artwork::events(&promotions.features);
            (promotions, events)
        });
        cx.spawn(async move |view, cx| {
            let (result, events) = job.await;
            let _ = view.update(cx, |s, cx| {
                s.promotions_loading = false;
                for event in std::mem::replace(&mut s.events, events) {
                    event.art.release(cx);
                }
                for image in s.promotions.features.iter().filter_map(|f| f.art.as_ref()) {
                    cx.drop_image(image.clone(), None);
                }
                s.promotions = result;
                s.feature = 0;
                s.feature_changed = Instant::now();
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
                    if s.worlds
                        .attempt
                        .is_some_and(|at| at.elapsed() >= WORLD_INTERVAL)
                    {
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
        let job = cx
            .background_executor()
            .spawn(async { lodestone::worlds() });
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
        let job = cx
            .background_executor()
            .spawn(async move { install::inspect(&config) });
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
        if self.loading {
            return;
        }
        self.loading = true;
        let offline = self.offline;
        self.loading_thumbnails = !offline;
        let job = cx
            .background_executor()
            .spawn(async move { bulletin::fetch(offline) });
        cx.spawn(async move |view, cx| {
            let result = job.await;
            let stories = result
                .as_ref()
                .ok()
                .filter(|(_, cached)| !*cached)
                .map(|(rows, _)| rows.clone());
            let fresh = stories.is_some();
            let _ = view.update(cx, |s, cx| {
                s.loading = false;
                s.loading_thumbnails = fresh;
                match result {
                    Ok((rows, cached)) => {
                        s.stories = rows;
                        s.feed_error = (cached && !offline).then(|| "Refresh failed".into());
                    }
                    Err(e) => s.feed_error = (!offline).then_some(e),
                }
                cx.notify();
            });
            if let Some(stories) = stories {
                let art = cx
                    .background_executor()
                    .spawn(async move {
                        let banners = lodestone::thumbnails(&stories).into_iter();
                        banners
                            .map(|(url, banner)| (url, artwork::Picture::new(banner)))
                            .collect()
                    })
                    .await;
                let _ = view.update(cx, |s, cx| {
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
    fn set_cfg(&mut self, change: impl FnOnce(&mut LauncherConfig), cx: &mut Context<Self>) {
        let mut next = self.cfg.clone();
        change(&mut next);
        self.save_cfg(next, None, cx);
    }

    fn save_cfg(
        &mut self,
        next: LauncherConfig,
        imported_artwork: Option<Arc<RenderImage>>,
        cx: &mut Context<Self>,
    ) {
        if self.sign_in.is_some() {
            return;
        }
        match next.save() {
            Ok(()) => self.apply_saved_cfg(next, imported_artwork, cx),
            Err(e) => self.status(format!("Settings not saved: {e}"), true, cx),
        }
    }

    fn apply_saved_cfg(
        &mut self,
        next: LauncherConfig,
        imported_artwork: Option<Arc<RenderImage>>,
        cx: &mut Context<Self>,
    ) {
        let route_changed = next.edition != self.cfg.edition
            || next.native_backend != self.cfg.native_backend
            || next.integrated_login != self.cfg.integrated_login
            || next.windows_trial != self.cfg.windows_trial
            || next.steam_trial != self.cfg.steam_trial
            || next.steam_client != self.cfg.steam_client
            || next.steam_command != self.cfg.steam_command
            || next.wine_command != self.cfg.wine_command
            || next.wine_prefix != self.cfg.wine_prefix
            || next.official_launcher != self.cfg.official_launcher
            || next.companion_command != self.cfg.companion_command;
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
        self.cfg = next;
        if pinned_world_changed && !route_changed {
            // The selected row is the confirmation. Leave launch errors and
            // their external fallback action available while browsing Worlds.
            cx.notify();
            return;
        }
        self.integrated_fallback = None;
        if route_changed {
            if self.session == Session::SteamUnconfirmed {
                self.session = Session::Ready;
            }
            self.refresh_installation(cx);
        }
        self.status("Settings saved.", false, cx);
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
            let (path, checked) = cx
                .background_executor()
                .spawn(async move {
                    let checked = check_selection(field, &path);
                    (path, checked)
                })
                .await;
            let _ = view.update(cx, |s, cx| match checked {
                Ok(image) => {
                    let mut next = s.cfg.clone();
                    field.set(&mut next, Some(path));
                    s.save_cfg(next, image, cx);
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
        self.set_cfg(|cfg| field.set(cfg, None), cx);
    }

    fn copy_launch_report(&mut self, id: &'static str, cx: &mut Context<Self>) {
        let report = report::LaunchReport::new(
            &self.cfg,
            self.updates.installation(),
            self.session,
            self.last_launch_stage,
        );
        let job = cx
            .background_executor()
            .spawn(async move { report.collect() });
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
        if self.session == Session::SteamUnconfirmed
            && let Some(cfg) = self.steam_attempt.clone()
        {
            // Retrying an external fallback must not reopen integrated sign-in.
            self.request_play(cfg, false, cx);
        } else {
            self.request_play(self.cfg.clone(), self.cfg.uses_integrated_sign_in(), cx);
        }
    }

    fn open_steam(&mut self, cx: &mut Context<Self>) {
        let cfg = if matches!(self.session, Session::WaitingForFfxiv(_)) {
            self.steam_attempt.as_ref().unwrap_or(&self.cfg)
        } else {
            &self.cfg
        }
        .clone();
        // A Steam client may stay open indefinitely. Reap it separately,
        // without changing the Play attempt or occupying a GPUI worker.
        let job = cx.background_executor().spawn(async move {
            let mut child = cfg.open_steam_library()?.spawn()?;
            std::thread::spawn(move || {
                let _ = child.wait();
            });
            Ok::<_, String>(())
        });
        cx.spawn(async move |view, cx| {
            if let Err(error) = job.await {
                let _ = view.update(cx, |s, cx| s.status(error, true, cx));
            }
        })
        .detach();
    }

    fn play_blocked(&self) -> bool {
        self.busy || self.session.blocks_play() || self.updates.installing()
    }

    fn request_play(&mut self, cfg: LauncherConfig, integrated: bool, cx: &mut Context<Self>) {
        if self.play_blocked() {
            return;
        }
        let retry = self.session == Session::SteamUnconfirmed;
        self.integrated_fallback = None;
        self.busy = true;
        self.session = Session::StartingLauncher;
        self.last_launch_stage = self.session;
        self.status("", false, cx);
        let check = cx.background_executor().spawn(async move {
            // Resolve potentially slow Flatpak plans before the last game check.
            let plan = (!integrated).then(|| build_command(&cfg, play_mode(&cfg)));
            (cfg, plan, game_process::observe(None))
        });
        cx.spawn(async move |view, cx| {
            let (mut cfg, plan, observation) = check.await;
            let _ = view.update(cx, |view, cx| {
                view.busy = false;
                if !view.session.preflight(observation, retry) {
                    if view.session.running() {
                        view.status("Already running. No new launcher started.", false, cx);
                    } else {
                        view.status("Couldn’t check for a running game. Try again.", true, cx);
                    }
                } else if let Some(plan) = plan {
                    let label = launcher_label(&cfg, play_mode(&cfg));
                    let edition = cfg.edition;
                    cfg.integrated_login = false;
                    view.steam_attempt = (edition == Edition::Steam).then_some(cfg);
                    view.launch_planned(label, Some(edition), move || plan, cx);
                } else {
                    #[cfg(unix)]
                    view.start_sign_in(cfg, cx);
                    #[cfg(windows)]
                    unreachable!("Windows always uses an external launcher");
                }
            });
        })
        .detach();
    }

    #[cfg(unix)]
    fn start_sign_in(&mut self, cfg: LauncherConfig, cx: &mut Context<Self>) {
        if self.page == Page::Character {
            self.navigate(Page::Home, cx);
        }
        let fallback = cfg.clone();
        let (responses, input) = mpsc::channel();
        let (output, events) = async_channel::bounded(16);
        self.busy = true;
        let attempt = Instant::now();
        self.sign_in = Some(SignIn {
            attempt,
            responses,
            prompt: None,
            can_cancel: true,
            cancel_requested: false,
            focus_prompt: false,
            progress: None,
            details: String::new(),
        });
        cx.notify();
        let job = cx.background_executor().spawn(async move {
            let (plan, lease) = if cfg.edition == Edition::Steam {
                let (steam, companion) = install::integrated_steam(&cfg)?;
                let Some(lease) = steam_sign_in::start_entry(steam, cfg.steam_app_id(), &input)?
                else {
                    let _ = output.send_blocking((Event::Cancelled, None));
                    return Ok(());
                };
                (companion, Some(lease))
            } else {
                (integrated::companion(&cfg.companion_command)?, None)
            };
            integrated::run_with_child(&cfg, plan, lease, input, |event, child, lease| {
                let error = if event == Event::GameStarted && cfg.close_on_game_start {
                    lease.and_then(|stream| steam_sign_in::handoff(stream, child).err())
                } else {
                    None
                };
                output.send_blocking((event, error)).is_ok()
            })
        });

        cx.spawn(async move |view, cx| {
            let mut terminal = false;
            while let Ok((event, handoff_error)) = events.recv().await {
                terminal = matches!(
                    event,
                    Event::Finished | Event::Error { .. } | Event::Cancelled
                );
                if view
                    .update(cx, |s, cx| {
                        if s.sign_in
                            .as_ref()
                            .is_some_and(|session| session.attempt == attempt)
                        {
                            s.sign_in_event(event, handoff_error, cx);
                        }
                    })
                    .is_err()
                {
                    return;
                }
            }
            let result = job.await;
            let _ = view.update(cx, |s, cx| {
                if s.sign_in
                    .as_ref()
                    .is_none_or(|session| session.attempt != attempt)
                {
                    return;
                }
                s.busy = false;
                s.sign_in = None;
                if !terminal {
                    s.session = s.session.disconnected();
                    s.status(
                        result.err().unwrap_or_else(|| {
                            "Companion disconnected. Game exit was not confirmed.".into()
                        }),
                        true,
                        cx,
                    );
                }
                if s.session == Session::Failed {
                    s.integrated_fallback = Some(fallback);
                }
                s.refresh_installation(cx);
            });
        })
        .detach();
    }

    #[cfg(unix)]
    fn sign_in_event(
        &mut self,
        event: Event,
        handoff_error: Option<std::io::Error>,
        cx: &mut Context<Self>,
    ) {
        let Some(session) = &mut self.sign_in else {
            return;
        };
        self.session.companion(&event);
        if self.session != Session::Failed {
            self.last_launch_stage = self.session;
        }
        session.prompt = None;
        session.progress = None;
        session.details.clear();
        session.can_cancel = false;
        let palette = theme::Palette::for_theme(self.cfg.theme);
        let message = match event {
            Event::Hello { .. } => return,
            Event::Status { .. } => "",
            Event::Account { id } => {
                session.prompt = Some(Prompt::Account {
                    id,
                    username: cx.new(|cx| sign_in::Input::new(false, false, palette, cx)),
                    password: cx.new(|cx| sign_in::Input::new(true, false, palette, cx)),
                    use_otp: false,
                    windows_trial: (self.cfg.edition == Edition::Windows)
                        .then_some(self.cfg.windows_trial),
                });
                session.can_cancel = true;
                session.focus_prompt = true;
                "Sign in to Square Enix"
            }
            Event::Otp { id } => {
                session.prompt = Some(Prompt::Otp {
                    id,
                    code: cx.new(|cx| sign_in::Input::new(true, true, palette, cx)),
                });
                session.can_cancel = true;
                session.focus_prompt = true;
                "Enter your six-digit one-time password"
            }
            Event::Patch {
                progress,
                bytes_per_second,
                remaining_bytes,
            } => {
                session.progress = progress.filter(|p| (0.0..=1.0).contains(p));
                let speed = bytes_per_second.filter(|&speed| speed > 0);
                let mut metrics = Vec::new();
                if let Some(progress) = session.progress {
                    metrics.push(format!("{:.0}%", progress * 100.0));
                }
                if let Some(remaining) = remaining_bytes {
                    metrics.push(format!("{} remaining", download_size(remaining)));
                }
                if let Some(speed) = speed {
                    metrics.push(format!("{}/s", download_size(speed)));
                    if let Some(remaining) = remaining_bytes.filter(|&n| n > 0) {
                        let seconds = remaining.div_ceil(speed);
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
            Event::GameStarted => {
                if handoff_error.is_some() {
                    "Aethergate will stay open because the Steam bridge could not take over the session."
                } else {
                    if !session.cancel_requested {
                        self.window_policy.game_started();
                    }
                    ""
                }
            }
            Event::Cancelled | Event::Finished => "",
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
            }) => {
                if username.read(cx).value().trim().is_empty()
                    || password.read(cx).value().is_empty()
                {
                    self.status("Enter your Square Enix ID and password.", true, cx);
                    return;
                }
                Response::Account {
                    id: *id,
                    username: username.update(cx, |input, _| input.take()),
                    password: password.update(cx, |input, _| input.take()),
                    use_otp: *use_otp,
                    free_trial: windows_trial.unwrap_or(false),
                }
            }
            Some(Prompt::Otp { id, code }) => {
                if code.read(cx).value().len() != 6 {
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
        session.can_cancel = false;
        let _ = session.responses.send(response);
        self.status("Continuing sign-in…", false, cx);
    }

    fn cancel_sign_in(&mut self, cx: &mut Context<Self>) {
        if let Some(session) = self.sign_in.as_mut().filter(|session| session.can_cancel) {
            session.prompt = None;
            session.can_cancel = false;
            session.cancel_requested = true;
            let _ = session.responses.send(Response::Cancel);
            self.status("Cancelling sign-in…", false, cx);
        }
    }

    fn launch_external_fallback(&mut self, cx: &mut Context<Self>) {
        if self.play_blocked() {
            return;
        }
        if let Some(cfg) = self.integrated_fallback.take() {
            self.request_play(cfg, false, cx);
        }
    }

    fn launch(&mut self, mode: LaunchMode, cx: &mut Context<Self>) {
        self.launch_config(self.cfg.clone(), mode, cx);
    }

    fn launch_config(&mut self, cfg: LauncherConfig, mode: LaunchMode, cx: &mut Context<Self>) {
        self.launch_planned(
            launcher_label(&cfg, mode),
            None,
            move || build_command(&cfg, mode),
            cx,
        );
    }

    fn launch_planned(
        &mut self,
        label: &'static str,
        play: Option<Edition>,
        plan: impl FnOnce() -> Result<CommandSpec, String> + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        if self.play_blocked() {
            return;
        }
        self.busy = true;
        if play.is_none() {
            self.status(format!("Starting {label}…"), false, cx);
        }
        let job = cx
            .background_executor()
            .spawn(async move { plan()?.spawn() });
        cx.spawn(async move |view, cx| {
            match job.await {
                Err(error) => {
                    let _ = view.update(cx, |s, cx| {
                        s.busy = false;
                        if play.is_some() && !s.session.running() {
                            s.session = Session::Failed;
                        }
                        s.status(error, true, cx);
                    });
                }
                Ok(mut child) => {
                    let handoff = if play == Some(Edition::Steam) {
                        Session::WaitingForFfxiv(Instant::now())
                    } else {
                        Session::HandedOff(label, Instant::now())
                    };
                    let _ = view.update(cx, |s, cx| {
                        if play.is_some() {
                            s.busy = false;
                            if s.session == Session::StartingLauncher {
                                s.session = handoff;
                                s.last_launch_stage = handoff;
                            }
                            cx.notify();
                        } else {
                            s.status(format!("Handed off to {label}."), false, cx);
                        }
                    });
                    let (sender, receiver) = async_channel::bounded(1);
                    std::thread::spawn(move || {
                        let _ = sender.send_blocking(child.wait());
                    });
                    let Ok(result) = receiver.recv().await else {
                        return;
                    };
                    let _ = view.update(cx, |s, cx| {
                        let failed = !result.as_ref().is_ok_and(|code| code.success());
                        if play.is_some() && !s.session.launcher_exited(handoff, failed) {
                            return;
                        }
                        if play.is_none() {
                            s.busy = false;
                        }
                        s.refresh_installation(cx);
                        s.scan_setup(cx);
                        match result {
                            Ok(code) if !code.success() => s.status(
                                format!("{label} exited with {code}. Check the selected runtime and edition in Settings."),
                                true, cx,
                            ),
                            Err(error) => s.status(format!("Couldn't monitor {label}: {error}"), true, cx),
                            _ => cx.notify(),
                        }
                    });
                }
            }
        })
        .detach();
    }
}

fn launcher_label(cfg: &LauncherConfig, mode: LaunchMode) -> &'static str {
    match mode {
        LaunchMode::Steam => "Steam",
        LaunchMode::Official => "Square Enix launcher",
        LaunchMode::Installer => "Square Enix installer",
        LaunchMode::Native if cfg.edition == Edition::Steam => "Steam",
        LaunchMode::Native if cfg!(windows) => "XIVLauncher",
        LaunchMode::Native => "XIVLauncher.Core",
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

fn check_selection(field: Field, path: &Path) -> Result<Option<Arc<RenderImage>>, String> {
    match field {
        Field::Artwork => artwork::load_custom(path).map(Some),
        _ if !path.is_absolute() => Err(field.prompt().into()),
        Field::Prefix if path.is_dir() => Ok(None),
        Field::Boot if path.is_file() && is_boot(path) => Ok(None),
        Field::Setup if path.is_file() && is_setup(path) => Ok(None),
        _ => Err(field.prompt().into()),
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
            if let Observation::Found(..) = game_process::observe(None) {
                eprintln!("FINAL FANTASY XIV is already running. No new launcher started.");
                return ExitCode::FAILURE;
            }
            let launch = LauncherConfig::try_load()
                .and_then(|cfg| build_command(&cfg, play_mode(&cfg)))
                .and_then(|plan| plan.spawn());
            match launch {
                Ok(mut child) => match child.wait() {
                    Ok(code) if code.success() => {}
                    Ok(code) => {
                        eprintln!("Launcher exited with {code}");
                        return ExitCode::FAILURE;
                    }
                    Err(e) => {
                        eprintln!("{e}");
                        return ExitCode::FAILURE;
                    }
                },
                Err(e) => {
                    eprintln!("{e}");
                    return ExitCode::FAILURE;
                }
            }
        }
        cli::Start::Window {
            offline,
            layout_drafts,
        } => {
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
                        cx.quit()
                    }
                })
                .detach();
                let minimum = size(px(760.), px(470.));
                let mut initial = size(px(1280.), px(800.));
                if let Some(display) = cx.primary_display() {
                    let area = display.bounds().size;
                    initial.width = (area.width * 0.96).clamp(minimum.width, initial.width);
                    initial.height = (area.height * 0.92).clamp(minimum.height, initial.height);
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
                    cx.new(|cx| Launcher::new(offline, layout_drafts, win, cx))
                }) {
                    eprintln!("Could not open Aethergate: {e}");
                    std::process::exit(1);
                }
                cx.activate(true);
            });
        }
    }
    ExitCode::SUCCESS
}
