use super::*;

const PROFILE: &[u8] = include_bytes!("../../../tests/fixtures/lodestone/profile.html");
const JOBS: &[u8] = include_bytes!("../../../tests/fixtures/lodestone/jobs.html");
const TOOLTIP: &[u8] = include_bytes!("../../../tests/fixtures/lodestone/tooltip.html");
const HISTORY: &[u8] = include_bytes!("../../../tests/fixtures/lodestone/history.html");
const ID: Id = Id::new(42).unwrap();

#[test]
fn discovery_only_builds_official_urls() {
    for input in [
        "42",
        "https://eu.finalfantasyxiv.com/lodestone/character/42/",
        "https://jp.finalfantasyxiv.com/lodestone/character/42",
    ] {
        assert_eq!(Query::parse(input, ""), Ok(Query::Preview(ID)));
    }
    for invalid in [
        "",
        "0",
        "+42",
        "042",
        "4294967296",
        "http://na.finalfantasyxiv.com/lodestone/character/42/",
        "https://na.finalfantasyxiv.com.evil.test/lodestone/character/42/",
        "https://user@na.finalfantasyxiv.com/lodestone/character/42/",
        "https://na.finalfantasyxiv.com/lodestone/character/42/../7",
        "https://na.finalfantasyxiv.com/lodestone/character/42/blog/",
    ] {
        assert!(Query::parse(invalid, "").is_err(), "{invalid}");
    }
    assert!(Query::parse("O'neal Dawn", "Gilgamesh").is_ok());
    assert!(Query::parse("O'neal Dawn", "&q=test").is_err());
    assert_eq!(
        search_url("O'neal Dawn", "Gilgamesh").query(),
        Some("q=O%27neal+Dawn&worldname=Gilgamesh")
    );
    assert!(image_url("https://img2.finalfantasyxiv.com.evil.test/f/icon.jpg").is_none());
    assert!(image_url("https://img2.finalfantasyxiv.com:9000/f/icon.jpg").is_none());
    let rows = br#"<div class="ldst__main"><a class="entry__link" href="/lodestone/character/42/"><p class="entry__name">O&#39;neal Dawn</p><p class="entry__world">Gilgamesh [Aether]</p></a></div>"#;
    assert_eq!(
        parse::search(rows, "gilgamesh").unwrap()[0].name,
        "O'neal Dawn"
    );
    assert!(parse::search(rows, "Odin").unwrap().is_empty());
    assert!(parse::search(br#"<div class="ldst__main"><p class="parts__zero">Your search yielded no results.</p></div>"#, "").unwrap().is_empty());
    assert!(parse::search(b"<html></html>", "").is_err());
}

#[test]
fn selected_profile_and_jobs_are_bound_to_the_same_character() {
    let mut profile = parse::profile(ID, PROFILE, 1).unwrap();
    assert_eq!(profile.race.as_deref(), Some("Hyur · Midlander / ♂"));
    assert_eq!(profile.character.job.as_deref(), Some("Dark Knight"));
    assert_eq!(profile.guild.as_deref(), Some("Example & Co."));
    assert_eq!(profile.guild_id, Some(9232238498621279985));
    assert_eq!(profile.details[1].1, "Thaliak, the Scholar");
    assert!(profile.portrait.as_ref().unwrap().contains("l0.jpg"));
    assert!(
        profile
            .character
            .avatar
            .as_ref()
            .unwrap()
            .contains("c0.jpg")
    );
    assert_eq!(profile.gear.len(), 1);
    assert!(parse::profile(Id::MIN, PROFILE, 2).is_err());
    assert!(parse::jobs(Id::MIN, JOBS).is_err());
    let roles = parse::jobs(ID, JOBS).unwrap();
    assert_eq!(roles.len(), 3);
    assert_eq!(roles[1].jobs[0].level, None);
    assert_eq!(roles[2].jobs[0].experience, None);
    profile.jobs = Section::Public(roles);
    assert_eq!(
        profile.active_job().unwrap().experience,
        Some((1961620, 2126000))
    );
    profile.character.level = Some(68);
    assert!(profile.active_job().is_none());
}

#[test]
fn tooltip_uses_equipped_not_glamour_link_and_requires_complete_levels() {
    let mut item = parse::item(TOOLTIP).unwrap();
    assert_eq!(
        item.url().unwrap(),
        format!("{BASE}/lodestone/playguide/db/item/180c901b60d/")
    );
    assert_eq!(item.attributes, ["Vitality +515"]);
    assert_eq!(
        item.materia,
        ["Savage Might Materia XII · Determination +54"]
    );
    assert_eq!(item.rarity.as_deref(), Some("rare"));
    item.key = Some("../../invalid".into());
    assert!(item.url().is_none());
    let mut profile = parse::profile(ID, PROFILE, 1).unwrap();
    assert_eq!(profile.average(), None);
    profile.gear = LEFT
        .into_iter()
        .chain(RIGHT)
        .filter(|index| *index != 1)
        .map(|index| Slot {
            index,
            item: Some(item.clone()),
        })
        .collect();
    profile.gear[0].item.as_mut().unwrap().level = Some(802);
    assert_eq!(profile.average(), Some(792));
    profile.character.job = Some("Paladin".into());
    assert_eq!(profile.average(), None);
}

#[test]
fn history_counts_only_verified_categories_and_respects_privacy() {
    assert!(matches!(
        parse::profile(ID, PROFILE, 1).unwrap().achievements,
        Section::Private
    ));
    assert!(matches!(
        parse::achievements(
            ID,
            br#"<p class="parts__zero">You do not have permission to view this page.</p>"#
        ),
        Err(Failure::Private)
    ));
    assert!(matches!(
        parse::profile(ID, b"<h1>Under Maintenance</h1>", 0),
        Err(Failure::Maintenance)
    ));
    let mut history = parse::achievements(ID, HISTORY).unwrap();
    assert_eq!(history.points, Some(19245));
    assert_eq!(history.completed, Some(2165));
    assert_eq!(history.recent[0].name, "Masterstroke II");
    assert_eq!(history.recent[0].date, Some(1796533173));
    assert_eq!(history.categories[0].name, "Character");
    assert_eq!(history.progress(), None);
    let category = br#"<a class="frame__chara__link" href="/lodestone/character/42/"></a><span class="js--achievement_size">2</span><ul class="js--achievements"><li class="entry" data-achieved="1"></li><li class="entry" data-achieved="0"></li></ul>"#;
    history.categories[0].progress = Some(parse::category(ID, category).unwrap());
    assert_eq!(history.progress(), None);
    history.completed = Some(1);
    assert_eq!(history.progress(), Some((1, 2)));
}
