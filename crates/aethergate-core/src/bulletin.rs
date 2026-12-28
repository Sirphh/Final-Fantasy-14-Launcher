//! Public NA launcher headlines. Only validated public responses enter the disk cache.

use serde_json::Value;
#[cfg(unix)]
use std::process::{Command, Stdio};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};

const FEED: &str = "https://frontier.ffxiv.com/news/headline.json?lang=en-us&media=pcapp";
const MAX_BYTES: u64 = 128 * 1024;
const LODESTONE: &str = "https://na.finalfantasyxiv.com";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Story {
    pub title: String,
    pub url: String,
    pub date: String,
    pub category: String,
}

impl Story {
    pub fn category_label(&self) -> &'static str {
        let title = self.title.to_ascii_lowercase();
        match self.category.as_str() {
            "Maintenance" => "Maintenance",
            "Update" | "Updates" => "Update",
            "Event" | "Events" => "Event",
            "Important" | "Notice" => "Notice",
            _ if title.contains("maintenance") => "Maintenance",
            _ if title.contains("updated") || title.starts_with("patch ") => "Update",
            _ if [
                " event",
                "celebration",
                "treasure trove",
                "festival",
                "collaboration",
                "faire",
            ]
            .iter()
            .any(|s| title.contains(s)) =>
            {
                "Event"
            }
            "Topics" => "Topic",
            _ => "Notice",
        }
    }
}

/// Last known headlines and the generation of their thumbnail request.
#[derive(Default)]
pub struct Feed {
    pub stories: Vec<Story>,
    pub loading: bool,
    pub failed: bool,
    revision: usize,
}

impl Feed {
    pub fn begin(&mut self) -> bool {
        if self.loading {
            return false;
        }
        self.loading = true;
        true
    }

    /// Only fresh online headlines should start a thumbnail fetch. A failed
    /// refresh leaves previously displayed stories available.
    pub fn finish(
        &mut self,
        result: Result<(Vec<Story>, bool), String>,
        offline: bool,
    ) -> Option<(usize, Vec<Story>)> {
        self.loading = false;
        self.failed = !offline && !matches!(result, Ok((_, false)));
        let (stories, cached) = result.ok()?;
        if !cached || self.stories != stories {
            self.revision = self.revision.wrapping_add(1);
        }
        self.stories = stories;
        (!offline && !cached).then(|| (self.revision, self.stories.clone()))
    }

    pub fn is_current(&self, revision: usize) -> bool {
        self.revision == revision
    }
}

fn detail_url(section: &str, id: &str) -> Option<String> {
    if id.len() != 40 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    Some(format!("{LODESTONE}/lodestone/{section}/detail/{id}"))
}

fn story_url(row: &Value, section: &str) -> Option<String> {
    let raw = match &row["url"] {
        Value::Null => "",
        Value::String(s) => s.trim(),
        _ => return None,
    };
    if raw.is_empty() {
        return detail_url(section, row["id"].as_str()?);
    }
    article_url(raw)
}

pub(crate) fn article_url(raw: &str) -> Option<String> {
    // Recognize only article permalinks; never pass through a feed-supplied URL.
    let link = raw.split(['?', '#']).next()?;
    let path = if let Some(path) = link.strip_prefix('/') {
        path
    } else {
        let (scheme, rest) = link.split_once("://")?;
        let (host, path) = rest.split_once('/')?;
        if !(scheme.eq_ignore_ascii_case("https") || scheme.eq_ignore_ascii_case("http"))
            || !host.eq_ignore_ascii_case("na.finalfantasyxiv.com")
        {
            return None;
        }
        path
    };
    let path = path.strip_suffix('/').unwrap_or(path);
    if let Some(id) = path.strip_prefix("lodestone/news/detail/") {
        detail_url("news", id)
    } else {
        detail_url("topics", path.strip_prefix("lodestone/topics/detail/")?)
    }
}

fn parse_feed(bytes: &[u8]) -> Result<Vec<Story>, String> {
    let feed: Value =
        serde_json::from_slice(bytes).map_err(|e| format!("Invalid headline JSON: {e}"))?;
    let mut stories = Vec::new();
    for (key, category, section) in [
        ("pinned", "Pinned", "news"),
        ("topics", "Topics", "topics"),
        ("news", "News", "news"),
    ] {
        let Some(rows) = feed[key].as_array() else {
            continue;
        };
        for row in rows {
            let Some(title) = row["title"]
                .as_str()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            else {
                continue;
            };
            let Some(url) = story_url(row, section) else {
                continue;
            };
            let date = row["date"]
                .as_str()
                .and_then(|s| s.get(..10))
                .unwrap_or_default();
            let category = row["tag"]
                .as_str()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or(category);
            stories.push(Story {
                title: title.into(),
                url,
                date: date.into(),
                category: category.into(),
            });
        }
    }
    stories.sort_by(|a, b| b.date.cmp(&a.date));
    if stories.is_empty() {
        Err("No usable NA Lodestone headlines".into())
    } else {
        Ok(stories)
    }
}

pub(crate) fn read_body(reader: impl Read, limit: u64) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    reader
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > limit {
        return Err("Public response too large".into());
    }
    Ok(bytes)
}

fn cache_path(name: &str) -> Option<PathBuf> {
    Some(crate::files::cache_root()?.join("news").join(name))
}

// Keep one bounded snapshot per feed. Re-parse on every read so cached links
// are subject to exactly the same host/path restrictions as live responses.
pub(crate) fn cached_feed<T>(
    name: &str,
    url: &str,
    limit: u64,
    offline: bool,
    parse: impl Fn(&[u8]) -> Result<T, String>,
) -> Result<(T, bool), String> {
    let response = if offline {
        Err("Offline".into())
    } else {
        get(url, limit)
    };
    with_snapshot(cache_path(name).as_deref(), limit, response, parse)
}

fn with_snapshot<T>(
    path: Option<&Path>,
    limit: u64,
    response: Result<Vec<u8>, String>,
    parse: impl Fn(&[u8]) -> Result<T, String>,
) -> Result<(T, bool), String> {
    let live = response.and_then(|bytes| {
        let parsed = parse(&bytes)?;
        if let Some(path) = path
            && let Some(dir) = path.parent()
            && fs::create_dir_all(dir).is_ok()
            && let Ok(mut file) = tempfile::NamedTempFile::new_in(dir)
            && file.write_all(&bytes).is_ok()
        {
            let _ = file.persist(path);
        }
        Ok((parsed, false))
    });
    live.or_else(|error| {
        if let Some(path) = path
            && let Ok(file) = crate::files::open_cache(path)
            && file.metadata().is_ok_and(|m| m.is_file())
            && let Ok(bytes) = read_body(file, limit)
            && let Ok(parsed) = parse(&bytes)
        {
            return Ok((parsed, true));
        }
        Err(error)
    })
}

pub fn fetch(offline: bool) -> Result<(Vec<Story>, bool), String> {
    cached_feed("headlines.json", FEED, MAX_BYTES, offline, parse_feed)
}

#[cfg(windows)]
pub(crate) fn get(url: &str, limit: u64) -> Result<Vec<u8>, String> {
    use reqwest::{blocking::Client, redirect::Policy};
    use std::{sync::OnceLock, time::Duration};
    // Avoid a console window and external curl.exe lookup on Windows.
    static CLIENT: OnceLock<Result<Client, String>> = OnceLock::new();
    let client = CLIENT
        .get_or_init(|| {
            Client::builder()
                .https_only(true)
                .redirect(Policy::none())
                .connect_timeout(Duration::from_secs(4))
                .timeout(Duration::from_secs(6))
                .user_agent(concat!("Aethergate/", env!("CARGO_PKG_VERSION")))
                .build()
                .map_err(|e| e.to_string())
        })
        .as_ref()
        .map_err(Clone::clone)?;
    let response = client
        .get(url)
        .send()
        .map_err(|e| e.without_url().to_string())?;
    if !response.status().is_success() {
        return Err(format!(
            "Could not load the public feed ({})",
            response.status()
        ));
    }
    read_body(response, limit)
}

#[cfg(unix)]
pub(crate) fn get(url: &str, limit: u64) -> Result<Vec<u8>, String> {
    // -q must come first: never load user curlrc options (cookies, proxies with flags, etc.).
    let mut child = Command::new("curl")
        .args([
            "-q",
            "--globoff",
            "--proto",
            "=https",
            "--fail",
            "--silent",
            "--connect-timeout",
            "4",
            "--max-time",
            "6",
            "--max-filesize",
            &limit.to_string(),
            "--",
            url,
        ])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Could not start curl: {e}"))?;
    let result = read_body(child.stdout.take().expect("piped stdout"), limit);
    if result.is_err() {
        let _ = child.kill();
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    let bytes = result?;
    if !status.success() {
        return Err(format!("Could not load the public feed ({status})"));
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "6b2b9e6e614b2c4d77f23bdfdab74974955204ef";

    #[test]
    fn cached_or_failed_headlines_never_request_images_or_erase_the_last_success() {
        let mut feed = Feed::default();
        let story = Story {
            title: "Patch 7.1".into(),
            category: "News".into(),
            date: String::new(),
            url: String::new(),
        };
        assert_eq!(story.category_label(), "Update");
        assert!(feed.begin());
        assert!(!feed.begin());
        let (revision, _) = feed
            .finish(Ok((vec![story.clone()], false)), false)
            .unwrap();
        assert!(feed.is_current(revision));
        assert!(feed.begin());
        assert!(feed.finish(Err("network".into()), false).is_none());
        assert!(feed.failed);
        assert_eq!(feed.stories, std::slice::from_ref(&story));
        let newer = Story {
            title: "Summer Festival".into(),
            ..story
        };
        assert_eq!(newer.category_label(), "Event");
        assert!(
            feed.finish(Ok((vec![newer.clone()], true)), false)
                .is_none()
        );
        assert!(feed.failed);
        assert!(!feed.is_current(revision));
        assert!(feed.finish(Ok((vec![newer], true)), true).is_none());
        assert!(!feed.failed);
    }

    #[test]
    fn retains_valid_news_and_rechecks_cached_links_and_size() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("snapshot");
        let fetch = |response| with_snapshot(Some(&path), MAX_BYTES, response, parse_feed);
        let live = format!(r#"{{"news":[{{"title":"Maintenance","id":"{ID}"}}]}}"#).into_bytes();
        let (rows, cached) = fetch(Ok(live.clone())).unwrap();
        assert!(!cached);
        assert_eq!(fetch(Err("Offline".into())).unwrap(), (rows.clone(), true));
        let invalid = br#"{"news":[{"title":"Invalid","url":"https://example.org/"}]}"#.to_vec();
        assert_eq!(fetch(Ok(invalid.clone())).unwrap(), (rows, true));
        assert_eq!(fs::read(&path).unwrap(), live);
        for invalid in [invalid, vec![0; MAX_BYTES as usize + 1]] {
            fs::write(&path, invalid).unwrap();
            assert!(fetch(Err("Offline".into())).is_err());
        }
    }

    #[test]
    fn caps_stdout_even_without_a_content_length() {
        use std::io::{Read, repeat};
        assert_eq!(
            read_body(repeat(0).take(MAX_BYTES), MAX_BYTES)
                .unwrap()
                .len() as u64,
            MAX_BYTES
        );
        assert!(read_body(repeat(0), MAX_BYTES).is_err());
    }

    #[test]
    #[ignore = "contacts the public NA headline service"]
    fn live_fetch() {
        let rows = parse_feed(&get(FEED, MAX_BYTES).unwrap()).expect("live NA headlines");
        assert!(!rows.is_empty());
        assert!(rows.iter().all(|s| {
            s.url
                .starts_with("https://na.finalfantasyxiv.com/lodestone/")
        }));
    }

    #[test]
    fn normalizes_only_recognized_article_links() {
        let path = format!("/lodestone/topics/detail/{ID}");
        let expected = format!("https://na.finalfantasyxiv.com{path}");
        for url in [
            path.clone(),
            format!("HTTP://NA.FINALFANTASYXIV.COM{path}/?lang=en#top"),
            expected.clone(),
        ] {
            assert_eq!(
                story_url(&serde_json::json!({"url":url}), "topics"),
                Some(expected.clone()),
                "{url}"
            );
        }
        // Missing/null URLs, like the feed's empty string, can use the official article ID.
        assert_eq!(
            story_url(&serde_json::json!({"id":ID}), "topics"),
            Some(expected)
        );
    }

    #[test]
    fn rejects_non_article_links_even_if_a_valid_id_is_present() {
        let suffix = format!("/lodestone/news/detail/{ID}");
        for prefix in [
            "https://evil.invalid",
            "https://na.finalfantasyxiv.com.evil.invalid",
            "https://na.finalfantasyxiv.com@evil.invalid",
            "https://na.finalfantasyxiv.com:1234",
            "//evil.invalid",
            "https://evil.invalid\\na.finalfantasyxiv.com",
            "javascript:",
            "file://na.finalfantasyxiv.com",
        ] {
            let url = format!("{prefix}{suffix}");
            assert!(
                story_url(&serde_json::json!({"url":url,"id":ID}), "news").is_none(),
                "{url}"
            );
        }
        for url in [
            "/lodestone/news/detail/../other",
            "/lodestone/news/detail/%2f",
            "/login",
            "/logo.png",
        ] {
            assert!(
                story_url(&serde_json::json!({"url":url,"id":ID}), "news").is_none(),
                "{url}"
            );
        }
        assert!(story_url(&serde_json::json!({"url":"","id":"../../other"}), "news").is_none());
    }

    #[test]
    fn reads_news_topics_and_pinned_as_linkable_stories() {
        // Small excerpts from the public NA headline feed; never shipped as fallback news.
        let feed = br#"{
          "news": [{"date":"2026-12-03T08:00:00Z", "title":" FINAL FANTASY XIV Materials Usage Guidelines Revised", "url":"", "id":"200b9dc445bcbb8406f2ab8faea0118e7f4fd5e4", "tag":""}],
          "topics": [{"date":"2026-12-04T08:00:00Z", "title":"FANTASIAN Neo Dimension Collaboration Items Return!", "url":"https://na.finalfantasyxiv.com/lodestone/topics/detail/6b2b9e6e614b2c4d77f23bdfdab74974955204ef", "id":"6b2b9e6e614b2c4d77f23bdfdab74974955204ef"}],
          "pinned": [{"date":"2024-06-06T06:55:00Z", "title":"Be Wary of Phishing Attempts via In-game Messages", "url":"", "id":"3086e92af4c4b8322d4725dbf51dc1b33478ad24", "tag":"Important"}],
          "banner": []
        }"#;
        let rows = parse_feed(feed).unwrap();
        let fields: Vec<_> = rows
            .iter()
            .map(|s| {
                (
                    s.title.as_str(),
                    s.url.as_str(),
                    s.date.as_str(),
                    s.category.as_str(),
                )
            })
            .collect();
        assert_eq!(
            fields,
            [
                (
                    "FANTASIAN Neo Dimension Collaboration Items Return!",
                    "https://na.finalfantasyxiv.com/lodestone/topics/detail/6b2b9e6e614b2c4d77f23bdfdab74974955204ef",
                    "2026-12-04",
                    "Topics"
                ),
                (
                    "FINAL FANTASY XIV Materials Usage Guidelines Revised",
                    "https://na.finalfantasyxiv.com/lodestone/news/detail/200b9dc445bcbb8406f2ab8faea0118e7f4fd5e4",
                    "2026-12-03",
                    "News"
                ),
                (
                    "Be Wary of Phishing Attempts via In-game Messages",
                    "https://na.finalfantasyxiv.com/lodestone/news/detail/3086e92af4c4b8322d4725dbf51dc1b33478ad24",
                    "2024-06-06",
                    "Important"
                ),
            ]
        );
    }
}
