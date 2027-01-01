use crate::{Closing, Model, images};
use aethergate_core::{
    Artwork, Edition, LauncherConfig, SteamClient,
    artwork::{self, Accent, Scrim},
    interface::Interface,
    resolve_program,
    session::Session,
    setup::{self, Engine, PathField},
};
use futures_lite::future::block_on;
use serde_json::{Value, json};
use std::{collections::VecDeque, path::PathBuf};

type Change = Box<dyn FnOnce(&mut LauncherConfig) -> Result<Option<Custom>, String> + Send>;
type After = Box<dyn FnOnce(&mut Model) + Send>;

/// The player's own picture.
struct Custom {
    image: images::Image,
    accent: Accent,
}

impl From<artwork::Custom> for Custom {
    fn from(custom: artwork::Custom) -> Self {
        Self {
            image: images::put(custom.pixels),
            accent: custom.accent,
        }
    }
}

#[derive(Default)]
pub(super) struct Settings {
    pub(super) has_config: bool,
    active: bool,
    edits: VecDeque<(Change, After)>,
    art: Option<Custom>,
    art_error: String,
    art_revision: u64,
}

impl Model {
    pub(crate) fn writing(&self) -> bool {
        self.settings.active || !self.settings.edits.is_empty()
    }

    pub(crate) fn can_edit(&self) -> bool {
        !self.setup_busy()
            && !self.wizard_open()
            && !self.play.integrated
            && self.launch.session() != Session::StartingLauncher
            && self.closing.is_none()
    }

    pub(crate) fn edit(
        &mut self,
        change: impl FnOnce(&mut LauncherConfig) + Send + 'static,
        after: impl FnOnce(&mut Model) + Send + 'static,
    ) {
        self.queue_edit(
            Box::new(move |cfg| {
                change(cfg);
                Ok(None)
            }),
            Box::new(after),
        );
    }

    fn queue_edit(&mut self, change: Change, after: After) {
        if !self.can_edit() {
            return;
        }
        self.settings.edits.push_back((change, after));
        self.save_next();
    }

    fn save_next(&mut self) {
        if self.settings.active {
            return;
        }
        let Some((change, after)) = self.settings.edits.pop_front() else {
            return;
        };
        self.settings.active = true;
        // Capture the last committed snapshot only when the edit reaches the
        // head of the queue. Validation and decoding are ordered with writes.
        let original = self.settings.has_config.then(|| self.cfg.clone());
        self.work(
            move || {
                let mut draft = original.clone().unwrap_or_default();
                let art = change(&mut draft)?;
                block_on(setup::save(original, draft))
                    .map(|next| (next, art))
                    .map_err(|e| format!("Settings not saved: {e}"))
            },
            move |m, result| {
                m.settings.active = false;
                match result {
                    Ok((next, art)) => {
                        m.commit(next, art);
                        after(m);
                    }
                    Err(error) => {
                        m.record("Settings write failed");
                        m.status(error, true);
                    }
                }
                m.save_next();
            },
        );
    }

    pub(crate) fn apply_config(&mut self, next: LauncherConfig) {
        self.commit(next, None);
    }

    fn commit(&mut self, next: LauncherConfig, art: Option<Custom>) {
        let route_changed = next.route_changed(&self.cfg);
        let pinned = next.pinned_world != self.cfg.pinned_world;
        let reload = next.custom_artwork != self.cfg.custom_artwork;
        self.content.dirty |= pinned || next.characters != self.cfg.characters;
        self.cfg = next;
        self.settings.has_config = true;
        if art.is_some() {
            self.settings.art_revision += 1;
            self.settings.art = art;
            self.settings.art_error.clear();
        } else if reload {
            self.load_artwork();
        }
        if pinned && !route_changed {
            return;
        }
        self.launch.settings_saved(route_changed);
        if route_changed {
            self.refresh_installation();
        }
        self.status("Settings saved.", false);
    }

    pub(super) fn load_artwork(&mut self) {
        self.settings.art_revision += 1;
        self.settings.art = None;
        self.settings.art_error.clear();
        let revision = self.settings.art_revision;
        if let Some(path) = self.cfg.custom_artwork.clone() {
            self.work(
                move || artwork::load_custom(&path).map(Custom::from),
                move |m, art| {
                    if m.settings.art_revision == revision {
                        match art {
                            Ok(art) => m.settings.art = Some(art),
                            Err(error) => m.settings.art_error = error,
                        }
                    }
                },
            );
        }
    }

    pub(super) fn preference(&mut self, action: &str, value: &str) {
        if let Some(key) = action.strip_prefix("path.") {
            let field = match key {
                "prefix" => PathField::Prefix,
                "boot" => PathField::Boot,
                "installer" => PathField::Setup,
                "art" => PathField::Artwork,
                _ => return,
            };
            let path = (!value.is_empty()).then(|| PathBuf::from(value));
            self.queue_edit(
                Box::new(move |cfg| {
                    let art = match &path {
                        Some(path) => field.validate(path)?.map(Custom::from),
                        None => None,
                    };
                    field.set(cfg, path);
                    Ok(art)
                }),
                Box::new(|_| {}),
            );
            return;
        }
        let action = action.to_owned();
        let value = value.to_owned();
        self.queue_edit(
            Box::new(move |cfg| {
                preference(cfg, &action, &value)?;
                Ok(None)
            }),
            Box::new(|_| {}),
        );
    }

    pub(super) fn can_switch_interface(&self) -> bool {
        !self.launch.blocks_play() && !self.updates.in_progress()
    }

    pub(super) fn choose_interface(&mut self, name: &str) {
        let interface = match name {
            "Standard" => Interface::Standard,
            "Qt" => Interface::Qt,
            _ => return,
        };
        if !self.can_switch_interface() {
            return;
        }
        self.edit(
            move |cfg| cfg.interface = interface,
            move |m| {
                if interface == Interface::Standard {
                    m.closing = Some(Closing::Switch);
                }
            },
        );
    }

    pub(super) fn settings_view(&self) -> Value {
        let c = &self.cfg;
        let art = self.settings.art.as_ref();
        let path = |field: PathField| {
            field
                .path(c)
                .map(|p| p.to_string_lossy())
                .unwrap_or_default()
        };
        json!({
            "interface":c.interface,
            "interfaceSize":interface_size(c.interface_size),
            "smallestSize":LauncherConfig::SMALLEST_SIZE, "fullSize":LauncherConfig::FULL_SIZE,
            "theme":c.theme, "artwork":c.artwork, "rotate":c.rotate_artwork,
            "picture":c.artwork.unwrap_or_default(),
            "custom":art.map(|art| art.image.url()).unwrap_or_default(),
            "customLook":art.map(|art| look(art.accent, Scrim::STANDARD)),
            "artError":self.settings.art_error,
            "edition":c.edition, "engine": format!("{:?}",Engine::selected(c)),
            "askForAccount":c.ask_for_account,
            "trial":c.trial(), "steamTrial":c.steam_trial, "steamClient":c.steam_client,
            "close":c.close_on_game_start,"minimize":c.minimize_on_game_start,"restore":c.restore_on_game_exit,
            "automatic":c.automatic_update_checks, "pinnedWorld":c.pinned_world.as_deref().unwrap_or_default(),
            "prefix":path(PathField::Prefix),"boot":path(PathField::Boot),
            "installer":path(PathField::Setup),"art":path(PathField::Artwork),
            "steamCommand":c.steam_command.to_string_lossy(),"wineCommand":c.wine_command.to_string_lossy(),
            "companionCommand":c.companion_command.to_string_lossy(),
        })
    }
}

/// The bundled pictures. QML has the files as Qt resources.
pub(super) fn pictures() -> Value {
    let picture = |artwork: &Artwork| {
        let d = artwork.details();
        json!({
            "name":artwork, "file":format!("qrc:/art/{}", d.file),
            "title":d.title, "subtitle":d.subtitle, "url":d.url, "wordmark":d.wordmark,
            "x":d.focus.0, "narrowX":d.narrow_x, "y":d.focus.1,
            "look":look(d.accent, d.scrim),
        })
    };
    Artwork::ALL.iter().map(picture).collect()
}

/// What the window takes from the picture on screen.
fn look(accent: Accent, scrim: Scrim) -> Value {
    let color = |rgb| format!("#{rgb:06x}");
    json!({
        "accent":{"dark":color(accent.dark), "light":color(accent.light)},
        "scrim":{"top":scrim.top, "middle":scrim.middle, "end":scrim.end},
    })
}

fn interface_size(percent: u16) -> u16 {
    percent.clamp(LauncherConfig::SMALLEST_SIZE, LauncherConfig::FULL_SIZE)
}

fn preference(c: &mut LauncherConfig, key: &str, v: &str) -> Result<(), String> {
    let invalid = || "Invalid preference.".to_owned();
    let flag = || v.parse::<bool>().map_err(|_| invalid());
    let executable = |default: PathBuf| {
        if v.is_empty() {
            Ok(default)
        } else {
            resolve_program(v.as_ref())
        }
    };
    match key {
        "theme" => c.theme = serde_json::from_value(json!(v)).map_err(|_| invalid())?,
        "interfaceSize" => c.interface_size = interface_size(v.parse().map_err(|_| invalid())?),
        "artwork" => {
            c.artwork = if v.is_empty() {
                None
            } else {
                Some(serde_json::from_value(json!(v)).map_err(|_| invalid())?)
            };
        }
        "rotate" => c.rotate_artwork = flag()?,
        "close" => c.close_on_game_start = flag()?,
        "minimize" => c.minimize_on_game_start = flag()?,
        "restore" => c.restore_on_game_exit = flag()?,
        "automatic" => c.automatic_update_checks = flag()?,
        "edition" => {
            c.edition = match v {
                "Steam" => Edition::Steam,
                "Windows" => Edition::Windows,
                _ => return Err(invalid()),
            }
        }
        "trial" => c.set_trial(flag()?),
        "steamTrial" => c.steam_trial = flag()?,
        // The version menu picks an edition together with its account type.
        "game" => {
            let (edition, trial) = v.split_once('/').unwrap_or((v, ""));
            preference(c, "edition", edition)?;
            if !trial.is_empty() {
                preference(c, "trial", trial)?;
            }
        }
        "askForAccount" => c.ask_for_account = flag()?,
        "engine" => match v {
            "Official" => Engine::Official,
            "External" => Engine::External,
            #[cfg(unix)]
            "Integrated" => Engine::Integrated,
            _ => return Err(invalid()),
        }
        .apply(c),
        "steamClient" => {
            c.steam_client = match v {
                "Auto" => SteamClient::Auto,
                "Native" => SteamClient::Native,
                "Flatpak" => SteamClient::Flatpak,
                _ => return Err(invalid()),
            }
        }
        "steamCommand" => c.steam_command = executable(LauncherConfig::default().steam_command)?,
        "wineCommand" => c.wine_command = executable(LauncherConfig::default().wine_command)?,
        "companionCommand" => {
            c.companion_command = executable(LauncherConfig::default().companion_command)?
        }
        _ => return Err(invalid()),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn edition_changes_keep_independent_trials_and_executables() {
        let mut c = LauncherConfig::default();
        preference(&mut c, "trial", "true").unwrap();
        preference(&mut c, "edition", "Windows").unwrap();
        assert!(!c.trial() && c.steam_trial);
        let program = std::env::current_exe().unwrap();
        preference(&mut c, "wineCommand", program.to_str().unwrap()).unwrap();
        assert_eq!(c.wine_command, program);
        for wrong in [file!(), "/does/not/exist", env!("CARGO_MANIFEST_DIR")] {
            let error = preference(&mut c, "wineCommand", wrong).unwrap_err();
            assert!(error.contains(wrong) && c.wine_command == program);
        }
        preference(&mut c, "wineCommand", "").unwrap();
        assert_eq!(c.wine_command, LauncherConfig::default().wine_command);
        assert!(preference(&mut c, "theme", "Unknown").is_err());
    }

    #[test]
    fn the_version_menu_changes_edition_and_account_type_together() {
        let mut c = LauncherConfig::default();
        preference(&mut c, "game", "Steam/true").unwrap();
        assert!(c.edition == Edition::Steam && c.steam_trial && !c.windows_trial);
        preference(&mut c, "game", "Windows").unwrap();
        assert!(c.edition == Edition::Windows && c.steam_trial && !c.windows_trial);
        preference(&mut c, "game", "Windows/true").unwrap();
        preference(&mut c, "game", "Steam/false").unwrap();
        assert!(c.edition == Edition::Steam && !c.steam_trial && c.windows_trial);
        assert!(preference(&mut c, "game", "Console/true").is_err());
        assert!(preference(&mut c, "game", "Steam/maybe").is_err());
    }

    #[test]
    fn every_picture_is_a_resource() {
        let resources = include_str!("../assets.qrc");
        for artwork in Artwork::ALL {
            let file = artwork.details().file;
            let line = format!("<file alias=\"{file}\">../../assets/artwork/{file}</file>");
            assert!(resources.contains(&line), "{file} is not in assets.qrc");
        }
    }

    #[test]
    fn the_interface_size_stays_within_its_bar() {
        let mut c = LauncherConfig::default();
        assert_eq!(c.interface_size, 100);
        for (sent, saved) in [("85", 85), ("5", 70), ("400", 100)] {
            preference(&mut c, "interfaceSize", sent).unwrap();
            assert_eq!(c.interface_size, saved);
        }
        for invalid in ["", "-80", "80.5", "wide"] {
            assert!(preference(&mut c, "interfaceSize", invalid).is_err());
        }
        assert_eq!(c.interface_size, 100);
    }
}
