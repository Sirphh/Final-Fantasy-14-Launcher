use std::{
    collections::HashSet,
    fs,
    io::{self, Write},
    path::PathBuf,
    sync::{Mutex, MutexGuard, OnceLock, PoisonError},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use async_channel::Sender;
use reqwest::{StatusCode, blocking::Client, header::RETRY_AFTER, redirect::Policy};
use sha2::{Digest, Sha256};

use super::*;
use crate::{bulletin::read_body, date, lodestone::decode_artwork};

const HOUR: u64 = 3600;
const PAGE_LIMIT: u64 = 1024 * 1024;
const IMAGE_LIMIT: u64 = 2 * PAGE_LIMIT;

pub enum Request {
    Open {
        id: Id,
        offline: bool,
        refresh: bool,
    },
    Find(Query),
    Add(Box<Profile>),
}

pub enum Update<T = Artwork> {
    Results(Vec<Identity>),
    Preview(Box<Profile>),
    Profile(Box<Profile>, bool),
    Image(String, Option<T>),
    Notice(&'static str),
    Stage(&'static str),
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn fresh(profile: &Profile, time: u64) -> bool {
    let ttl = if profile.incomplete { 300 } else { HOUR };
    !matches!(profile.jobs, Section::Pending)
        && !matches!(profile.achievements, Section::Pending)
        && time
            .checked_sub(profile.updated)
            .is_some_and(|age| age < ttl)
}

fn retry_after(value: Option<&str>) -> Duration {
    let seconds = value.and_then(|text| {
        text.parse::<u64>().ok().or_else(|| {
            let time = u64::try_from(date::from_http(text)?).ok()?;
            Some(time.saturating_sub(now()))
        })
    });
    Duration::from_secs(seconds.unwrap_or(60).clamp(1, 86400))
}

#[derive(Default)]
struct Http {
    client: OnceLock<Result<Client, Failure>>,
    blocked: Mutex<Option<(Instant, Failure)>>,
    last: Mutex<Option<Instant>>,
}

impl Http {
    fn get(&self, url: &str, limit: u64) -> Result<Vec<u8>, Failure> {
        let client = self
            .client
            .get_or_init(|| {
                Client::builder()
                    .user_agent(concat!("Aethergate/", env!("CARGO_PKG_VERSION")))
                    .https_only(true)
                    .redirect(Policy::none())
                    .connect_timeout(Duration::from_secs(4))
                    .timeout(Duration::from_secs(9))
                    .build()
                    .map_err(|_| Failure::Network)
            })
            .as_ref()
            .map_err(|err| *err)?;
        for attempt in 0..2 {
            if let Some((until, error)) = *self.blocked.lock().unwrap()
                && until > Instant::now()
            {
                return Err(error);
            }
            let pause = if url.starts_with(BASE) { 350 } else { 65 };
            let mut last = self.last.lock().unwrap();
            if let Some(start) = *last {
                thread::sleep(Duration::from_millis(pause).saturating_sub(start.elapsed()));
            }
            *last = Some(Instant::now());
            drop(last);
            match client.get(url).send() {
                Ok(response) => match response.status() {
                    StatusCode::OK => {
                        let bytes =
                            read_body(response, limit).map_err(|_| Failure::Unrecognized)?;
                        return Ok(bytes);
                    }
                    StatusCode::FORBIDDEN | StatusCode::UNAUTHORIZED => {
                        return Err(Failure::Private);
                    }
                    StatusCode::NOT_FOUND | StatusCode::GONE => return Err(Failure::Missing),
                    status @ (StatusCode::TOO_MANY_REQUESTS | StatusCode::SERVICE_UNAVAILABLE) => {
                        let error = if status == StatusCode::TOO_MANY_REQUESTS {
                            Failure::Limited
                        } else {
                            Failure::Maintenance
                        };
                        let wait = retry_after(
                            response
                                .headers()
                                .get(RETRY_AFTER)
                                .and_then(|header| header.to_str().ok()),
                        );
                        *self.blocked.lock().unwrap() = Some((Instant::now() + wait, error));
                        return Err(error);
                    }
                    status if status.is_server_error() => {}
                    _ => return Err(Failure::Unrecognized),
                },
                Err(error) if !error.is_timeout() && !error.is_connect() => {
                    return Err(Failure::Network);
                }
                Err(_) => {}
            }
            if attempt == 0 {
                thread::sleep(Duration::from_millis(800));
            }
        }
        Err(Failure::Network)
    }
}

struct Cache(Option<PathBuf>);

impl Default for Cache {
    fn default() -> Self {
        Self(crate::files::cache_root().map(|path| path.join("characters/v1")))
    }
}

fn image_key(url: &str) -> String {
    format!("{:x}.img", Sha256::digest(url.as_bytes()))
}

impl Cache {
    fn read(&self, key: &str, limit: u64, ttl: Option<Duration>) -> Option<Vec<u8>> {
        let path = self.0.as_ref()?.join(key);
        let file = crate::files::open_cache(path).ok()?;
        let metadata = file.metadata().ok()?;
        if !metadata.is_file() || metadata.len() > limit {
            return None;
        }
        if let Some(ttl) = ttl
            && metadata.modified().ok()?.elapsed().ok()? >= ttl
        {
            return None;
        }
        read_body(file, limit).ok()
    }

    fn write(&self, key: &str, bytes: &[u8]) -> io::Result<()> {
        let root = self
            .0
            .as_ref()
            .ok_or_else(|| io::Error::other("No cache directory"))?;
        let mut directory = fs::DirBuilder::new();
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut directory, 0o700);
        directory.recursive(true).create(root)?;
        let mut file = tempfile::NamedTempFile::new_in(root)?;
        file.write_all(bytes)?;
        file.persist(root.join(key))?;
        Ok(())
    }

    fn profile(&self, id: Id) -> Option<Profile> {
        let profile: Profile =
            serde_json::from_slice(&self.read(&format!("{id}.json"), PAGE_LIMIT, None)?).ok()?;
        (profile.character.id == id).then_some(profile)
    }

    fn save(&self, profile: &Profile) -> io::Result<()> {
        let id = profile.character.id;
        let previous = self.profile(id);
        self.write(&format!("{id}.json"), &serde_json::to_vec(profile)?)?;
        if let Some(old) = previous {
            self.remove_pictures(&old, Some(profile));
        }
        Ok(())
    }

    fn remove_pictures(&self, old: &Profile, keep: Option<&Profile>) {
        let Some(root) = &self.0 else { return };
        for url in old.character.avatar.iter().chain(&old.portrait) {
            if !keep.is_some_and(|profile| {
                profile.character.avatar.as_ref() == Some(url)
                    || profile.portrait.as_ref() == Some(url)
            }) {
                let _ = fs::remove_file(root.join(image_key(url)));
            }
        }
    }

    fn prune(&self) {
        let Some(entries) = self.0.as_ref().and_then(|root| fs::read_dir(root).ok()) else {
            return;
        };
        let mut images: Vec<_> = entries
            .flatten()
            .filter_map(|entry| {
                let path = entry.path();
                if path.extension()? != "img" {
                    return None;
                }
                let metadata = entry.metadata().ok()?;
                Some((metadata.modified().ok()?, metadata.len(), path))
            })
            .collect();
        images.sort_unstable_by_key(|(time, ..)| std::cmp::Reverse(*time));
        let mut size = 0;
        for (_, bytes, path) in images {
            size += bytes;
            if size > 64 * PAGE_LIMIT {
                let _ = fs::remove_file(path);
            }
        }
    }
}

type Fetch = dyn Fn(&str, u64) -> Result<Vec<u8>, Failure> + Send + Sync;

pub struct Service {
    cache: Cache,
    fetch: Box<Fetch>,
    active: Mutex<()>,
}

impl Default for Service {
    fn default() -> Self {
        let http = Http::default();
        Self {
            cache: Cache::default(),
            fetch: Box::new(move |url, limit| http.get(url, limit)),
            active: Mutex::new(()),
        }
    }
}

impl Service {
    pub fn summary(&self, id: Id) -> Option<(Identity, Option<Artwork>)> {
        let character = self.cache.profile(id)?.character;
        let image = character.avatar.as_ref().and_then(|url| {
            decode_artwork(self.cache.read(&image_key(url), IMAGE_LIMIT, None)?, 96)
        });
        Some((character, image))
    }

    pub fn forget(&self, id: Id) {
        let _turn = self.turn();
        self.clear(id);
    }

    /// One request at a time. The lock holds no data that a panic could leave half done.
    fn turn(&self) -> MutexGuard<'_, ()> {
        self.active.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn clear(&self, id: Id) {
        if let Some(root) = &self.cache.0 {
            if let Some(profile) = self.cache.profile(id) {
                self.cache.remove_pictures(&profile, None);
            }
            let _ = fs::remove_file(root.join(format!("{id}.json")));
        }
    }

    /// Run on a worker thread. Dropping the receiver stops further requests.
    pub fn run(&self, request: Request, tx: Sender<Update>) -> Result<(), Failure> {
        self.run_with_images(request, tx, std::convert::identity)
    }

    /// Convert decoded RGBA images on the same worker before emitting them.
    pub fn run_with_images<T>(
        &self,
        request: Request,
        tx: Sender<Update<T>>,
        convert: fn(Artwork) -> T,
    ) -> Result<(), Failure> {
        let mut load = Load::new(self, tx, convert);
        let _turn = match (self.active.try_lock(), &request) {
            (Ok(turn), _) => turn,
            (_, Request::Open { id, refresh, .. }) if !refresh => {
                // An earlier request can wait for the Lodestone for many seconds.
                if let Some(saved) = self.cache.profile(*id) {
                    load.send(Update::Profile(Box::new(saved.clone()), true));
                    load.pictures(&saved, false, false);
                    load.images.clear();
                }
                self.turn()
            }
            _ => self.turn(),
        };
        if load.tx.is_closed() {
            return Ok(());
        }
        let mut profile = match request {
            Request::Find(Query::Search { name, world }) => {
                let bytes = (self.fetch)(search_url(&name, &world).as_str(), PAGE_LIMIT)?;
                load.send(Update::Results(parse::search(&bytes, &world)?));
                return Ok(());
            }
            Request::Find(Query::Preview(id)) => {
                let profile = self.download(id)?;
                load.send(Update::Preview(Box::new(profile.clone())));
                load.pictures(&profile, true, true);
                self.cache.prune();
                return Ok(());
            }
            Request::Open {
                id,
                offline,
                refresh,
            } => {
                if !refresh && let Some(cached) = self.cache.profile(id) {
                    load.send(Update::Profile(Box::new(cached.clone()), true));
                    let current = fresh(&cached, now());
                    load.pictures(&cached, !offline && current, false);
                    if offline || current {
                        if !offline {
                            load.notices();
                            self.cache.prune();
                        }
                        return Ok(());
                    }
                    load.images.clear();
                }
                if offline {
                    return Err(Failure::Offline);
                }
                if load.tx.is_closed() {
                    return Ok(());
                }
                self.download(id)?
            }
            Request::Add(profile) => *profile,
        };
        if !load.tx.is_closed() {
            load.complete(&mut profile);
        }
        Ok(())
    }

    fn download(&self, id: Id) -> Result<Profile, Failure> {
        let result = (self.fetch)(&profile_url(id), PAGE_LIMIT)
            .and_then(|bytes| parse::profile(id, &bytes, now()));
        if matches!(result, Err(Failure::Private | Failure::Missing)) {
            self.clear(id);
        }
        result
    }
}

struct Load<'a, Image> {
    service: &'a Service,
    tx: Sender<Update<Image>>,
    convert: fn(Artwork) -> Image,
    images: HashSet<String>,
    interrupted: Option<Failure>,
    image_error: Option<Failure>,
    cache_failed: bool,
}

impl<'a, Image> Load<'a, Image> {
    fn new(service: &'a Service, tx: Sender<Update<Image>>, convert: fn(Artwork) -> Image) -> Self {
        Self {
            service,
            tx,
            convert,
            images: HashSet::new(),
            interrupted: None,
            image_error: None,
            cache_failed: false,
        }
    }

    fn send(&self, update: Update<Image>) {
        let _ = self.tx.send_blocking(update);
    }

    fn notices(&self) {
        if let Some(error) = self.interrupted.or(self.image_error) {
            self.send(Update::Notice(error.message()));
        } else if self.cache_failed {
            self.send(Update::Notice(
                "Could not save all profile data for offline use.",
            ));
        }
    }

    fn page<T>(
        &mut self,
        url: &str,
        limit: u64,
        parse: impl FnOnce(&[u8]) -> Result<T, Failure>,
    ) -> Result<T, Failure> {
        if self.tx.is_closed() {
            return Err(Failure::Network);
        }
        if let Some(failure) = self.interrupted {
            return Err(failure);
        }
        let result = (self.service.fetch)(url, limit).and_then(|bytes| parse(&bytes));
        if let Err(error @ (Failure::Limited | Failure::Maintenance | Failure::Network)) = result {
            self.interrupted = Some(error);
        }
        result
    }

    fn picture(&mut self, url: &str, online: bool) {
        if self.tx.is_closed()
            || image_url(url).as_deref() != Some(url)
            || !self.images.insert(url.to_owned())
        {
            return;
        }
        let key = image_key(url);
        let width = if url.contains("/f/") { 880 } else { 96 };
        let ttl = online.then_some(Duration::from_secs(30 * 24 * HOUR));
        let cached = |ttl| {
            self.service
                .cache
                .read(&key, IMAGE_LIMIT, ttl)
                .and_then(|bytes| decode_artwork(bytes, width))
        };
        let image = cached(ttl)
            .or_else(|| {
                if !online || self.interrupted.is_some() || self.image_error.is_some() {
                    return None;
                }
                let bytes = match (self.service.fetch)(url, IMAGE_LIMIT) {
                    Ok(bytes) => bytes,
                    Err(error @ (Failure::Limited | Failure::Maintenance | Failure::Network)) => {
                        self.image_error = Some(error);
                        return None;
                    }
                    Err(Failure::Private | Failure::Missing) => {
                        if let Some(root) = &self.service.cache.0 {
                            let _ = fs::remove_file(root.join(&key));
                        }
                        self.send(Update::Image(url.to_owned(), None));
                        return None;
                    }
                    Err(_) => return None,
                };
                let image = decode_artwork(bytes.clone(), width)?;
                self.cache_failed |= self.service.cache.write(&key, &bytes).is_err();
                Some(image)
            })
            .or_else(|| {
                if online && (self.interrupted.is_some() || self.image_error.is_some()) {
                    cached(None)
                } else {
                    None
                }
            });
        if let Some(image) = image {
            self.send(Update::Image(url.to_owned(), Some((self.convert)(image))));
        }
    }

    fn pictures(&mut self, profile: &Profile, online: bool, identity_only: bool) {
        for url in [
            &profile.character.avatar,
            &profile.portrait,
            &profile.active_icon,
            &profile.insignia,
        ]
        .into_iter()
        .flatten()
        .chain(&profile.crest)
        {
            self.picture(url, online);
        }
        if identity_only {
            return;
        }
        for slot in &profile.gear {
            if let Some(url) = slot.item.as_ref().and_then(|item| item.icon.as_ref()) {
                self.picture(url, online);
            }
        }
        if let Section::Public(roles) = &profile.jobs {
            for role in roles {
                for url in role
                    .icon
                    .iter()
                    .chain(role.jobs.iter().filter_map(|job| job.icon.as_ref()))
                {
                    self.picture(url, online);
                }
            }
        }
    }

    fn publish(&mut self, profile: &Profile, previous: &mut Option<Profile>, finished: bool) {
        let restricted = previous.as_ref().is_some_and(|old| {
            matches!(old.jobs, Section::Public(_)) && matches!(profile.jobs, Section::Private)
                || matches!(old.achievements, Section::Public(_))
                    && matches!(profile.achievements, Section::Private)
        });
        if restricted {
            *previous = None;
        } else if self.tx.is_closed() || (!finished && previous.is_some()) {
            return;
        } else if profile.incomplete
            && let Some(cached) = previous.take()
        {
            self.pictures(&cached, false, false);
            self.send(Update::Profile(Box::new(cached), true));
            self.send(Update::Notice(
                "Refresh incomplete. Showing the previous snapshot.",
            ));
            return;
        }
        if self.service.cache.save(profile).is_err() {
            if restricted {
                self.service.clear(profile.character.id);
            }
            self.cache_failed = true;
        }
        self.send(Update::Profile(Box::new(profile.clone()), false));
    }

    fn section<T>(
        &mut self,
        id: Id,
        path: &str,
        parse: impl FnOnce(Id, &[u8]) -> Result<T, Failure>,
    ) -> Section<T> {
        let result = self.page(
            &format!("{}{path}/", profile_url(id)),
            PAGE_LIMIT,
            |bytes| parse(id, bytes),
        );
        match result {
            Ok(value) => Section::Public(value),
            Err(Failure::Private) => Section::Private,
            Err(_) => Section::Unavailable,
        }
    }

    fn complete(&mut self, profile: &mut Profile) {
        let id = profile.character.id;
        let base = profile_url(id);
        let mut previous = self.service.cache.profile(id).filter(|old| !old.incomplete);
        profile.incomplete = true;
        self.publish(profile, &mut previous, false);
        self.send(Update::Stage("Loading jobs and achievements…"));
        self.pictures(profile, true, true);
        if matches!(profile.jobs, Section::Pending) {
            profile.jobs = self.section(id, "class_job", parse::jobs);
            if let Some(job) = profile.active_job() {
                profile.character.job = Some(job.name.clone());
            }
        }
        if matches!(profile.achievements, Section::Pending) {
            profile.achievements = self.section(id, "achievement", parse::achievements);
        }
        if let (Some(company), Some(name)) = (profile.guild_id, &mut profile.guild)
            && let Ok(Some(tag)) = self.page(
                &format!("{BASE}/lodestone/freecompany/{company}/"),
                PAGE_LIMIT,
                |bytes| parse::guild_tag(bytes, name),
            )
        {
            name.push(' ');
            name.push_str(&tag);
        }
        self.publish(profile, &mut previous, false);
        self.send(Update::Stage("Loading equipment…"));
        self.pictures(profile, true, false);
        for slot in &mut profile.gear {
            let url = format!("{base}equipment/tooltip/{}", slot.index);
            if let Ok(item) = self.page(&url, 128 * 1024, parse::item) {
                if let Some(icon) = &item.icon {
                    self.picture(icon, true);
                }
                slot.item = Some(item);
            }
        }
        self.publish(profile, &mut previous, false);
        if let Section::Public(history) = &mut profile.achievements {
            self.send(Update::Stage("Checking achievement totals…"));
            for category in history.categories.iter_mut().take(16) {
                let url = format!("{base}achievement/kind/{}/", category.id);
                match self.page(&url, 3 * PAGE_LIMIT, |bytes| parse::category(id, bytes)) {
                    Ok(progress) => category.progress = Some(progress),
                    Err(Failure::Private) => {
                        profile.achievements = Section::Private;
                        break;
                    }
                    Err(_) => break,
                }
            }
        }
        profile.incomplete = self.interrupted.is_some()
            || matches!(profile.jobs, Section::Unavailable)
            || matches!(profile.achievements, Section::Unavailable)
            || profile.gear.iter().any(|slot| slot.item.is_none());
        self.publish(profile, &mut previous, true);
        self.notices();
        self.service.cache.prune();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };

    const ID: Id = Id::new(42).unwrap();
    const PROFILE: &[u8] = include_bytes!("../../../tests/fixtures/lodestone/profile.html");
    const JOBS: &[u8] = include_bytes!("../../../tests/fixtures/lodestone/jobs.html");
    const ITEM: &[u8] = include_bytes!("../../../tests/fixtures/lodestone/tooltip.html");

    fn open(offline: bool) -> Request {
        Request::Open {
            id: ID,
            offline,
            refresh: false,
        }
    }

    #[test]
    fn preview_add_and_offline_view_follow_only_public_links() {
        let dir = tempfile::tempdir().unwrap();
        let mut service = Service {
            cache: Cache(Some(dir.path().to_owned())),
            active: Mutex::default(),
            fetch: Box::new(|url, _| {
                if url == profile_url(ID) {
                    return Ok(PROFILE.to_vec());
                }
                if url.ends_with("/42/class_job/") {
                    return Ok(JOBS.to_vec());
                }
                if url.ends_with("/42/equipment/tooltip/0") {
                    return Ok(ITEM.to_vec());
                }
                if url.ends_with("/freecompany/9232238498621279985/") {
                    return Ok(br#"<p class="freecompany__text__name">Example &amp; Co.</p><p class="freecompany__text__tag">&laquo;EX&raquo;</p>"#.to_vec());
                }
                assert!(
                    image_url(url).is_some() && !url.contains("/01/item.png"),
                    "unexpected request: {url}"
                );
                Err(Failure::Missing)
            }),
        };
        let (tx, rx) = async_channel::unbounded();
        service
            .run(Request::Find(Query::Preview(ID)), tx.clone())
            .unwrap();
        let Update::Preview(profile) = rx.try_recv().unwrap() else {
            panic!("missing preview")
        };
        assert!(service.summary(ID).is_none());
        service.run(Request::Add(profile), tx).unwrap();
        service.fetch = Box::new(|_, _| panic!("unexpected network request"));
        let (tx, rx) = async_channel::unbounded();
        service.run(open(true), tx).unwrap();
        let Update::Profile(profile, true) = rx.try_recv().unwrap() else {
            panic!("missing snapshot")
        };
        assert!(!profile.incomplete);
        assert_eq!(profile.guild.as_deref(), Some("Example & Co. «EX»"));
        assert_eq!(profile.active_job().unwrap().level, Some(67));
        assert_eq!(profile.gear[0].item.as_ref().unwrap().level, Some(790));
        assert!(matches!(profile.achievements, Section::Private));
    }

    #[test]
    fn a_saved_profile_shows_while_an_earlier_request_waits() {
        let dir = tempfile::tempdir().unwrap();
        let (asked, asks) = async_channel::bounded(1);
        let (release, released) = async_channel::bounded::<()>(1);
        let service = Service {
            cache: Cache(Some(dir.path().to_owned())),
            active: Mutex::default(),
            fetch: Box::new(move |_, _| {
                asked.send_blocking(()).unwrap();
                let _ = released.recv_blocking();
                Err(Failure::Network)
            }),
        };
        let saved = parse::profile(ID, PROFILE, 1).unwrap();
        service.cache.save(&saved).unwrap();
        thread::scope(|scope| {
            let (tx, _rx) = async_channel::unbounded();
            let search = Request::Find(Query::Preview(Id::MIN));
            let slow = scope.spawn(|| service.run(search, tx));
            asks.recv_blocking().unwrap();

            let (tx, rx) = async_channel::unbounded();
            let quick = scope.spawn(|| service.run(open(true), tx));
            let until = Instant::now() + Duration::from_secs(5);
            let mut shown = rx.try_recv();
            while shown.is_err() && Instant::now() < until {
                thread::sleep(Duration::from_millis(5));
                shown = rx.try_recv();
            }
            let waited = !slow.is_finished();
            // Nothing may stay blocked if an assertion fails.
            drop(release);
            assert!(
                matches!(shown, Ok(Update::Profile(profile, true)) if profile.character.id == ID)
            );
            assert!(waited);
            assert_eq!(slow.join().unwrap().unwrap_err(), Failure::Network);
            quick.join().unwrap().unwrap();
        });
    }

    #[test]
    fn interrupted_sections_keep_the_last_complete_snapshot_unless_access_changed() {
        let dir = tempfile::tempdir().unwrap();
        let service = Service {
            cache: Cache(Some(dir.path().to_owned())),
            active: Mutex::default(),
            fetch: Box::new(|url, _| {
                if url == profile_url(ID) {
                    return Ok(PROFILE.to_vec());
                }
                if image_url(url).is_some() {
                    return Err(Failure::Missing);
                }
                if url.ends_with("/42/class_job/") {
                    return Ok(b"<h1>Site Maintenance</h1>".to_vec());
                }
                panic!("requests must stop during maintenance: {url}");
            }),
        };
        let mut old = parse::profile(ID, PROFILE, 1).unwrap();
        old.jobs = Section::Public(parse::jobs(ID, JOBS).unwrap());
        old.gear[0].item = Some(parse::item(ITEM).unwrap());
        service.cache.save(&old).unwrap();
        let (tx, rx) = async_channel::unbounded();
        service.run(open(false), tx.clone()).unwrap();
        assert_eq!(service.cache.profile(ID).unwrap().updated, 1);
        let updates: Vec<_> = std::iter::from_fn(|| rx.try_recv().ok()).collect();
        assert!(
            !updates
                .iter()
                .any(|update| matches!(update, Update::Profile(_, false)))
        );
        assert!(updates.into_iter().any(|update| matches!(update, Update::Notice(message) if message == Failure::Maintenance.message())));
        old.achievements = Section::Public(
            parse::achievements(
                ID,
                include_bytes!("../../../tests/fixtures/lodestone/history.html"),
            )
            .unwrap(),
        );
        service.cache.save(&old).unwrap();
        service.run(open(false), tx).unwrap();
        let latest = service.cache.profile(ID).unwrap();
        assert!(matches!(latest.achievements, Section::Private));
        assert!(latest.incomplete);
        assert!(fresh(&latest, latest.updated + 1));
        assert!(!fresh(&latest, latest.updated + 300));
    }

    #[test]
    fn fresh_and_offline_reads_are_local_and_errors_do_not_destroy_the_last_snapshot() {
        let dir = tempfile::tempdir().unwrap();
        let mut service = Service {
            cache: Cache(Some(dir.path().to_owned())),
            fetch: Box::new(|_, _| panic!("unexpected network request")),
            active: Mutex::default(),
        };
        let mut profile = parse::profile(ID, PROFILE, now()).unwrap();
        profile.jobs = Section::Private;
        profile.character.avatar = None;
        profile.portrait = None;
        profile.active_icon = None;
        profile.insignia = None;
        assert!(!fresh(&profile, profile.updated + HOUR));
        assert!(!fresh(&profile, profile.updated - 1));
        let (tx, rx) = async_channel::unbounded();
        assert_eq!(service.run(open(true), tx.clone()), Err(Failure::Offline));
        service.cache.save(&profile).unwrap();
        service.run(open(false), tx.clone()).unwrap();
        assert!(matches!(rx.try_recv(), Ok(Update::Profile(_, true))));
        profile.updated = 1;
        service.cache.save(&profile).unwrap();
        service.run(open(true), tx.clone()).unwrap();
        assert!(matches!(rx.try_recv(), Ok(Update::Profile(_, true))));
        for failure in [Failure::Network, Failure::Limited, Failure::Maintenance] {
            service.fetch = Box::new(move |_, _| Err(failure));
            assert_eq!(service.run(open(false), tx.clone()), Err(failure));
            assert_eq!(service.cache.profile(ID).unwrap().updated, 1);
        }
        for failure in [Failure::Private, Failure::Missing] {
            service.cache.save(&profile).unwrap();
            service.fetch = Box::new(move |_, _| Err(failure));
            assert_eq!(service.run(open(false), tx.clone()), Err(failure));
            assert!(service.summary(ID).is_none());
        }
        assert_eq!(retry_after(Some("75")), Duration::from_secs(75));
        for unknown in [None, Some("soon")] {
            assert_eq!(retry_after(unknown), Duration::from_secs(60));
        }
        for (date, wait) in [
            ("Sun, 06 Nov 1994 08:49:37 GMT", 1),
            ("Fri, 31 Dec 9999 23:59:59 GMT", 86400),
        ] {
            assert_eq!(retry_after(Some(date)), Duration::from_secs(wait));
        }
    }

    #[test]
    fn expired_images_survive_temporary_failures_but_not_access_denials() {
        let dir = tempfile::tempdir().unwrap();
        let calls = Arc::new(AtomicUsize::default());
        let url = "https://img2.finalfantasyxiv.com/f/examplec0.jpg";
        let cache = Cache(Some(dir.path().to_owned()));
        let key = image_key(url);
        cache
            .write(&key, include_bytes!("../../../../../assets/crystal.png"))
            .unwrap();
        fs::File::options()
            .write(true)
            .open(dir.path().join(key))
            .unwrap()
            .set_modified(UNIX_EPOCH)
            .unwrap();
        let requests = calls.clone();
        let service = Service {
            cache,
            active: Mutex::default(),
            fetch: Box::new(move |_, _| match requests.fetch_add(1, Ordering::Relaxed) {
                0 => Err(Failure::Network),
                1 => Err(Failure::Private),
                _ => panic!("duplicate image request"),
            }),
        };
        for available in [true, false] {
            let (tx, rx) = async_channel::unbounded();
            let mut load = Load::new(&service, tx, std::convert::identity);
            load.picture(url, true);
            load.picture(url, true);
            let Update::Image(_, image) = rx.try_recv().unwrap() else {
                panic!("missing image update")
            };
            assert_eq!(image.is_some(), available);
            assert_eq!(dir.path().join(image_key(url)).exists(), available);
            assert!(rx.is_empty());
        }
        assert_eq!(calls.load(Ordering::Relaxed), 2);
    }

    #[test]
    fn image_cache_deduplicates_requests_and_ignores_corrupt_or_mismatched_data() {
        let dir = tempfile::tempdir().unwrap();
        let count = Arc::new(AtomicUsize::default());
        let calls = count.clone();
        let service = Service {
            cache: Cache(Some(dir.path().to_owned())),
            active: Mutex::default(),
            fetch: Box::new(move |_, _| {
                calls.fetch_add(1, Ordering::Relaxed);
                Ok(include_bytes!("../../../../../assets/crystal.png").to_vec())
            }),
        };
        service.cache.write("42.json", b"invalid").unwrap();
        assert!(service.cache.profile(ID).is_none());
        let profile = parse::profile(ID, PROFILE, now()).unwrap();
        service
            .cache
            .write("1.json", &serde_json::to_vec(&profile).unwrap())
            .unwrap();
        assert!(service.cache.profile(Id::MIN).is_none());
        service.cache.save(&profile).unwrap();
        let (tx, rx) = async_channel::unbounded();
        let mut load = Load::new(&service, tx, |image| image.dimensions());
        let url = profile.character.avatar.as_ref().unwrap();
        load.picture("file:///etc/passwd", true);
        load.picture(url, true);
        load.picture(url, true);
        assert_eq!(rx.len(), 1);
        // This /f/ portrait uses the larger limit, so the fixture keeps its size.
        let dimensions = image::image_dimensions(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../assets/crystal.png"
        ))
        .unwrap();
        assert!(matches!(
            rx.try_recv().unwrap(),
            Update::Image(_, Some(size)) if size == dimensions
        ));
        assert_eq!(count.load(Ordering::Relaxed), 1);
        assert!(service.summary(ID).unwrap().1.is_some());
        service.forget(ID);
        assert!(service.summary(ID).is_none());
        assert!(!dir.path().join(image_key(url)).exists());
    }
}
