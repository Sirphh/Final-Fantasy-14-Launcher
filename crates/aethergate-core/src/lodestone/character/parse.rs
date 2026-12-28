use markup5ever_rcdom::{Handle, NodeData};

use super::*;
use crate::lodestone::{class_text, content, descendants, document, has_class, property, tag};
use Failure::Unrecognized;

fn nodes<'a>(root: &Handle, class: &'a str) -> impl Iterator<Item = Handle> + use<'a> {
    descendants(root).filter(move |node| has_class(node, class))
}

fn first(root: &Handle, class: &str) -> Option<Handle> {
    nodes(root, class).next()
}

fn image(root: &Handle) -> Option<String> {
    descendants(root)
        .filter(|node| tag(node, "img"))
        .find_map(|node| image_url(&property(&node, "src")?))
}

fn icon(root: &Handle, class: &str) -> Option<String> {
    image(&first(root, class)?)
}

fn anchor(root: &Handle) -> Option<Handle> {
    descendants(root).find(|node| tag(node, "a"))
}

fn text_lines(root: &Handle) -> String {
    descendants(root)
        .filter_map(|node| match &node.data {
            NodeData::Text { contents } => Some(contents.borrow().trim().to_owned()),
            _ => None,
        })
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
}

fn page(bytes: &[u8]) -> Result<Handle, Failure> {
    let root = document(bytes);
    if class_text(&root, "parts__zero")
        .is_some_and(|message| message.contains("do not have permission"))
    {
        return Err(Failure::Private);
    }
    if descendants(&root).any(|node| {
        (tag(&node, "title") || tag(&node, "h1"))
            && content(&node).to_ascii_lowercase().contains("maintenance")
    }) {
        return Err(Failure::Maintenance);
    }
    Ok(root)
}

fn frame(root: &Handle, id: Id) -> Result<Handle, Failure> {
    first(root, "frame__chara__link")
        .filter(|node| property(node, "href").as_deref().and_then(character_path) == Some(id))
        .ok_or(Unrecognized)
}

pub(super) fn search(bytes: &[u8], world: &str) -> Result<Vec<Identity>, Failure> {
    let root = page(bytes)?;
    let main = first(&root, "ldst__main").ok_or(Unrecognized)?;
    let rows: Vec<_> = nodes(&main, "entry__link")
        .filter_map(|link| {
            Some(Identity {
                id: character_path(&property(&link, "href")?)?,
                name: class_text(&link, "entry__name")?,
                world: class_text(&link, "entry__world")?,
                avatar: icon(&link, "entry__chara__face"),
                job: None,
                level: None,
            })
        })
        .take(50)
        .collect();
    if rows.is_empty()
        && !class_text(&main, "parts__zero").is_some_and(|text| text.contains("no results"))
    {
        return Err(Unrecognized);
    }
    Ok(rows
        .into_iter()
        .filter(|row| {
            world.is_empty()
                || row
                    .world
                    .split_whitespace()
                    .next()
                    .is_some_and(|name| name.eq_ignore_ascii_case(world))
        })
        .collect())
}

fn menu_section<T>(root: &Handle, id: Id, path: &str) -> Section<T> {
    let expected = format!("/lodestone/character/{id}/{path}/");
    let Some(menu) = first(root, "character__profile_tab") else {
        return Section::Unavailable;
    };
    if descendants(&menu)
        .any(|node| tag(&node, "a") && property(&node, "href").as_ref() == Some(&expected))
    {
        Section::Pending
    } else {
        Section::Private
    }
}

pub(super) fn profile(id: Id, bytes: &[u8], updated: u64) -> Result<Profile, Failure> {
    let root = page(bytes)?;
    let header = frame(&root, id)?;
    let body = first(&root, "character__profile").ok_or(Unrecognized)?;
    let active_icon = icon(&body, "character__class_icon");
    let job = nodes(&body, "character__level__list").find_map(|list| {
        descendants(&list).find_map(|entry| {
            if !tag(&entry, "img") || image(&entry).as_ref()? != active_icon.as_ref()? {
                return None;
            }
            let label = property(&entry, "data-tooltip")?;
            Some(
                label
                    .split(" / ")
                    .next()?
                    .trim_end_matches(" (Limited Job)")
                    .to_owned(),
            )
        })
    });
    let character = Identity {
        id,
        name: class_text(&header, "frame__chara__name").ok_or(Unrecognized)?,
        world: class_text(&header, "frame__chara__world").ok_or(Unrecognized)?,
        avatar: icon(&header, "frame__chara__face"),
        level: class_text(&body, "character__class__data")
            .and_then(|text| text.strip_prefix("LEVEL ")?.trim().parse().ok()),
        job,
    };
    let mut race = None;
    let mut company = None;
    let mut insignia = None;
    let mut details = Vec::new();
    for block in nodes(&body, "character-block") {
        let Some(label) = class_text(&block, "character-block__title") else {
            continue;
        };
        let value = class_text(&block, "character-block__name");
        match label.as_str() {
            "Race/Clan/Gender" => {
                race = first(&block, "character-block__name").map(|node| text_lines(&node))
            }
            "Grand Company" => {
                company = value;
                insignia = image(&block);
            }
            "Nameday" => {
                if let Some(birth) = class_text(&block, "character-block__birth") {
                    details.push((label, birth));
                }
                if let Some(guardian) = value {
                    details.push(("Guardian".into(), guardian));
                }
            }
            "City-state" => {
                if let Some(city) = value {
                    details.push((label, city));
                }
            }
            _ => {}
        }
    }
    let guild = first(&body, "character__freecompany__name").and_then(|node| anchor(&node));
    let guild_id = guild.as_ref().and_then(|node| {
        property(node, "href")?
            .strip_prefix("/lodestone/freecompany/")?
            .strip_suffix('/')?
            .parse()
            .ok()
    });
    let crest = first(&body, "character__freecompany__crest__image")
        .into_iter()
        .flat_map(|node| descendants(&node))
        .filter(|node| tag(node, "img"))
        .filter_map(|img| image(&img))
        .take(3)
        .collect();
    let gear = LEFT
        .into_iter()
        .chain(RIGHT)
        .filter_map(|index| {
            let node = first(&body, &format!("icon-c--{index}"))?;
            let path = format!("/lodestone/character/{id}/equipment/tooltip/{index}");
            (property(&node, "data-lazy_load_url").as_ref() == Some(&path))
                .then_some(Slot { index, item: None })
        })
        .collect();
    Ok(Profile {
        character,
        updated,
        active_icon,
        race,
        company,
        insignia,
        guild_id,
        crest,
        details,
        gear,
        title: class_text(&header, "frame__chara__title"),
        guild: guild.as_ref().map(content),
        portrait: first(&body, "character__detail__image").and_then(|node| {
            let link = anchor(&node).and_then(|link| property(&link, "href"));
            link.as_deref()
                .and_then(image_url)
                .or_else(|| image(&node))
                .filter(|url| url.contains("/f/"))
        }),
        jobs: menu_section(&root, id, "class_job"),
        achievements: menu_section(&root, id, "achievement"),
        incomplete: false,
    })
}

pub(super) fn guild_tag(bytes: &[u8], expected: &str) -> Result<Option<String>, Failure> {
    let root = page(bytes)?;
    if class_text(&root, "freecompany__text__name").as_deref() != Some(expected) {
        return Ok(None);
    }
    Ok(nodes(&root, "freecompany__text__tag")
        .find(|node| tag(node, "p"))
        .map(|node| content(&node))
        .filter(|value| !value.is_empty()))
}

fn experience(value: &str) -> Option<(u64, u64)> {
    let value = value.replace(',', "");
    let (current, target) = value.split_once('/')?;
    let current = current.trim().parse().ok()?;
    let target = target.trim().parse().ok()?;
    (target > 0 && current <= target).then_some((current, target))
}

pub(super) fn jobs(id: Id, bytes: &[u8]) -> Result<Vec<Role>, Failure> {
    let root = page(bytes)?;
    frame(&root, id)?;
    let mut roles = Vec::new();
    for group in nodes(&root, "character__job__role") {
        let mut header = None;
        for node in group.children.borrow().iter() {
            if tag(node, "h4") {
                header = Some(node);
            } else if has_class(node, "character__job")
                && let Some(heading) = header.take()
            {
                let jobs: Vec<_> = descendants(node)
                    .filter(|row| tag(row, "li"))
                    .filter_map(|row| {
                        Some(Job {
                            name: class_text(&row, "character__job__name")?,
                            level: class_text(&row, "character__job__level")?.parse().ok(),
                            icon: icon(&row, "character__job__icon"),
                            experience: class_text(&row, "character__job__exp")
                                .as_deref()
                                .and_then(experience),
                        })
                    })
                    .take(64)
                    .collect();
                if !jobs.is_empty() {
                    roles.push(Role {
                        name: content(heading),
                        icon: image(heading),
                        jobs,
                    });
                }
            }
        }
    }
    if roles.is_empty() {
        return Err(Unrecognized);
    }
    Ok(roles)
}

pub(super) fn item(bytes: &[u8]) -> Result<Item, Failure> {
    let root = page(bytes)?;
    let name = first(&root, "db-tooltip__item__name").ok_or(Unrecognized)?;
    let key = first(&root, "db-tooltip__bt_item_detail").and_then(|node| {
        Some(
            property(&anchor(&node)?, "href")?
                .strip_prefix("/lodestone/playguide/db/item/")?
                .strip_suffix('/')?
                .to_owned(),
        )
    });
    let mut attributes: Vec<_> = nodes(&root, "db-tooltip__item_spec__name")
        .zip(nodes(&root, "db-tooltip__item_spec__value"))
        .map(|(name, value)| format!("{} {}", content(&name), content(&value)))
        .collect();
    if let Some(list) = first(&root, "db-tooltip__basic_bonus") {
        attributes.extend(
            descendants(&list)
                .filter(|child| tag(child, "li"))
                .map(|child| content(&child)),
        );
    }
    Ok(Item {
        name: content(&name),
        key,
        attributes,
        level: class_text(&root, "db-tooltip__item__level")
            .and_then(|value| value.strip_prefix("Item Level ")?.parse().ok()),
        category: class_text(&root, "db-tooltip__item__category"),
        rarity: property(&name, "class").and_then(|class| {
            class
                .split_whitespace()
                .find_map(|word| word.strip_prefix("txt-rarity_").map(str::to_owned))
        }),
        materia: nodes(&root, "db-tooltip__materia__txt")
            .map(|node| text_lines(&node))
            .collect(),
        icon: icon(&root, "db-tooltip__item__icon__item_image"),
    })
}

fn digits(text: &str) -> Option<u32> {
    text.split_whitespace()
        .next()?
        .replace(',', "")
        .parse()
        .ok()
}

pub(super) fn achievements(id: Id, bytes: &[u8]) -> Result<History, Failure> {
    let root = page(bytes)?;
    frame(&root, id)?;
    let history = first(&root, "ldst__achievement").ok_or(Unrecognized)?;
    let points = class_text(&root, "achievement__point")
        .as_deref()
        .and_then(digits);
    let completed = class_text(&history, "parts__total")
        .as_deref()
        .and_then(digits);
    if points.is_none() && completed.is_none() {
        return Err(Unrecognized);
    }
    let recent = nodes(&history, "entry__achievement")
        .filter_map(|entry| {
            let line = class_text(&entry, "entry__activity__txt")?;
            let (category, name) = line.split_once(" achievement \"")?;
            let date = class_text(&entry, "entry__activity__time").and_then(|time| {
                time.split_once("ldst_strftime(")?
                    .1
                    .split_once(',')?
                    .0
                    .trim()
                    .parse()
                    .ok()
            });
            Some(Achievement {
                category: category.into(),
                name: name.strip_suffix("\" earned!")?.into(),
                date,
            })
        })
        .take(50)
        .collect();
    let prefix = format!("/lodestone/character/{id}/achievement/kind/");
    let mut categories = Vec::new();
    if let Some(menu) = first(&root, "achievement__category") {
        for link in descendants(&menu).filter(|node| tag(node, "a")) {
            if let Some(path) = property(&link, "href")
                && let Some(suffix) = path.strip_prefix(&prefix)
                && let Some(id) = number(
                    suffix
                        .split('#')
                        .next()
                        .unwrap_or_default()
                        .trim_end_matches('/'),
                )
                && !categories.iter().any(|entry: &Category| entry.id == id)
            {
                categories.push(Category {
                    id,
                    name: content(&link),
                    progress: None,
                });
            }
        }
    }
    Ok(History {
        points,
        completed,
        recent,
        categories,
    })
}

pub(super) fn category(id: Id, bytes: &[u8]) -> Result<(u32, u32), Failure> {
    let root = page(bytes)?;
    frame(&root, id)?;
    let size = class_text(&root, "js--achievement_size")
        .as_deref()
        .and_then(digits)
        .ok_or(Unrecognized)?;
    let list = first(&root, "js--achievements").ok_or(Unrecognized)?;
    let mut total = 0;
    let mut earned = 0;
    for row in nodes(&list, "entry") {
        match property(&row, "data-achieved").as_deref() {
            Some("1") => earned += 1,
            Some("0") => {}
            _ => return Err(Unrecognized),
        }
        total += 1;
    }
    (total == size)
        .then_some((earned, total))
        .ok_or(Unrecognized)
}
