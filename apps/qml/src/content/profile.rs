//! Project snapshots explicitly. A cache entry can contain arbitrary strings
//! in image and item fields. QML never receives those strings as URLs.
use std::collections::HashMap;

use aethergate_core::lodestone::character::{
    self, History, Identity, Profile, Role, Section, profile_url,
};
use chrono::DateTime;
use serde_json::{Value, json};

use crate::images::Image;

pub(super) fn identity(person: &Identity, avatar: Option<&Image>) -> Value {
    let mut job = person
        .job
        .clone()
        .unwrap_or_else(|| "Job unavailable".into());
    if let Some(level) = person.level {
        job.push_str(&format!("  Lv. {level}"));
    }
    json!({
        "id": person.id.to_string(), "name": person.name, "world": person.world, "job": job,
        "image": avatar.map(Image::url).unwrap_or_default(),
    })
}

fn timestamp(seconds: i64, format: &str) -> String {
    DateTime::from_timestamp(seconds, 0)
        .map(|date| date.format(format).to_string())
        .unwrap_or_default()
}

fn section_notice<T>(section: &Section<T>, name: &str, loading: bool) -> String {
    match section {
        Section::Public(_) => String::new(),
        Section::Private => format!("{name} are private on Lodestone."),
        _ if loading => format!("Loading {}…", name.to_lowercase()),
        _ => format!("{name} unavailable."),
    }
}

fn history(section: &Section<History>, loading: bool) -> Value {
    let Section::Public(history) = section else {
        return json!({"notice": section_notice(section, "Achievements", loading)});
    };
    let recent: Vec<_> = history
        .recent
        .iter()
        .map(|entry| {
            json!({
                "name": entry.name, "category": entry.category,
                "date": entry.date.map(|d| timestamp(d, "%Y-%m-%d")),
            })
        })
        .collect();
    let categories: Vec<_> = history
        .categories
        .iter()
        .map(|c| {
            json!({
                "name": c.name, "progress": c.progress,
            })
        })
        .collect();
    json!({
        "notice": "", "progress": history.progress(), "completed": history.completed,
        "points": history.points, "categories": categories, "recent": recent,
    })
}

struct Pictures<'a>(&'a HashMap<String, Image>);

impl Pictures<'_> {
    fn get(&self, source: &Option<String>) -> String {
        source
            .as_ref()
            .and_then(|url| self.0.get(url))
            .map(Image::url)
            .unwrap_or_default()
    }

    fn roles(&self, section: &Section<Vec<Role>>) -> Vec<Value> {
        let Section::Public(roles) = section else {
            return vec![];
        };
        roles.iter().map(|r| {
            let category = match r.name.as_str() {
                "Disciples of the Hand" => "Crafting",
                "Disciples of the Land" => "Gathering",
                _ => "Combat",
            };
            let jobs: Vec<_> = r.jobs.iter().map(|j| json!({
                "name": j.name, "image": self.get(&j.icon), "level": j.level, "experience": j.experience,
            })).collect();
            json!({"category": category, "name": r.name, "image": self.get(&r.icon), "jobs": jobs})
        }).collect()
    }

    fn equipment(&self, profile: &Profile) -> Vec<Value> {
        const SLOTS: [&str; 13] = [
            "Main hand",
            "Off hand",
            "Head",
            "Body",
            "Hands",
            "",
            "Legs",
            "Feet",
            "Earrings",
            "Necklace",
            "Bracelets",
            "Right ring",
            "Left ring",
        ];
        character::LEFT.into_iter().zip(character::RIGHT).flat_map(|(a, b)| [a,b]).map(|index| {
            let slot = profile.gear.iter().find(|s| s.index == index);
            let label = SLOTS[index as usize];
            let Some(item) = slot.and_then(|s| s.item.as_ref()) else {
                return json!({"slot": label, "name": if slot.is_some() {
                    "Item details unavailable"
                } else {
                    "No equipment listed"
                }, "image": "", "empty": true});
            };
            json!({
                "slot": label, "name": item.name, "level": item.level, "image": self.get(&item.icon),
                "category": item.category, "rarity": item.rarity, "attributes": item.attributes,
                "materia": item.materia, "url": item.url(), "empty": false,
            })
        }).collect()
    }
}

pub(super) fn view(
    profile: &Profile,
    images: &HashMap<String, Image>,
    preview: bool,
    loading: bool,
) -> Value {
    let pictures = Pictures(images);
    let person = &profile.character;
    let mut result = identity(
        person,
        person.avatar.as_ref().and_then(|url| images.get(url)),
    );
    result["url"] = json!(profile_url(person.id));
    result["title"] = json!(profile.title);
    result["portrait"] = json!(pictures.get(&profile.portrait));
    result["activeIcon"] = json!(pictures.get(&profile.active_icon));
    if preview {
        return result;
    }
    let crest: Vec<_> = profile
        .crest
        .iter()
        .filter_map(|url| images.get(url).map(Image::url))
        .collect();
    let updated = i64::try_from(profile.updated)
        .ok()
        .map(|t| timestamp(t, "%Y-%m-%d %H:%M UTC"));
    result["details"] = json!({
        "race": profile.race, "company": profile.company, "insignia": pictures.get(&profile.insignia),
        "guild": profile.guild, "crest": crest, "fields": profile.details, "updated": updated,
        "incomplete": profile.incomplete, "average": profile.average(),
        "active": {
            "name": person.job, "level": person.level,
            "experience": profile.active_job().and_then(|job| job.experience),
        },
        "jobNotice": section_notice(&profile.jobs, "Job levels", loading),
        "roles": pictures.roles(&profile.jobs), "equipment": pictures.equipment(profile),
        "history": history(&profile.achievements, loading),
    });
    result
}
