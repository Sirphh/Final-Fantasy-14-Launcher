mod artwork;
mod bulletin;
mod cli;
mod install;
mod lodestone;
mod setup;
mod sign_in;
mod steam_sign_in;
mod theme;
mod ui;
mod update;

use ffxiv_native_launcher::core::{
    CommandSpec, Edition, LaunchMode, LauncherConfig, build_command, is_boot, is_setup,
};
use ffxiv_native_launcher::integrated::{self, Event, Response, Stage};
use gpui::{prelude::*, *};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    process::ExitCode,
    sync::{Arc, mpsc},
    time::{Duration, Instant},
};

const NAME: &str = "Aethergate · FINAL FANTASY XIV Launcher";
const HELP: &str = "Aethergate — unofficial Linux launcher for FINAL FANTASY XIV\n\nUsage: ffxiv-native-launcher [OPTION]\n  (no option)      Open the native launcher\n  --offline        Open without fetching Lodestone content or Aethergate updates\n  --layout-drafts  Compare draft layouts (can be combined with --offline)\n  --launch         Start the saved play route without opening the UI\n  --version        Print version\n  --help           Show this help";
const FEATURE_INTERVAL: Duration = Duration::from_secs(9);
const WORLD_INTERVAL: Duration = Duration::from_secs(180);
const GAME_LOGO: &[u8] = include_bytes!("../assets/artwork/ffxiv-online.png");

#[derive(Copy, Clone, PartialEq, Eq)]
enum Page {
    Home,
    Worlds,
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
    updates: ui::Updates,
    wizard: Option<ui::Wizard>,
    page: Page,
    layout_draft: Option<HomeLayout>,
    news_open: bool,
    offline: bool,
    loading: bool,
    stories: Vec<bulletin::Story>,
    thumbnails: HashMap<String, lodestone::Artwork>,
    feed_error: Option<String>,
    promotions: lodestone::Promotions,
    feature: usize,
    feature_revision: usize,
    feature_changed: Instant,
    feature_hovered: bool,
    feature_paused: bool,
    worlds: Vec<lodestone::Region>,
    world_region: usize,
    world_attempt: Option<Instant>,
    world_loading: bool,
    world_failed: bool,
    installation: Option<install::Installation>,
    installation_revision: usize,
    message: String,
    alert: bool,
    busy: bool,
    sign_in: Option<SignIn>,
    integrated_fallback: Option<LauncherConfig>,
    emblem: Arc<Image>,
    game_logo: Arc<Image>,
    light_game_logo: Arc<RenderImage>,
    backdrop: Entity<artwork::Backdrop>,
    artwork_pick: Option<Task<()>>,
    root_focus: FocusHandle,
}

struct SignIn {
    responses: mpsc::Sender<Response>,
    prompt: Option<Prompt>,
    can_cancel: bool,
    focus_prompt: bool,
    progress: Option<f64>,
    details: String,
}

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
        let mut view = Self {
            cfg,
            updates: ui::Updates::new(),
            wizard: None,
            page: Page::Home,
            layout_draft: layout_drafts.then_some(HomeLayout::Current),
            news_open: false,
            offline,
            loading: false,
            stories: vec![],
            thumbnails: HashMap::new(),
            feed_error: None,
            promotions: lodestone::Promotions {
                features: Vec::new(),
                patch: None,
            },
            feature: 0,
            feature_revision: 0,
            feature_changed: Instant::now(),
            feature_hovered: false,
            feature_paused: false,
            worlds: Vec::new(),
            world_region: 0,
            world_attempt: None,
            world_loading: false,
            world_failed: false,
            installation: None,
            installation_revision: 0,
            message,
            alert,
            busy: false,
            sign_in: None,
            integrated_fallback: None,
            emblem: embedded(include_bytes!("../assets/crystal.png")),
            game_logo: embedded(GAME_LOGO),
            light_game_logo: artwork::light_wordmark(GAME_LOGO),
            backdrop,
            artwork_pick: None,
            root_focus,
        };
        if first_run && !layout_drafts {
            view.start_setup(None, cx);
        }
        view.refresh_installation(cx);
        if !offline {
            if view.cfg.automatic_update_checks {
                view.check_updates(cx);
            }
            view.refresh_promotions(cx);
            view.refresh(cx);
            view.refresh_worlds(cx);
            Self::start_timers(cx);
        }
        view
    }
    fn refresh_promotions(&self, cx: &mut Context<Self>) {
        let job = cx
            .background_executor()
            .spawn(async { lodestone::promotions() });
        cx.spawn(async move |view, cx| {
            let result = job.await;
            let _ = view.update(cx, |s, cx| {
                s.promotions = result;
                s.feature_changed = Instant::now();
                cx.notify();
            });
        })
        .detach();
    }

    fn start_timers(cx: &mut Context<Self>) {
        let executor = cx.background_executor().clone();
        cx.spawn(async move |view, cx| {
            loop {
                executor.timer(Duration::from_secs(1)).await;
                let alive = view.update(cx, |s, cx| {
                    if s.page == Page::Home
                        && !s.feature_hovered
                        && !s.feature_paused
                        && s.feature_changed.elapsed() >= FEATURE_INTERVAL
                        && s.promotions.features.len() > 1
                    {
                        s.change_feature(true, cx);
                    }
                    if s.world_attempt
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
        if self.offline || self.world_loading {
            return;
        }
        self.world_loading = true;
        self.world_attempt = Some(Instant::now());
        let job = cx
            .background_executor()
            .spawn(async { lodestone::worlds() });
        cx.spawn(async move |view, cx| {
            let result = job.await;
            let _ = view.update(cx, |s, cx| {
                s.world_loading = false;
                s.world_failed = result.is_err();
                if let Ok(worlds) = result {
                    let selected = s.worlds.get(s.world_region).map(|region| &region.name);
                    s.world_region = worlds
                        .iter()
                        .position(|region| Some(&region.name) == selected)
                        .unwrap_or(0);
                    s.worlds = worlds;
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn refresh_installation(&mut self, cx: &mut Context<Self>) {
        self.installation = None;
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
        if self.offline || self.loading {
            return;
        }
        self.loading = true;
        let job = cx.background_executor().spawn(async { bulletin::fetch() });
        cx.spawn(async move |view, cx| {
            let result = job.await;
            let stories = result.as_ref().ok().cloned();
            let _ = view.update(cx, |s, cx| {
                s.loading = false;
                match result {
                    Ok(rows) => {
                        s.stories = rows;
                        s.feed_error = None
                    }
                    Err(e) => s.feed_error = Some(e),
                }
                cx.notify();
            });
            if let Some(stories) = stories {
                let art = cx
                    .background_executor()
                    .spawn(async move { lodestone::thumbnails(&stories) })
                    .await;
                let _ = view.update(cx, |s, cx| {
                    for image in s.thumbnails.values() {
                        cx.drop_image(image.clone(), None);
                    }
                    s.thumbnails = art;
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
        self.cfg = next;
        self.integrated_fallback = None;
        if route_changed {
            self.refresh_installation(cx);
        }
        self.status("Settings saved.", false, cx);
    }
    fn navigate(&mut self, page: Page, cx: &mut Context<Self>) {
        self.page = page;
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
                        s.status(
                            format!(
                                "Couldn't open the file chooser: {e}. Check your desktop portal."
                            ),
                            true,
                            cx,
                        );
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
    fn play(&mut self, cx: &mut Context<Self>) {
        if self.busy || self.updates.installing() {
            return;
        }
        self.integrated_fallback = None;
        if self.cfg.uses_integrated_sign_in() {
            self.start_sign_in(cx);
        } else {
            self.launch(play_mode(&self.cfg), cx);
        }
    }

    fn start_sign_in(&mut self, cx: &mut Context<Self>) {
        let cfg = self.cfg.clone();
        let (responses, input) = mpsc::channel();
        let (output, events) = async_channel::bounded(16);
        self.busy = true;
        self.sign_in = Some(SignIn {
            responses,
            prompt: None,
            can_cancel: true,
            focus_prompt: false,
            progress: None,
            details: String::new(),
        });
        self.status("Connecting to XIVLauncher.Core…", false, cx);
        let job = cx.background_executor().spawn(async move {
            let (plan, lease) = if cfg.edition == Edition::Steam {
                let (steam, companion) = install::integrated_steam(&cfg)?;
                let Some(lease) = steam_sign_in::start_entry(steam, cfg.steam_app_id(), &input)?
                else {
                    let _ = output.send_blocking(Event::Cancelled);
                    return Ok(());
                };
                (companion, Some(lease))
            } else {
                (integrated::companion(&cfg.companion_command)?, None)
            };
            integrated::run(&cfg, plan, lease, input, |event| {
                output.send_blocking(event).is_ok()
            })
        });

        let fallback = self.cfg.clone();
        cx.spawn(async move |view, cx| {
            while let Ok(event) = events.recv().await {
                if view.update(cx, |s, cx| s.sign_in_event(event, cx)).is_err() {
                    return;
                }
            }
            let result = job.await;
            let _ = view.update(cx, |s, cx| {
                s.busy = false;
                s.sign_in = None;
                if let Err(error) = result {
                    s.status(error, true, cx);
                }
                if s.alert {
                    s.integrated_fallback = Some(fallback);
                }
                s.refresh_installation(cx);
            });
        })
        .detach();
    }

    fn sign_in_event(&mut self, event: Event, cx: &mut Context<Self>) {
        let Some(session) = &mut self.sign_in else {
            return;
        };
        session.prompt = None;
        session.progress = None;
        session.details.clear();
        session.can_cancel = false;
        let palette = theme::Palette::for_theme(self.cfg.theme);
        let message = match event {
            Event::Hello { .. } => return,
            Event::Status { stage } => match stage {
                Stage::Preparing => "Preparing XIVLauncher.Core…",
                Stage::Checking => "Checking for updates…",
                Stage::SigningIn => "Signing in…",
                Stage::StartingGame => "Starting the game…",
            },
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
                if remaining_bytes == Some(0) {
                    "Applying updates…"
                } else {
                    "Updating the game…"
                }
            }
            Event::Error { code } => {
                self.status(code.message(), true, cx);
                return;
            }
            Event::Cancelled => "Sign-in cancelled.",
            Event::GameStarted => "Game started.",
            Event::Finished => "Game session ended.",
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
            let _ = session.responses.send(Response::Cancel);
            self.status("Cancelling sign-in…", false, cx);
        }
    }

    fn launch_external_fallback(&mut self, cx: &mut Context<Self>) {
        if self.updates.installing() {
            return;
        }
        if let Some(cfg) = self.integrated_fallback.take() {
            self.launch_config(cfg, LaunchMode::Native, cx);
        }
    }

    fn launch(&mut self, mode: LaunchMode, cx: &mut Context<Self>) {
        self.launch_config(self.cfg.clone(), mode, cx);
    }

    fn launch_config(&mut self, cfg: LauncherConfig, mode: LaunchMode, cx: &mut Context<Self>) {
        let label = match mode {
            LaunchMode::Steam => "Steam",
            LaunchMode::Official => "Square Enix launcher",
            LaunchMode::Installer => "Square Enix installer",
            LaunchMode::Native if cfg.edition == Edition::Steam => "Steam",
            LaunchMode::Native => "XIVLauncher.Core",
        };
        self.launch_planned(label, move || build_command(&cfg, mode), cx);
    }

    fn launch_planned(
        &mut self,
        label: &'static str,
        plan: impl FnOnce() -> Result<CommandSpec, String> + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        if self.busy || self.updates.installing() {
            return;
        }
        self.busy = true;
        self.status("Starting the selected launcher…", false, cx);
        let job = cx
            .background_executor()
            .spawn(async move { plan()?.spawn() });
        cx.spawn(async move |view, cx| {
            match job.await {
                Err(error) => {
                    let _ = view.update(cx, |s, cx| {
                        s.busy = false;
                        s.status(error, true, cx);
                    });
                }
                Ok(mut child) => {
                    let _ = view.update(cx, |s, cx| {
                        s.status(format!("Handed off to {label}."), false, cx);
                    });
                    // A launcher can stay open for the whole game session. Reap it off the UI thread.
                    let result = cx.background_executor().spawn(async move { child.wait() }).await;
                    let _ = view.update(cx, |s, cx| {
                        s.busy = false;
                        s.refresh_installation(cx);
                        s.scan_setup(cx);
                        match result {
                            Ok(code) if !code.success() => s.status(
                                format!("{label} exited with {code}. Check the selected runtime and edition in Config."),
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
        cli::Start::SteamBridge(path) => {
            if let Err(error) = steam_sign_in::hold_entry(&path) {
                eprintln!("Steam sign-in bridge: {error}");
                return ExitCode::FAILURE;
            }
        }
        cli::Start::Quick => {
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
                let bounds = Bounds::centered(None, size(px(1280.), px(800.)), cx);
                let opts = WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    window_min_size: Some(size(px(760.), px(470.))),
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
