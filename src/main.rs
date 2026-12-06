mod bulletin;
mod cli;
mod ui;

use ffxiv_native_launcher::core::{
    Edition, LaunchMode, LauncherConfig, build_command, is_boot, is_setup,
};
use gpui::{prelude::*, *};
use std::{
    path::{Path, PathBuf},
    process::ExitCode,
    sync::Arc,
};

const NAME: &str = "Aethergate · FINAL FANTASY XIV Launcher";
const HELP: &str = "Aethergate — unofficial Linux launcher for FINAL FANTASY XIV\n\nUsage: ffxiv-native-launcher [OPTION]\n  (no option)   Open the native launcher\n  --offline     Open without fetching Lodestone news\n  --launch      Start the saved play route without opening the UI\n  --version     Print version\n  --help        Show this help";

#[derive(Copy, Clone, PartialEq, Eq)]
enum Page {
    Home,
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
    feed_error: Option<String>,
    message: String,
    alert: bool,
    busy: bool,
    hero: Arc<Image>,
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
            Ok(cfg) => (cfg, "Choose your edition, then press Play.".into(), false),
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
            feed_error: None,
            message,
            alert,
            busy: false,
            hero: embedded(include_bytes!("../assets/realm.png")),
            emblem: embedded(include_bytes!("../assets/crystal.png")),
            root_focus,
        };
        if !offline {
            view.refresh(cx);
        }
        view
    }
    fn refresh(&mut self, cx: &mut Context<Self>) {
        if self.offline || self.loading {
            return;
        }
        self.loading = true;
        let job = cx.background_executor().spawn(async { bulletin::fetch() });
        cx.spawn(async move |view, cx| {
            let result = job.await;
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
                self.cfg = next;
                self.status("Settings saved.", false, cx);
            }
            Err(e) => self.status(format!("Settings not saved: {e}"), true, cx),
        }
    }
    fn navigate(&mut self, page: Page, cx: &mut Context<Self>) {
        self.page = page;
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
                    let _=view.update(cx,|s,cx|{ s.busy=false; match result {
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
                let bounds = Bounds::centered(None, size(px(1080.), px(648.)), cx);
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
