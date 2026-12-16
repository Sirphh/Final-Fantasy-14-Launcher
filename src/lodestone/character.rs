use std::num::NonZeroU32;

use serde::{Deserialize, Serialize};
use url::Url;

use super::{Artwork, BASE, official_url};

mod client;
mod parse;
pub use client::{Request, Service, Update};
#[cfg(test)]
mod tests;

pub type Id = NonZeroU32;
pub const LEFT: [u8; 6] = [0, 2, 3, 4, 6, 7];
pub const RIGHT: [u8; 6] = [1, 8, 9, 10, 11, 12];

pub fn profile_url(id: Id) -> String {
    format!("{BASE}/lodestone/character/{id}/")
}

fn number(raw: &str) -> Option<Id> {
    (!raw.starts_with('0') && raw.bytes().all(|byte| byte.is_ascii_digit()))
        .then(|| raw.parse().ok())?
}

fn character_path(path: &str) -> Option<Id> {
    let path = path.strip_prefix("/lodestone/character/")?;
    number(path.strip_suffix('/').unwrap_or(path))
}

#[derive(Debug, PartialEq)]
pub enum Query {
    Preview(Id),
    Search { name: String, world: String },
}

impl Query {
    pub fn parse(input: &str, world: &str) -> Result<Self, &'static str> {
        let input = input.trim();
        let world = world.trim();
        if let Some(id) = number(input) {
            return Ok(Self::Preview(id));
        }
        if input.starts_with("https://")
            && !input.contains(['\\', '%', '@'])
            && !input.contains(char::is_whitespace)
            && !input.contains("/.")
            && let Some(url) = official_url(input)
            && matches!(
                url.host_str(),
                Some(
                    "na.finalfantasyxiv.com"
                        | "eu.finalfantasyxiv.com"
                        | "jp.finalfantasyxiv.com"
                        | "fr.finalfantasyxiv.com"
                        | "de.finalfantasyxiv.com"
                )
            )
            && let Some(id) = character_path(url.path())
        {
            return Ok(Self::Preview(id));
        }
        if !(2..=40).contains(&input.len())
            || !input.chars().any(char::is_alphabetic)
            || !input
                .chars()
                .all(|ch| ch.is_alphabetic() || " '-".contains(ch))
        {
            return Err(
                "Enter a name, a positive character ID or an official HTTPS Lodestone profile URL.",
            );
        }
        if world.len() > 32 || !world.chars().all(char::is_alphabetic) {
            return Err("Use the home world name, without the data center.");
        }
        Ok(Self::Search {
            name: input.into(),
            world: world.into(),
        })
    }
}

fn search_url(name: &str, world: &str) -> Url {
    let mut url = Url::parse(&format!("{BASE}/lodestone/character/")).unwrap();
    url.query_pairs_mut()
        .append_pair("q", name)
        .append_pair("worldname", world);
    url
}

fn image_url(raw: &str) -> Option<String> {
    let url = official_url(raw)?;
    let path = url.path();
    let permitted = match url.host_str()? {
        "img2.finalfantasyxiv.com" | "img.finalfantasyxiv.com" => {
            path.starts_with("/f/") || path.starts_with("/c/")
        }
        "lds-img.finalfantasyxiv.com" => path.starts_with("/h/") || path.starts_with("/itemicon/"),
        _ => false,
    };
    (permitted
        && raw.len() <= 512
        && url.fragment().is_none()
        && (path.ends_with(".jpg") || path.ends_with(".png")))
    .then(|| url.into())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Identity {
    pub id: Id,
    pub name: String,
    pub world: String,
    pub avatar: Option<String>,
    pub job: Option<String>,
    pub level: Option<u16>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Section<T> {
    Pending,
    Private,
    Unavailable,
    Public(T),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Profile {
    pub character: Identity,
    pub updated: u64,
    pub title: Option<String>,
    pub race: Option<String>,
    pub company: Option<String>,
    pub insignia: Option<String>,
    pub guild: Option<String>,
    pub guild_id: Option<u64>,
    pub crest: Vec<String>,
    pub details: Vec<(String, String)>,
    pub portrait: Option<String>,
    pub active_icon: Option<String>,
    pub jobs: Section<Vec<Role>>,
    pub gear: Vec<Slot>,
    pub achievements: Section<History>,
    pub incomplete: bool,
}

impl Profile {
    pub fn active_job(&self) -> Option<&Job> {
        let Section::Public(roles) = &self.jobs else {
            return None;
        };
        let icon = self.active_icon.as_ref()?;
        roles
            .iter()
            .flat_map(|role| &role.jobs)
            .find(|job| job.icon.as_ref() == Some(icon) && job.level == self.character.level)
    }

    pub fn average(&self) -> Option<u32> {
        let item = |index| {
            self.gear
                .iter()
                .find(|slot| slot.index == index)?
                .item
                .as_ref()
        };
        let weapon = item(0)?;
        let mut sum = 0u32;
        for index in LEFT.into_iter().chain(RIGHT) {
            let equipped = if index == 1 && !self.gear.iter().any(|slot| slot.index == 1) {
                if !weapon
                    .category
                    .as_deref()
                    .is_some_and(|name| name.starts_with("Two-handed "))
                    && !matches!(
                        self.character.job.as_deref(),
                        Some(
                            "Warrior"
                                | "Marauder"
                                | "Dark Knight"
                                | "Gunbreaker"
                                | "Dragoon"
                                | "Lancer"
                                | "Monk"
                                | "Pugilist"
                                | "Samurai"
                                | "Reaper"
                                | "Viper"
                                | "Rogue"
                                | "Ninja"
                                | "Archer"
                                | "Bard"
                                | "Machinist"
                                | "Dancer"
                                | "Red Mage"
                                | "Arcanist"
                                | "Scholar"
                                | "Summoner"
                                | "Sage"
                                | "Astrologian"
                                | "Pictomancer"
                        )
                    )
                {
                    return None;
                }
                weapon
            } else {
                item(index)?
            };
            sum += u32::from(equipped.level?);
        }
        Some(sum / 12)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Role {
    pub name: String,
    pub icon: Option<String>,
    pub jobs: Vec<Job>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Job {
    pub name: String,
    pub icon: Option<String>,
    pub level: Option<u16>,
    pub experience: Option<(u64, u64)>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Slot {
    pub index: u8,
    pub item: Option<Item>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Item {
    pub name: String,
    pub level: Option<u16>,
    pub category: Option<String>,
    pub rarity: Option<String>,
    pub attributes: Vec<String>,
    pub materia: Vec<String>,
    pub key: Option<String>,
    pub icon: Option<String>,
}

impl Item {
    pub fn url(&self) -> Option<String> {
        let key = self.key.as_ref()?;
        ((1..=32).contains(&key.len()) && key.bytes().all(|byte| byte.is_ascii_hexdigit()))
            .then(|| format!("{BASE}/lodestone/playguide/db/item/{key}/"))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct History {
    pub points: Option<u32>,
    pub completed: Option<u32>,
    pub recent: Vec<Achievement>,
    pub categories: Vec<Category>,
}

impl History {
    pub fn progress(&self) -> Option<(u32, u32)> {
        let mut earned = 0u32;
        let mut total = 0u32;
        for category in &self.categories {
            let (count, size) = category.progress?;
            earned = earned.checked_add(count)?;
            total = total.checked_add(size)?;
        }
        (total > 0 && earned <= total && Some(earned) == self.completed).then_some((earned, total))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Category {
    pub id: Id,
    pub name: String,
    pub progress: Option<(u32, u32)>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Achievement {
    pub name: String,
    pub category: String,
    pub date: Option<i64>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Failure {
    Private,
    Missing,
    Maintenance,
    Limited,
    Network,
    Unrecognized,
    Offline,
}

impl Failure {
    pub fn message(self) -> &'static str {
        match self {
            Self::Private => "This profile is private or access is restricted on Lodestone.",
            Self::Missing => "Profile not found. It may be deleted or no longer public.",
            Self::Maintenance => "Lodestone is under maintenance. Try again later.",
            Self::Limited => "Lodestone has limited requests. Please wait before retrying.",
            Self::Network => "Could not reach Lodestone. Check your connection and try again.",
            Self::Unrecognized => "The Lodestone response was incomplete or unrecognized.",
            Self::Offline => "No saved profile on this device. Reopen online to refresh.",
        }
    }
}
