use std::{collections::HashMap, io::Cursor, thread};

use html5ever::{parse_document, tendril::TendrilSink};
use image::{ImageFormat, ImageReader, Limits};
use markup5ever_rcdom::{Handle, NodeData, RcDom};
use serde_json::Value;
use url::Url;

use crate::{
    bulletin::{Story, article_url},
    http::get,
};

mod cache;
pub mod character;
pub mod notes;

use cache::{Cache, IMAGE_AGE, IMAGE_LIMIT, image_key};

const BASE: &str = "https://na.finalfantasyxiv.com";
pub const WORLDS: &str = "https://na.finalfantasyxiv.com/lodestone/worldstatus/";
pub const PATCHES: &str = "https://na.finalfantasyxiv.com/lodestone/special/patchnote_log/";
const TOPICS: &str = "https://na.finalfantasyxiv.com/lodestone/topics/";
const HOME: &str = "https://na.finalfantasyxiv.com/lodestone/";
const BANNERS: &str =
    "https://frontier.ffxiv.com/v2/topics/en-us/banner.json?lang=en-us&media=pcapp";
const PAGE_LIMIT: u64 = 512 * 1024;
const PICTURES: &str = "news/pictures";
const PICTURES_LIMIT: u64 = 16 * 1024 * 1024;

pub type Artwork = image::RgbaImage;

pub struct Feature<T = Artwork> {
    pub category: &'static str,
    pub title: String,
    pub url: String,
    pub art: Option<T>,
    pub full_bleed: bool,
}

pub struct PublishedPatch {
    pub title: String,
    pub url: String,
}

pub struct Promotions<T = Artwork> {
    pub features: Vec<Feature<T>>,
    pub patches: Vec<PublishedPatch>,
    pub cached: bool,
}

impl<T> Default for Promotions<T> {
    fn default() -> Self {
        Self {
            features: Vec::new(),
            patches: Vec::new(),
            cached: false,
        }
    }
}

impl<T> Promotions<T> {
    /// Show the result of a refresh, but keep what it could not load again. Returns the
    /// features that it replaces.
    pub fn refresh(&mut self, latest: Self) -> Option<Vec<Feature<T>>> {
        if latest.patches.is_empty() {
            self.cached |= !self.patches.is_empty();
        } else {
            self.patches = latest.patches;
            self.cached = latest.cached;
        }
        (!latest.features.is_empty())
            .then(|| std::mem::replace(&mut self.features, latest.features))
    }
}

impl Promotions {
    /// Convert decoded images to frontend resources on a worker, before display.
    pub fn map_art<T>(self, convert: impl Fn(Artwork) -> T) -> Promotions<T> {
        Promotions {
            features: self
                .features
                .into_iter()
                .map(|feature| Feature {
                    category: feature.category,
                    title: feature.title,
                    url: feature.url,
                    art: feature.art.map(&convert),
                    full_bleed: feature.full_bleed,
                })
                .collect(),
            patches: self.patches,
            cached: self.cached,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Availability {
    Online,
    PartialMaintenance,
    Maintenance,
    Unknown,
}

pub struct World {
    pub name: String,
    pub availability: Availability,
    pub classification: Option<String>,
    pub character_creation: Option<bool>,
}

pub struct DataCenter {
    pub name: String,
    pub worlds: Vec<World>,
}

pub struct Region {
    pub name: String,
    pub centers: Vec<DataCenter>,
}

fn document(bytes: &[u8]) -> Handle {
    parse_document(RcDom::default(), Default::default())
        .from_utf8()
        .one(bytes)
        .document
        .clone()
}

fn descendants(root: &Handle) -> impl Iterator<Item = Handle> + use<> {
    let mut pending = vec![root.clone()];
    std::iter::from_fn(move || {
        let node = pending.pop()?;
        pending.extend(node.children.borrow().iter().rev().cloned());
        Some(node)
    })
}

fn property(node: &Handle, key: &str) -> Option<String> {
    let NodeData::Element { attrs, .. } = &node.data else {
        return None;
    };
    attrs
        .borrow()
        .iter()
        .find_map(|attr| (attr.name.local.as_ref() == key).then(|| attr.value.to_string()))
}

fn tag(node: &Handle, tag: &str) -> bool {
    matches!(&node.data, NodeData::Element { name, .. } if name.local.as_ref() == tag)
}

fn has_class(node: &Handle, class: &str) -> bool {
    property(node, "class")
        .is_some_and(|value| value.split_ascii_whitespace().any(|part| part == class))
}

fn content(node: &Handle) -> String {
    let mut text = String::new();
    for child in descendants(node) {
        if let NodeData::Text { contents } = &child.data {
            text.push_str(&contents.borrow());
        }
    }
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn class_text(node: &Handle, class: &str) -> Option<String> {
    let text = content(&descendants(node).find(|node| has_class(node, class))?);
    (!text.is_empty()).then_some(text)
}

fn official_url(raw: &str) -> Option<Url> {
    let url = Url::parse(BASE).ok()?.join(raw.trim()).ok()?;
    if url.scheme() == "https"
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
    {
        Some(url)
    } else {
        None
    }
}

fn art_url(raw: &str) -> Option<String> {
    let url = official_url(raw)?;
    matches!(
        url.host_str(),
        Some("img.finalfantasyxiv.com" | "lds-img.finalfantasyxiv.com")
    )
    .then(|| url.into())
}

fn promotion_url(raw: &str) -> Option<String> {
    let url = official_url(raw)?;
    matches!(
        url.host_str(),
        Some("na.finalfantasyxiv.com" | "www.finalfantasyxiv.com" | "sqex.to")
    )
    .then(|| url.into())
}

fn first_image(node: &Handle) -> Option<String> {
    descendants(node)
        .filter(|node| tag(node, "img"))
        .find_map(|img| art_url(&property(&img, "src")?))
}

fn artwork(url: &str, width: u32) -> Option<Artwork> {
    let fetch = || get(url, IMAGE_LIMIT).ok();
    cached_artwork(&Cache::new(PICTURES), url, width, fetch)
}

fn cached_artwork(
    cache: &Cache,
    url: &str,
    width: u32,
    fetch: impl FnOnce() -> Option<Vec<u8>>,
) -> Option<Artwork> {
    let key = image_key(url);
    let cached = |age| decode_artwork(&cache.read(&key, IMAGE_LIMIT, age)?, width);
    let download = || {
        let bytes = fetch()?;
        let image = decode_artwork(&bytes, width)?;
        let _ = cache.write(&key, &bytes);
        Some(image)
    };
    cached(Some(IMAGE_AGE))
        .or_else(download)
        .or_else(|| cached(None))
}

fn decode_artwork(bytes: &[u8], width: u32) -> Option<Artwork> {
    let format = image::guess_format(bytes).ok()?;
    if !matches!(format, ImageFormat::Png | ImageFormat::Jpeg) {
        return None;
    }
    let mut reader = ImageReader::with_format(Cursor::new(bytes), format);
    let mut limits = Limits::default();
    limits.max_image_width = Some(3072);
    limits.max_image_height = Some(2048);
    limits.max_alloc = Some(32 * 1024 * 1024);
    reader.limits(limits);
    let decoded = reader.decode().ok()?;
    Some(if decoded.width() > width {
        decoded.thumbnail(width, width).into_rgba8()
    } else {
        decoded.into_rgba8()
    })
}

pub fn thumbnails(stories: &[Story]) -> HashMap<String, Artwork> {
    let Ok(page) = get(TOPICS, PAGE_LIMIT) else {
        return HashMap::new();
    };
    let urls: HashMap<_, _> = descendants(&document(&page))
        .filter(|node| has_class(node, "news__list--topics"))
        .filter_map(|node| {
            let header = descendants(&node).find(|node| has_class(node, "news__list--title"))?;
            let link = descendants(&header)
                .filter_map(|node| property(&node, "href"))
                .find_map(|link| article_url(&link))?;
            Some((link, first_image(&node)?))
        })
        .collect();
    thread::scope(|scope| {
        let jobs: Vec<_> = stories
            .iter()
            .filter_map(|story| {
                let url = urls.get(&story.url)?;
                Some(scope.spawn(move || Some((story.url.clone(), artwork(url, 720)?))))
            })
            .take(10)
            .collect();
        jobs.into_iter()
            .filter_map(|job| job.join().ok().flatten())
            .collect()
    })
}

struct FeatureSource {
    category: &'static str,
    title: String,
    url: String,
    image: String,
}

fn expansion_source(bytes: &[u8]) -> Option<FeatureSource> {
    let doc = document(bytes);
    let wrapper =
        descendants(&doc).find(|node| has_class(node, "sub-nav__promotion__patch_site"))?;
    let link = descendants(&wrapper).find(|node| tag(node, "a"))?;
    let img = descendants(&link).find(|node| tag(node, "img"))?;
    let alt = property(&img, "alt")?;
    let title = alt
        .trim_start_matches("FINAL FANTASY XIV: ")
        .trim_end_matches(" Special Site");
    if title.is_empty() {
        return None;
    }
    Some(FeatureSource {
        category: "EXPANSION",
        title: title.into(),
        url: promotion_url(&property(&link, "href")?)?,
        image: art_url(&property(&img, "src")?)?,
    })
}

#[derive(Default)]
struct PatchArchive {
    notes: Vec<PublishedPatch>,
    release: Option<FeatureSource>,
    images: HashMap<String, String>,
}

fn patch_sources(bytes: &[u8]) -> Option<PatchArchive> {
    let doc = document(bytes);
    let major = descendants(&doc).find(|node| has_class(node, "major_patch"))?;
    let notes: Vec<_> = descendants(&major)
        .filter(|node| tag(node, "a"))
        .filter_map(|node| {
            let title = content(&node);
            if !(title.starts_with("Patch ") && title.ends_with(" Notes")) {
                return None;
            }
            Some(PublishedPatch {
                title,
                url: article_url(&property(&node, "href")?)?,
            })
        })
        .collect();
    let first = notes.first()?;
    let feature = (|| {
        let link = descendants(&major).find(|node| has_class(node, "major_patch__image"))?;
        Some(FeatureSource {
            category: "PATCH RELEASE",
            title: first.title.trim_end_matches(" Notes").into(),
            url: promotion_url(&property(&link, "href")?)?,
            image: first_image(&link)?,
        })
    })();
    let images = descendants(&doc)
        .filter(|node| has_class(node, "major_patch__image"))
        .filter_map(|node| {
            Some((
                promotion_url(&property(&node, "href")?)?,
                first_image(&node)?,
            ))
        })
        .collect();
    Some(PatchArchive {
        notes: notes.into_iter().rev().collect(),
        release: feature,
        images,
    })
}

fn banner_sources(bytes: &[u8]) -> Vec<FeatureSource> {
    let Ok(value) = serde_json::from_slice::<Value>(bytes) else {
        return Vec::new();
    };
    let Some(banners) = value["banner"].as_array() else {
        return Vec::new();
    };
    // The publisher sends the display order. Artwork supplies the promotional titles.
    banners
        .iter()
        .filter_map(|entry| {
            Some(FeatureSource {
                category: "LODESTONE FEATURE",
                title: "From the Lodestone".into(),
                url: promotion_url(entry["link"].as_str()?)?,
                image: art_url(entry["lsb_banner"].as_str()?)?,
            })
        })
        .take(4)
        .collect()
}

// Only dated event banners on the Lodestone home page. Permanently
// advertised services and external campaign links aren't seasonal events.
fn event_sources(bytes: &[u8]) -> Vec<FeatureSource> {
    descendants(&document(bytes))
        .filter(|node| tag(node, "a"))
        .filter_map(|node| {
            let mut url = official_url(&property(&node, "href")?)?;
            if url.host_str() != Some("na.finalfantasyxiv.com") {
                return None;
            }
            let mut parts = url.path().strip_prefix("/lodestone/special/")?.split('/');
            let series = parts.next()?;
            let event = parts.next()?;
            let title = if series == "mogmog-collection"
                && event.len() == 6
                && event.bytes().all(|c| c.is_ascii_digit())
            {
                "Moogle Treasure Trove".to_string()
            } else if series.len() == 4
                && series.bytes().all(|c| c.is_ascii_digit())
                && !event.is_empty()
                && event
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || c == b'_')
            {
                event.replace('_', " ")
            } else {
                return None;
            };
            url.set_query(None);
            Some(FeatureSource {
                category: "EVENT",
                title,
                url: url.into(),
                image: first_image(&node)?,
            })
        })
        .take(2)
        .collect()
}

pub fn promotions(offline: bool) -> Promotions {
    let load_archive = || {
        crate::bulletin::cached_feed("patches.html", PATCHES, PAGE_LIMIT, offline, |bytes| {
            patch_sources(bytes).ok_or_else(|| "No published patch notes found".into())
        })
        .unwrap_or_default()
    };
    if offline {
        let (archive, cached) = load_archive();
        return Promotions {
            patches: archive.notes,
            cached,
            ..Default::default()
        };
    }
    let (banners, home, (archive, cached)) = thread::scope(|scope| {
        let banners = scope.spawn(|| {
            get(BANNERS, 64 * 1024)
                .map(|body| banner_sources(&body))
                .unwrap_or_default()
        });
        let home = scope.spawn(|| get(HOME, PAGE_LIMIT).unwrap_or_default());
        let archive = load_archive();
        (
            banners.join().unwrap_or_default(),
            home.join().unwrap_or_default(),
            archive,
        )
    });
    let mut expansion = expansion_source(&home);
    if let Some(expansion) = &mut expansion
        && let Some(image) = archive.images.get(&expansion.url)
    {
        expansion.image.clone_from(image);
    }
    let sources = archive
        .release
        .into_iter()
        .chain(expansion)
        .chain(event_sources(&home))
        .chain(banners);
    let features = thread::scope(|scope| {
        let jobs: Vec<_> = sources
            .map(|source| scope.spawn(move || load_feature(source)))
            .collect();
        jobs.into_iter()
            .filter_map(|job| job.join().ok().flatten())
            .collect()
    });
    Cache::new(PICTURES).prune(PICTURES_LIMIT);
    if !cached && !archive.notes.is_empty() {
        notes::forget_all_but(&archive.notes);
    }
    Promotions {
        features,
        patches: archive.notes,
        cached,
    }
}

fn load_feature(source: FeatureSource) -> Option<Feature> {
    let mut feature = Feature {
        category: source.category,
        title: source.title,
        url: source.url,
        art: None,
        full_bleed: false,
    };
    if matches!(source.category, "PATCH RELEASE" | "EVENT")
        && let Ok(page) = get(&feature.url, PAGE_LIMIT)
    {
        let doc = document(&page);
        let metadata = |key: &str| {
            descendants(&doc)
                .find(|node| {
                    tag(node, "meta") && property(node, "property").as_deref() == Some(key)
                })
                .and_then(|node| property(&node, "content"))
        };
        if source.category == "PATCH RELEASE"
            && let Some(title) = metadata("og:title")
            && let Some((_, release)) = title.rsplit_once('|')
            && let Some(name) = release.trim().strip_prefix(&feature.title)
            && !name.trim().is_empty()
        {
            feature.title = name.trim().to_owned();
        }
        feature.art = metadata("og:image").and_then(|url| artwork(&art_url(&url)?, 1200));
        feature.full_bleed = feature.art.is_some();
    }
    if feature.art.is_none() {
        feature.art = artwork(&source.image, 1200);
    }
    (feature.art.is_some() || !matches!(source.category, "LODESTONE FEATURE" | "EVENT"))
        .then_some(feature)
}

fn world(node: &Handle) -> Option<World> {
    let name = class_text(node, "world-list__world_name")?;
    let status = descendants(node).find(|node| has_class(node, "world-list__status_icon"));
    let availability = status.as_ref().map_or(Availability::Unknown, |status| {
        descendants(status)
            .filter_map(|node| property(&node, "data-tooltip"))
            .find_map(|label| match label.trim() {
                "Online" => Some(Availability::Online),
                "Partial Maintenance" => Some(Availability::PartialMaintenance),
                "Maintenance" => Some(Availability::Maintenance),
                _ => None,
            })
            .unwrap_or(Availability::Unknown)
    });
    let creation = descendants(node).find(|node| has_class(node, "world-list__create_character"));
    let character_creation = creation.as_ref().and_then(|creation| {
        descendants(creation).find_map(|node| {
            if has_class(&node, "world-ic__available") {
                Some(true)
            } else if has_class(&node, "world-ic__unavailable") {
                Some(false)
            } else {
                None
            }
        })
    });
    Some(World {
        name,
        availability,
        classification: class_text(node, "world-list__world_category"),
        character_creation,
    })
}

fn parse_worlds(bytes: &[u8]) -> Result<Vec<Region>, String> {
    let doc = document(bytes);
    let names: HashMap<_, _> = descendants(&doc)
        .filter(|node| tag(node, "li"))
        .filter_map(|node| Some((property(&node, "data-region")?, content(&node))))
        .collect();
    let regions: Vec<_> = descendants(&doc)
        .filter(|node| has_class(node, "js--tab-content"))
        .filter_map(|tab| {
            let name = names.get(&property(&tab, "data-region")?)?.clone();
            let centers: Vec<_> = descendants(&tab)
                .filter(|node| has_class(node, "world-dcgroup__item"))
                .filter_map(|dc| {
                    let name = class_text(&dc, "world-dcgroup__header")?;
                    let worlds: Vec<_> = descendants(&dc)
                        .filter(|node| has_class(node, "world-list__item"))
                        .filter_map(|row| world(&row))
                        .collect();
                    (!worlds.is_empty()).then_some(DataCenter { name, worlds })
                })
                .collect();
            (!name.is_empty() && !centers.is_empty()).then_some(Region { name, centers })
        })
        .collect();
    if regions.is_empty() {
        return Err("Lodestone returned no recognizable world status".into());
    }
    Ok(regions)
}

pub fn worlds() -> Result<Vec<Region>, String> {
    parse_worlds(&get(WORLDS, PAGE_LIMIT)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_refresh_keeps_what_was_loaded() {
        let loaded = |title: &str| Promotions {
            features: vec![Feature {
                category: "EVENT",
                title: title.into(),
                url: String::new(),
                art: None::<()>,
                full_bleed: false,
            }],
            patches: vec![PublishedPatch {
                title: title.into(),
                url: String::new(),
            }],
            cached: false,
        };
        let mut shown = Promotions::default();
        assert!(shown.refresh(Promotions::default()).is_none() && !shown.cached);
        assert!(shown.refresh(loaded("first")).unwrap().is_empty());
        assert!(shown.refresh(Promotions::default()).is_none() && shown.cached);
        assert_eq!((shown.features.len(), shown.patches.len()), (1, 1));
        assert_eq!(shown.refresh(loaded("second")).unwrap()[0].title, "first");
        assert!(!shown.cached && shown.patches[0].title == "second");
    }

    #[test]
    fn distinguishes_unrecognized_world_status_and_character_creation() {
        let bytes = br#"<ul><li data-region="2">North America</li></ul>
        <div class="js--tab-content" data-region="2"><div class="world-dcgroup__item">
        <h2 class="world-dcgroup__header">Aether</h2>
        <div class="world-list__item"><div class="world-list__status_icon">
        <i data-tooltip=" Partial Maintenance "></i></div>
        <div class="world-list__world_name">A World</div>
        <div class="world-list__world_category">Standard</div>
        <div class="world-list__create_character"><i class="world-ic__unavailable"></i></div></div>
        <div class="world-list__item"><div class="world-list__world_name">Other World</div></div>
        </div></div>"#;
        let status = parse_worlds(bytes).unwrap();
        assert_eq!(status[0].name, "North America");
        let worlds = &status[0].centers[0].worlds;
        assert_eq!(worlds[0].availability, Availability::PartialMaintenance);
        assert_eq!(worlds[0].character_creation, Some(false));
        assert_eq!(worlds[1].availability, Availability::Unknown);
        assert_eq!(worlds[1].character_creation, None);
        assert!(parse_worlds(b"<h1>Unavailable</h1>").is_err());
    }

    #[test]
    fn restricts_artwork_and_feature_hosts() {
        assert!(art_url("https://img.finalfantasyxiv.com/n/example.png").is_some());
        assert!(art_url("https://img.finalfantasyxiv.com:1337/n/example.png").is_none());
        assert!(art_url("https://img.finalfantasyxiv.com@evil.invalid/example.png").is_none());
        assert!(promotion_url("/dawntrail/").is_some());
        assert!(promotion_url("//evil.invalid/dawntrail/").is_none());
    }

    #[test]
    fn seasonal_tiles_only_use_dated_lodestone_pages_and_official_images() {
        let html = br#"
        <a href="https://example.com/lodestone/special/2026/Untrusted/"><img src="https://lds-img.finalfantasyxiv.com/a.jpg"></a>
        <a href="/lodestone/special/2026/Bad_Image/"><img src="https://example.com/evil.jpg"></a>
        <a href="/lodestone/special/friend_recruit/"><img src="https://img.finalfantasyxiv.com/other.jpg"></a>
        <a href="/lodestone/special/2026/Starlight_Celebration/id?utm_source=test"><img src="https://lds-img.finalfantasyxiv.com/winter.jpg"></a>
        <a href="/lodestone/special/mogmog-collection/202612/id"><img src="https://img.finalfantasyxiv.com/mog.jpg"></a>"#;
        let sources = event_sources(html);
        assert_eq!(sources.len(), 2);
        assert_eq!(sources[0].title, "Starlight Celebration");
        assert_eq!(
            sources[0].url,
            format!("{BASE}/lodestone/special/2026/Starlight_Celebration/id")
        );
        assert_eq!(sources[1].title, "Moogle Treasure Trove");
    }

    #[test]
    fn uses_latest_published_notes_from_the_first_patch_series() {
        let bytes = br#"<ul><li class="major_patch">
        <a href="/dawntrail/patch_7_5/" class="major_patch__image">
        <img src="https://lds-img.finalfantasyxiv.com/h/a/test.jpg"></a>
        <a href="/lodestone/topics/detail/0000000000000000000000000000000000000000/">Patch 7.5 Notes</a>
        <a href="/lodestone/topics/detail/1111111111111111111111111111111111111111/">Patch 7.57 Notes</a>
        </li><li class="major_patch"><a href="/lodestone/topics/detail/2222222222222222222222222222222222222222/">Patch 7.4 Notes</a></li></ul>"#;
        let archive = patch_sources(bytes).unwrap();
        assert_eq!(archive.notes[0].title, "Patch 7.57 Notes");
        assert_eq!(archive.release.unwrap().title, "Patch 7.5");
    }
}
