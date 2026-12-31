use std::{
    collections::HashMap,
    iter,
    sync::Arc,
    thread,
    time::{Duration, Instant},
};

use aethergate_core::{
    Characters,
    lodestone::character::{
        Failure, Id, Identity, Profile, Query, Request, Service, Update, profile_url,
    },
};
use async_channel::WeakSender;
use serde_json::{Value, json};

use super::profile;
use crate::{
    Model,
    images::{self, Image},
};

#[derive(Default)]
pub(super) struct Directory {
    service: Arc<Service>,
    entries: HashMap<Id, (Identity, Option<Image>)>,
    opened: Option<Id>,
    discovering: bool,
    results: Option<Vec<Identity>>,
    profile: Option<Box<Profile>>,
    images: HashMap<String, Image>,
    cached: bool,
    loading: Option<&'static str>,
    notice: Option<&'static str>,
    generation: u64,
    request: Option<WeakSender<Update<Image>>>,
}

impl Drop for Directory {
    fn drop(&mut self) {
        self.cancel();
    }
}

impl Directory {
    fn cancel(&mut self) {
        // Closing the channel tells Service to stop issuing requests. Already
        // queued Qt callbacks are discarded by checking the generation.
        self.generation = self.generation.wrapping_add(1);
        if let Some(tx) = self.request.take().and_then(|tx| tx.upgrade()) {
            tx.close();
        }
        self.loading = None;
    }

    fn reset(&mut self, opened: Option<Id>) {
        self.cancel();
        self.opened = opened;
        self.discovering = opened.is_none();
        self.results = None;
        self.profile = None;
        self.images.clear();
        self.cached = false;
        self.notice = None;
    }

    fn receive(&mut self, generation: u64, update: Update<Image>) {
        if self.generation != generation {
            return;
        }
        match update {
            Update::Profile(profile, cached) => {
                let person = &profile.character;
                let avatar = person
                    .avatar
                    .as_ref()
                    .and_then(|a| self.images.get(a))
                    .cloned();
                self.entries.insert(person.id, (person.clone(), avatar));
                self.profile = Some(profile);
                self.cached = cached;
            }
            Update::Preview(profile) => self.profile = Some(profile),
            Update::Results(results) => self.results = Some(results),
            Update::Image(url, image) => {
                for (person, avatar) in self.entries.values_mut() {
                    if person.avatar.as_ref() == Some(&url) {
                        avatar.clone_from(&image);
                    }
                }
                if let Some(image) = image {
                    self.images.insert(url, image);
                } else {
                    self.images.remove(&url);
                }
            }
            Update::Notice(message) => self.notice = Some(message),
            Update::Stage(loading) => self.loading = Some(loading),
        }
    }

    fn finish(&mut self, generation: u64, target: Option<Id>, result: Result<(), Failure>) {
        if self.generation != generation {
            return;
        }
        self.request = None;
        self.loading = None;
        if let Err(error) = result {
            if let Some(id) = target
                && matches!(error, Failure::Private | Failure::Missing)
            {
                self.entries.remove(&id);
                self.profile = None;
                self.images.clear();
            }
            self.cached = true;
            self.notice = Some(error.message());
        }
    }

    fn entry(&self, id: Id) -> Option<Value> {
        let (person, image) = self.entries.get(&id)?;
        Some(profile::identity(person, image.as_ref()))
    }

    pub(super) fn primary(&self, chars: &Characters) -> Option<Value> {
        chars
            .primary()
            .filter(|_| chars.show_on_home)
            .and_then(|id| self.entry(id))
    }

    pub(super) fn view(&self, chars: &Characters) -> Value {
        let saved: Vec<_> = chars.saved.iter().map(|&id| {
            self.entry(id).unwrap_or_else(|| json!({
                "id": id.to_string(), "name": format!("Lodestone #{id}"), "world": "Not cached", "image": "",
            }))
        }).collect();
        let results = self.results.as_ref().map(|rows| {
            rows.iter()
                .map(|p| {
                    json!({
                        "id": p.id.to_string(), "name": p.name, "world": p.world,
                    })
                })
                .collect::<Vec<_>>()
        });
        let profile = self
            .profile
            .as_ref()
            .map(|p| profile::view(p, &self.images, self.discovering, self.loading.is_some()));
        json!({
            "saved": saved, "current": chars.current().map(|id| id.to_string()),
            "url": chars.current().map(profile_url), "discovering": self.discovering || chars.current().is_none(),
            "results": results, "profile": profile, "cached": self.cached,
            "notice": self.notice, "loading": self.loading,
        })
    }
}

impl Model {
    pub(super) fn load_directory(&mut self) {
        let saved = self.cfg.characters.saved.clone();
        if saved.is_empty() {
            return;
        }
        let service = self.content.characters.service.clone();
        let generation = self.content.characters.generation;
        self.work(
            move || {
                saved
                    .into_iter()
                    .filter_map(|id| {
                        let (person, image) = service.summary(id)?;
                        Some((id, (person, image.map(images::put))))
                    })
                    .collect::<Vec<_>>()
            },
            move |m, entries| {
                let state = &mut m.content.characters;
                m.content.dirty = true;
                for (id, entry) in entries {
                    if m.cfg.characters.saved.contains(&id)
                        && !(state.generation != generation && state.opened == Some(id))
                    {
                        state.entries.entry(id).or_insert(entry);
                    }
                }
            },
        );
    }

    fn character_request(&mut self, request: Request) {
        let sender = self.sender();
        let state = &mut self.content.characters;
        state.cancel();
        let generation = state.generation;
        let target = match &request {
            Request::Open { id, .. } | Request::Find(Query::Preview(id)) => Some(*id),
            _ => None,
        };
        state.loading = Some(match request {
            Request::Find(Query::Search { .. }) => "Searching Lodestone…",
            Request::Open { refresh: true, .. } => "Refreshing profile…",
            _ => "Loading profile…",
        });
        state.notice = None;
        let service = state.service.clone();
        let (tx, rx) = async_channel::bounded(64);
        state.request = Some(tx.downgrade());
        self.work(
            move || {
                thread::scope(|scope| {
                    // Drain concurrently, and join the drain before posting finish.
                    scope.spawn(move || {
                        // A profile has about 60 pictures, and each change builds its lists
                        // again. The network delivers them one by one, so show a few at once.
                        let mut slow = false;
                        let mut waiting = Instant::now();
                        while let Ok(update) = rx.recv_blocking() {
                            let mut updates = vec![update];
                            if matches!(updates[0], Update::Image(..)) {
                                slow |= waiting.elapsed() > Duration::from_millis(20);
                                if slow {
                                    thread::sleep(Duration::from_millis(250));
                                    updates.extend(iter::from_fn(|| rx.try_recv().ok()));
                                }
                            }
                            if !sender.post(move |m| {
                                m.content.dirty = true;
                                for update in updates {
                                    m.content.characters.receive(generation, update);
                                }
                            }) {
                                break;
                            }
                            waiting = Instant::now();
                        }
                    });
                    service.run_with_images(request, tx, images::put)
                })
            },
            move |m, result| {
                m.content.dirty = true;
                m.content.characters.finish(generation, target, result)
            },
        );
    }

    fn open_character(&mut self, refresh: bool) {
        let id = self.cfg.characters.current();
        let state = &mut self.content.characters;
        if !refresh {
            if id.is_some() && state.opened == id && state.loading.is_some() {
                return;
            }
            state.reset(id);
        }
        if let Some(id) = id {
            self.character_request(Request::Open {
                id,
                offline: self.offline,
                refresh,
            });
        }
    }

    fn select_character(&mut self, id: Id) {
        if self.cfg.characters.current() == Some(id) {
            self.open_character(false);
        } else if self.cfg.characters.saved.contains(&id) && self.can_edit() {
            self.edit(
                move |cfg| cfg.characters.selected = Some(id),
                |m| m.open_character(false),
            );
        }
    }

    fn save_character(&mut self, id: Id) {
        let state = &self.content.characters;
        if !state.discovering || state.profile.as_ref().map(|p| p.character.id) != Some(id) {
            return;
        }
        if self.cfg.characters.saved.contains(&id) {
            self.select_character(id);
            return;
        }
        let generation = state.generation;
        self.edit(
            move |cfg| cfg.characters.add(id),
            move |m| {
                let state = &mut m.content.characters;
                // A new search may have started while the checked save ran.
                if state.generation == generation
                    && let Some(profile) = state.profile.take()
                {
                    state.discovering = false;
                    state.opened = Some(id);
                    state.results = None;
                    state.receive(generation, Update::Profile(profile.clone(), false));
                    m.character_request(Request::Add(profile));
                }
            },
        );
    }

    fn remove_character(&mut self, id: Id) {
        self.edit(
            move |cfg| cfg.characters.remove(id),
            move |m| {
                let state = &mut m.content.characters;
                state.entries.remove(&id);
                state.reset(None);
                let service = state.service.clone();
                m.work(move || service.forget(id), |_, ()| {});
                m.open_character(false);
            },
        );
    }

    pub(super) fn character_command(&mut self, action: &str, value: &str) {
        let state = &mut self.content.characters;
        let can_search = !self.offline && state.discovering && state.loading.is_none();
        match action {
            "content.open" => self.open_character(false),
            "content.discover" if !self.offline => state.reset(None),
            "content.search" if can_search => {
                let Ok([input, world]) = serde_json::from_str::<[String; 2]>(value) else {
                    return;
                };
                state.reset(None);
                match Query::parse(&input, self.content.worlds.canonical_name(&world)) {
                    Ok(query) => self.character_request(Request::Find(query)),
                    Err(message) => state.notice = Some(message),
                }
            }
            "content.preview" if can_search => {
                if let Ok(id) = value.parse()
                    && state
                        .results
                        .as_ref()
                        .is_some_and(|rows| rows.iter().any(|p| p.id == id))
                {
                    state.profile = None;
                    state.images.clear();
                    self.character_request(Request::Find(Query::Preview(id)));
                }
            }
            "content.refresh" if !self.offline && !state.discovering && state.loading.is_none() => {
                self.open_character(true);
            }
            "content.showOnHome" if self.can_edit() => {
                if let Ok(enabled) = value.parse() {
                    self.edit(move |cfg| cfg.characters.show_on_home = enabled, |_| {});
                }
            }
            _ => {
                let Ok(id) = value.parse::<Id>() else { return };
                match action {
                    "content.select" => self.select_character(id),
                    "content.save" if self.can_edit() && !self.offline => self.save_character(id),
                    "content.primary"
                        if self.can_edit() && self.cfg.characters.saved.contains(&id) =>
                    {
                        self.edit(move |cfg| cfg.characters.make_primary(id), |_| {});
                    }
                    "content.remove"
                        if self.can_edit() && self.cfg.characters.current() == Some(id) =>
                    {
                        self.remove_character(id);
                    }
                    _ => {}
                }
            }
        }
    }
}
