mod bulletin;
mod cli;
mod install;
mod lodestone;
mod ui;

use ffxiv_native_launcher::core::{
    Edition, LaunchMode, LauncherConfig, build_command, is_boot, is_setup,
};
use gpui::{prelude::*, *};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    process::ExitCode,
    sync::Arc,
    time::{Duration, Instant},
};

const NAME: &str = "Aethergate · FINAL FANTASY XIV Launcher";
const HELP: &str = "Aethergate — unofficial Linux launcher for FINAL FANTASY XIV\n\nUsage: ffxiv-native-launcher [OPTION]\n  (no option)   Open the native launcher\n  --offline     Open without fetching Lodestone content\n  --launch      Start the saved play route without opening the UI\n  --version     Print version\n  --help        Show this help";
const FEATURE_INTERVAL: Duration = Duration::from_secs(9);
const WORLD_INTERVAL: Duration = Duration::from_secs(180);

#[derive(Copy, Clone, PartialEq, Eq)]
enum Page {
    Home,
    Worlds,
    Settings,
}
#[derive(Copy, Clone, PartialEq, Eq)]
enum Field {
    Boot,
    Setup,
    Prefix,
}
impl Field {
    fn prompt(self) -> &'static str {
        match self {
            Self::Boot => "Choose ffxivboot.exe or ffxivboot64.exe",
            Self::Setup => "Choose the downloaded FFXIV setup .exe",
            Self::Prefix => "Choose a Wine prefix folder",
        }
    }
    fn path(self, cfg: &LauncherConfig) -> &Option<PathBuf> {
        match self {
            Self::Boot => &cfg.official_launcher,
            Self::Setup => &cfg.official_installer,
            Self::Prefix => &cfg.wine_prefix,
        }
    }
    fn set(self, cfg: &mut LauncherConfig, path: Option<PathBuf>) {
        match self {
            Self::Boot => cfg.official_launcher = path,
            Self::Setup => cfg.official_installer = path,
            Self::Prefix => cfg.wine_prefix = path,
        }
    }
}

struct Launcher {
    cfg: LauncherConfig,
    page: Page,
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
    emblem: Arc<Image>,
    root_focus: FocusHandle,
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
    fn new(offline: bool, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (cfg, message, alert) = match LauncherConfig::try_load() {
            Ok(cfg) => (cfg, String::new(), false),
            Err(e) => (
                LauncherConfig::default(),
                format!("Settings could not be read: {e}"),
                true,
            ),
        };
        // GPUI's Wayland backend needs an explicit xdg_toplevel title.
        window.set_window_title(NAME);
        let root_focus = cx.focus_handle();
        window.focus(&root_focus);
        let mut view = Self {
            cfg,
            page: Page::Home,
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
            emblem: embedded(include_bytes!("../assets/crystal.png")),
            root_focus,
        };
        view.refresh_installation(cx);
        if !offline {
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
        match next.save() {
            Ok(()) => {
                let route_changed = next.edition != self.cfg.edition
                    || next.native_backend != self.cfg.native_backend
                    || next.steam_trial != self.cfg.steam_trial
                    || next.wine_prefix != self.cfg.wine_prefix
                    || next.official_launcher != self.cfg.official_launcher;
                self.cfg = next;
                if route_changed {
                    self.refresh_installation(cx);
                }
                self.status("Settings saved.", false, cx);
            }
            Err(e) => self.status(format!("Settings not saved: {e}"), true, cx),
        }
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
        cx.spawn(async move |view, cx| {
            let choice = rx
                .await
                .map_err(|e| e.to_string())
                .and_then(|r| r.map_err(|e| e.to_string()));
            let _ = view.update(cx, |s, cx| match choice {
                Ok(Some(paths)) => {
                    if let Some(p) = paths.into_iter().next() {
                        if !valid_pick(field, &p) {
                            s.status(field.prompt(), true, cx);
                            return;
                        }
                        s.set_cfg(|cfg| field.set(cfg, Some(p)), cx);
                    }
                }
                Ok(None) => {}
                Err(e) => s.status(
                    format!("Couldn't open the file chooser: {e}. Check your desktop portal."),
                    true,
                    cx,
                ),
            });
        })
        .detach();
    }
    fn launch(&mut self, mode: LaunchMode, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.busy = true;
        self.status("Starting the selected launcher…", false, cx);
        let cfg = self.cfg.clone();
        let steam_account = cfg.edition == Edition::Steam;
        let job = cx
            .background_executor()
            .spawn(async move { build_command(&cfg, mode)?.spawn() });
        cx.spawn(async move |view,cx| {
            match job.await {
                Err(e)=>{let _=view.update(cx,|s,cx| {s.busy=false;s.status(e,true,cx);});}
                Ok(mut child)=>{
                    let label=match mode{LaunchMode::Steam=>"Steam",LaunchMode::Official=>"Square Enix launcher",LaunchMode::Installer=>"Square Enix installer",LaunchMode::Native if steam_account=>"Steam", LaunchMode::Native=>"XIVLauncher.Core"};
                    let _=view.update(cx,|s,cx|s.status(format!("Handed off to {label}."),false,cx));
                    // A launcher can stay open for the whole game session. Reap it off the UI thread.
                    let result=cx.background_executor().spawn(async move {child.wait()}).await;
                    let _=view.update(cx,|s,cx|{ s.busy=false; s.refresh_installation(cx); match result {
                        Ok(code) if !code.success()=>s.status(format!("{label} exited with {code}. Check the selected runtime and edition in Config."),true,cx),
                        Err(e)=>s.status(format!("Couldn't monitor {label}: {e}"),true,cx), _=>cx.notify(),
                    }});
                }
            }
        }).detach();
    }
}

fn valid_pick(field: Field, path: &Path) -> bool {
    if field == Field::Prefix {
        return path.is_absolute() && path.is_dir();
    }
    path.is_absolute()
        && path.is_file()
        && match field {
            Field::Boot => is_boot(path),
            Field::Setup => is_setup(path),
            Field::Prefix => unreachable!(),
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
        cli::Start::Window { offline } => {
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
                if let Err(e) =
                    cx.open_window(opts, |win, cx| cx.new(|cx| Launcher::new(offline, win, cx)))
                {
                    eprintln!("Could not open Aethergate: {e}");
                    std::process::exit(1);
                }
                cx.activate(true);
            });
        }
    }
    ExitCode::SUCCESS
}
