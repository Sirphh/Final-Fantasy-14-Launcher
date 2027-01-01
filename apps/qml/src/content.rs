//! Adapts the shared public feeds to Qt. Only local image handles and links
//! validated by the core cross the bridge.
mod characters;
mod notes;
mod profile;

use std::{collections::HashMap, time::Instant};

use aethergate_core::{
    bulletin,
    date::Date,
    lodestone::{self, Availability, DataCenter},
    worlds::WorldFeed,
};
use serde_json::{Value, json};

use crate::{
    Model,
    images::{self, Image},
};

#[derive(Default)]
pub(crate) struct Content {
    pub(super) dirty: bool,
    displayed_age: Option<u64>,
    feed: bulletin::Feed,
    thumbnails: HashMap<String, Image>,
    thumbnails_loading: bool,
    promotions: lodestone::Promotions<Image>,
    promotions_loading: bool,
    notes: notes::Notes,
    worlds: WorldFeed,
    reveal_pin: bool,
    characters: characters::Directory,
}

impl Model {
    pub(crate) fn start_content(&mut self) {
        self.content.dirty = true;
        self.content.notes.start();
        self.load_directory();
        self.refresh_news();
        self.refresh_promotions();
        self.refresh_worlds();
    }

    /// `active` says that the player is using this window.
    pub(crate) fn content_tick(&mut self, active: bool) {
        let age = self.content.worlds.age_minutes(Instant::now());
        if age != self.content.displayed_age {
            self.content.displayed_age = age;
            self.content.dirty |= self.cfg.pinned_world.is_some();
        }
        let playing = self.launch.session().running() && !active;
        if self.content.worlds.refresh_due(playing) {
            self.refresh_worlds();
        }
    }

    fn refresh_news(&mut self) {
        if !self.content.feed.begin() {
            return;
        }
        let offline = self.offline;
        self.work(
            move || bulletin::fetch(offline),
            move |m, result| {
                m.content.dirty = true;
                let batch = m.content.feed.finish(result, offline);
                m.content
                    .thumbnails
                    .retain(|url, _| m.content.feed.stories.iter().any(|story| story.url == *url));
                if let Some((revision, stories)) = batch {
                    m.content.thumbnails_loading = true;
                    m.work(
                        move || {
                            lodestone::thumbnails(&stories)
                                .into_iter()
                                .map(|(url, image)| (url, images::put(image)))
                                .collect()
                        },
                        move |m, images| {
                            if m.content.feed.is_current(revision) {
                                m.content.thumbnails_loading = false;
                                m.content.thumbnails = images;
                                m.content.dirty = true;
                            }
                        },
                    );
                }
            },
        );
    }

    fn refresh_promotions(&mut self) {
        if self.content.promotions_loading {
            return;
        }
        self.content.promotions_loading = true;
        self.content.notes.forget_closed();
        let offline = self.offline;
        self.work(
            move || lodestone::promotions(offline).map_art(images::put),
            |m, result| {
                m.content.dirty = true;
                m.content.promotions_loading = false;
                m.content.promotions.refresh(result);
            },
        );
    }

    fn refresh_worlds(&mut self) {
        if self.content.worlds.begin(self.offline) {
            self.content.dirty = true;
            self.work(lodestone::worlds, |m, result| {
                m.content.dirty = true;
                m.content.worlds.finish(result, Instant::now());
                if m.content.reveal_pin {
                    m.reveal_pin();
                }
            });
        }
    }

    fn reveal_pin(&mut self) {
        let worlds = &mut self.content.worlds;
        if let Some(name) = &self.cfg.pinned_world
            && let Some((region, _)) = worlds.find(name)
        {
            worlds.selected = region;
            self.content.reveal_pin = false;
            self.effects.push(("revealWorld", name.clone()));
        } else {
            self.content.reveal_pin = worlds.loading;
        }
    }

    pub(crate) fn content_command(&mut self, action: &str, value: &str) {
        self.content.dirty = true;
        match action {
            "content.news" if !self.offline => {
                self.refresh_news();
                self.refresh_promotions();
            }
            "content.patches" if !self.offline => self.refresh_promotions(),
            "content.worlds" => self.refresh_worlds(),
            "content.revealPin" => self.reveal_pin(),
            "content.region" => {
                let worlds = &mut self.content.worlds;
                if let Some(index) = worlds.regions.iter().position(|r| r.name == value) {
                    self.content.reveal_pin = false;
                    worlds.selected = index;
                }
            }
            "content.pin" if self.can_edit() => {
                if value.is_empty() || self.content.worlds.find(value).is_some() {
                    let pin = (!value.is_empty()).then(|| value.to_owned());
                    self.edit(
                        move |cfg| cfg.pinned_world = pin,
                        |m| m.content.reveal_pin = false,
                    );
                }
            }
            _ => self.character_command(action, value),
        }
    }

    // Avoid rebuilding potentially large profile and world lists on patch
    // progress, process scans, launcher update samples and idle timer ticks.
    pub(crate) fn take_content_view(&mut self) -> Option<Value> {
        std::mem::take(&mut self.content.dirty).then(|| self.content_view())
    }

    fn content_view(&self) -> Value {
        let c = &self.content;
        let stories: Vec<_> = c
            .feed
            .stories
            .iter()
            .map(|s| {
                let image = c.thumbnails.get(&s.url).map(Image::url);
                let day = Date::parse(&s.date);
                json!({
                    "title": s.title, "category": s.category_label(), "url": s.url, "date": s.date,
                    "day": day.map(Date::short).unwrap_or_default(),
                    "fullDate": day.map(Date::long).unwrap_or_default(),
                    // Topics keep a place for their banners while those load.
                    "banner": image.is_some() || c.thumbnails_loading && s.category == "Topics",
                    "image": image.unwrap_or_default(),
                })
            })
            .collect();
        let features: Vec<_> = c.promotions.features.iter().map(|f| json!({
            "category": f.category, "title": f.title, "url": f.url, "fullBleed": f.full_bleed,
            "image": f.art.as_ref().map(Image::url).unwrap_or_default(),
        })).collect();
        let patches: Vec<_> = c
            .promotions
            .patches
            .iter()
            .map(|p| json!({"title": p.title, "url": p.url}))
            .collect();
        let worlds = &c.worlds;
        let region = worlds.regions.get(worlds.selected);
        let centers: Vec<_> = region
            .into_iter()
            .flat_map(|r| &r.centers)
            .map(center_view)
            .collect();
        let pin = self.cfg.pinned_world.as_deref();
        let pin_region = pin
            .and_then(|name| worlds.find(name))
            .map(|(index, _)| &worlds.regions[index].name);
        json!({
            "stories": stories, "newsNotice": c.news_notice(self.offline), "newsLoading": c.feed.loading,
            "newsFailed": c.feed.failed && !c.feed.loading && !self.offline,
            "features": features, "patches": patches, "patchNotice": c.patch_notice(self.offline),
            "patchesSaved": c.promotions.cached,
            "promotionsLoading": c.promotions_loading, "archiveUrl": lodestone::PATCHES,
            "worldsUrl": lodestone::WORLDS, "worldsLoading": worlds.loading, "stale": worlds.failed,
            "worldNotice": c.world_notice(self.offline),
            "regions": worlds.regions.iter().map(|r| &r.name).collect::<Vec<_>>(),
            "region": region.map(|r| &r.name), "centers": centers,
            "pinned": pinned_status(worlds, pin, self.offline, Instant::now()), "pinRegion": pin_region,
            "character": c.characters.view(&self.cfg.characters),
            "primary": c.characters.primary(&self.cfg.characters),
            "showOnHome": self.cfg.characters.show_on_home,
        })
    }
}

impl Content {
    fn news_notice(&self, offline: bool) -> &'static str {
        let empty = self.feed.stories.is_empty();
        match () {
            _ if offline && empty => "Offline mode · Lodestone news is paused.",
            _ if offline => "Offline · Saved headlines",
            _ if self.feed.loading && empty => "Loading Lodestone news…",
            _ if self.feed.loading => "Refreshing…",
            _ if self.feed.failed && empty => "Lodestone news is unavailable.",
            _ if self.feed.failed => "Refresh failed · Saved headlines",
            _ => "",
        }
    }

    fn patch_notice(&self, offline: bool) -> &'static str {
        let empty = self.promotions.patches.is_empty();
        match () {
            _ if self.promotions_loading => "Loading patch notes…",
            _ if offline && empty => "Offline · No saved patch notes.",
            _ if empty => "The Lodestone patch archive is unavailable.",
            _ if offline => "Offline · Saved patch notes",
            _ if self.promotions.cached => "Refresh failed · Saved patch notes",
            _ => "Latest patch series on the Lodestone",
        }
    }

    fn world_notice(&self, offline: bool) -> &'static str {
        let empty = self.worlds.regions.is_empty();
        match () {
            _ if offline => "Offline mode · live status is paused",
            _ if self.worlds.loading => "Checking Lodestone…",
            _ if self.worlds.failed && empty => "World status is currently unavailable",
            _ if self.worlds.failed => "Last known · refresh failed",
            _ if empty => "Waiting for Lodestone status",
            _ => "The Lodestone · refreshes every 3 min",
        }
    }
}

fn pinned_status(worlds: &WorldFeed, pin: Option<&str>, offline: bool, now: Instant) -> Value {
    let status = pin.and_then(|name| worlds.status(name, offline, now));
    let (label, color) = availability(
        status
            .as_ref()
            .map_or(Availability::Unknown, |s| s.availability),
    );
    let checked = status.map(|status| {
        let prefix = if status.last_known {
            "Last known · "
        } else {
            ""
        };
        format!("{prefix}checked {} min ago", status.minutes)
    });
    json!({"status": label, "color": color, "checked": checked.unwrap_or_default()})
}

/// A label and the palette color that goes with it.
fn availability(status: Availability) -> (&'static str, &'static str) {
    match status {
        Availability::Online => ("Online", "online"),
        Availability::PartialMaintenance => ("Partial maintenance", "caution"),
        Availability::Maintenance => ("Maintenance", "alert"),
        Availability::Unknown => ("Status unavailable", "muted"),
    }
}

fn center_view(center: &DataCenter) -> Value {
    let count = center.worlds.len();
    let online = center
        .worlds
        .iter()
        .filter(|w| w.availability == Availability::Online)
        .count();
    let unknown = center
        .worlds
        .iter()
        .filter(|w| w.availability == Availability::Unknown)
        .count();
    let (summary, color) = if unknown == count {
        ("Status unknown".into(), "muted")
    } else if online == count {
        (format!("{online}/{count} online"), "online")
    } else if online + unknown == count {
        (format!("{online}/{count} confirmed online"), "muted")
    } else {
        (format!("{online}/{count} online"), "caution")
    };
    let worlds: Vec<_> = center
        .worlds
        .iter()
        .map(|w| {
            let (status, color) = availability(w.availability);
            let creation = w.character_creation.map(|open| {
                if open {
                    "New characters open"
                } else {
                    "New characters restricted"
                }
            });
            let details = [w.classification.as_deref(), creation]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(" · ");
            json!({"name": w.name, "status": status, "color": color, "details": details})
        })
        .collect();
    json!({"name": center.name, "summary": summary, "color": color, "worlds": worlds})
}
