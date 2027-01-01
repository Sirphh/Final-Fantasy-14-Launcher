//! Patch notes from the Lodestone as plain blocks that an interface can lay out itself, and
//! which of them the player has open.

use std::{
    collections::{HashMap, HashSet},
    fs, mem,
};

use super::*;

/// The notes of an expansion take about 500 KB.
const LIMIT: u64 = 2 * 1024 * 1024;
const PICTURES: &str = "news/notes/pictures";
const PICTURES_LIMIT: u64 = 32 * 1024 * 1024;
/// The Lodestone's own are 530 wide.
const PICTURE_WIDTH: u32 = 1060;
/// Notes with fewer letters than this open with every section.
const SHORT: usize = 8000;

/// Patch notes as the Lodestone divides them.
#[derive(Debug, Default)]
pub struct Notes {
    /// What stands before the first section.
    pub intro: Vec<Block>,
    pub sections: Vec<Section>,
}

#[derive(Debug)]
pub struct Section {
    pub title: String,
    /// The larger part that it belongs to, such as "Playable Content".
    pub group: Option<String>,
    pub blocks: Vec<Block>,
}

#[derive(Debug, PartialEq)]
pub enum Block {
    /// A change, and the expansion that all of it needs.
    Heading {
        text: String,
        needs: Option<&'static str>,
    },
    Subheading(String),
    Text(Text),
    Link {
        label: String,
        url: String,
    },
    Table(Table),
    /// The address of a picture, for [`pictures`].
    Picture(String),
}

#[derive(Debug, Default, PartialEq)]
pub struct Text {
    /// May have several lines.
    pub text: String,
    /// How many steps it is indented.
    pub level: usize,
    pub bullet: bool,
    /// A remark that matters less.
    pub aside: bool,
}

#[derive(Debug, PartialEq)]
pub struct Table {
    /// Empty if the table has no titles.
    pub head: Vec<String>,
    pub rows: Vec<Vec<String>>,
    /// The share of the width that each column takes.
    pub widths: Vec<f32>,
}

impl Table {
    /// How many rows show before the player asks for all of them.
    pub const PREVIEW: usize = 20;
}

impl Block {
    fn letters(&self) -> usize {
        match self {
            Self::Heading { text, .. } | Self::Subheading(text) => text.len(),
            Self::Text(text) => text.text.len(),
            Self::Table(table) => table.rows.iter().flatten().map(String::len).sum(),
            Self::Link { .. } | Self::Picture(_) => 0,
        }
    }
}

/// The notes at an address from [`Promotions::patches`], and whether this is a saved copy.
pub fn load(url: &str, offline: bool) -> Result<(Notes, bool), String> {
    let id = url.rsplit('/').next().unwrap_or_default();
    if article_url(url).as_deref() != Some(url) {
        return Err("Not an article on the Lodestone".into());
    }
    let name = format!("notes/{id}.html");
    crate::bulletin::cached_feed(&name, url, LIMIT, offline, |bytes| {
        parse(bytes).ok_or_else(|| "No patch notes found".into())
    })
}

/// Delete the saved notes of patches that are no longer listed.
pub(super) fn forget_all_but(patches: &[PublishedPatch]) {
    let Some(folder) = crate::files::cache_root().map(|root| root.join("news/notes")) else {
        return;
    };
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let name = entry.file_name();
        if let Some(id) = name.to_str().and_then(|name| name.strip_suffix(".html"))
            && !patches.iter().any(|patch| patch.url.ends_with(id))
        {
            let _ = fs::remove_file(entry.path());
        }
    }
}

/// Load the pictures of a section. Those that are missing come back empty.
pub fn pictures(urls: Vec<String>, offline: bool) -> Vec<(String, Option<Artwork>)> {
    let cache = Cache::new(PICTURES);
    let load = |url: &String| {
        let fetch = || {
            if offline {
                None
            } else {
                get(url, IMAGE_LIMIT).ok()
            }
        };
        cached_artwork(&cache, url, PICTURE_WIDTH, fetch)
    };
    let mut loaded = Vec::new();
    for urls in urls.chunks(6) {
        thread::scope(|scope| {
            let jobs: Vec<_> = urls.iter().map(|url| scope.spawn(|| load(url))).collect();
            for (url, job) in urls.iter().zip(jobs) {
                loaded.push((url.clone(), job.join().ok().flatten()));
            }
        });
    }
    cache.prune(PICTURES_LIMIT);
    loaded
}

fn parse(bytes: &[u8]) -> Option<Notes> {
    let doc = document(bytes);
    let article = descendants(&doc).find(|node| has_class(node, "news__detail__wrapper"))?;
    let mut reader = Parser::default();
    reader.children(&article);
    reader.end_block();
    let mut notes = reader.notes;
    notes.sections.retain(|section| !section.blocks.is_empty());
    (!notes.sections.is_empty()).then_some(notes)
}

/// Walks through an article. Text gathers in `lines` until something ends the block.
#[derive(Default)]
struct Parser {
    notes: Notes,
    group: Option<String>,
    needs: Option<&'static str>,
    lines: Vec<(String, bool)>,
    links: Vec<(String, String)>,
    lists: usize,
    bullet: bool,
    /// The entry of a list has its bullet already, so the rest of it stands below its text.
    entry: bool,
    aside: usize,
}

impl Parser {
    fn children(&mut self, node: &Handle) {
        for child in node.children.borrow().iter() {
            self.node(child);
        }
    }

    fn push(&mut self, block: Block) {
        match self.notes.sections.last_mut() {
            Some(section) => section.blocks.push(block),
            None => self.notes.intro.push(block),
        }
    }

    fn section(&mut self, title: String, group: Option<String>) {
        self.end_block();
        self.needs = None;
        let group = group.filter(|group| *group != title);
        if !title.is_empty() {
            self.notes.sections.push(Section {
                title,
                group,
                blocks: Vec::new(),
            });
        }
    }

    fn text(&mut self, text: &str) {
        if self.lines.is_empty() {
            self.lines.push(Default::default());
        }
        let aside = self.aside > 0;
        let (line, asides) = self.lines.last_mut().unwrap();
        let words = text.split_whitespace();
        for (index, word) in words.enumerate() {
            let apart = index > 0 || text.starts_with(char::is_whitespace);
            if apart && !line.is_empty() && !line.ends_with(' ') {
                line.push(' ');
            }
            if line.is_empty() {
                *asides = aside;
            }
            // A line with a remark in its middle is no remark.
            *asides &= aside;
            line.push_str(word);
        }
        if text.ends_with(char::is_whitespace) && !line.is_empty() && !line.ends_with(' ') {
            line.push(' ');
        }
    }

    /// Lines up to here make up a paragraph. Remarks are kept apart.
    fn end_block(&mut self) {
        let lines = mem::take(&mut self.lines);
        let mut blocks: Vec<Text> = Vec::new();
        let level = self.lists.saturating_sub(1);
        let mut gap = false;
        for (line, aside) in lines {
            let line = line.trim_end();
            if line.is_empty() {
                gap = true;
                continue;
            }
            match blocks.last_mut() {
                Some(block) if block.aside == aside => {
                    block.text.push_str(if gap { "\n\n" } else { "\n" });
                    block.text.push_str(line);
                }
                _ => {
                    let bullet = mem::take(&mut self.bullet);
                    blocks.push(Text {
                        text: line.to_owned(),
                        level: level + usize::from(self.entry),
                        bullet,
                        aside,
                    });
                    self.entry |= bullet;
                }
            }
            gap = false;
        }
        for block in blocks {
            self.push(Block::Text(block));
        }
        for (label, url) in mem::take(&mut self.links) {
            self.push(Block::Link { label, url });
        }
    }

    fn block(&mut self, node: &Handle) {
        self.end_block();
        self.children(node);
        self.end_block();
    }

    /// One step further in than what is around it.
    fn list(&mut self, node: &Handle) {
        let outer = mem::take(&mut self.entry);
        self.lists += 1;
        self.block(node);
        self.lists -= 1;
        self.entry = outer;
    }

    fn node(&mut self, node: &Handle) {
        let name = match &node.data {
            NodeData::Text { contents } => return self.text(&contents.borrow()),
            NodeData::Element { name, .. } => name.local.as_ref(),
            _ => return,
        };
        // The table of contents, the explanation of the expansion symbols and the trailer.
        let skipped = ["mdl-nav", "mdl-nav__floating", "mdl-patch", "mdl-youtube"];
        if skipped.iter().any(|class| has_class(node, class)) || has_class(node, "mdl-text__xs") {
            return;
        }
        match name {
            "br" => {
                // A link stands below the line that mentions it.
                if !self.links.is_empty() {
                    self.end_block();
                }
                self.lines.push(Default::default());
            }
            "h1" | "script" | "style" | "iframe" => {}
            "h2" => self.section(content(node), self.group.clone()),
            "h3" if has_class(node, "mdl-title__ancher") => {
                self.group = Some(content(node)).filter(|title| !title.is_empty());
                self.section(self.group.clone().unwrap_or_default(), None);
            }
            "h3" | "h4" | "h5" => {
                self.end_block();
                let text = content(node);
                let needs = self.needs.take();
                if text.is_empty() {
                    self.needs = needs;
                } else if name == "h3" {
                    self.push(Block::Heading { text, needs });
                } else {
                    self.push(Block::Subheading(text));
                }
            }
            "div" if has_class(node, "mdl-patch__heading") => {
                self.end_block();
                // Several symbols mean that only parts of the change need an expansion.
                let mut symbols = descendants(node).filter_map(|node| property(&node, "name"));
                self.needs = match (symbols.next().as_deref(), symbols.next()) {
                    (Some("5.x"), None) => Some("Shadowbringers"),
                    (Some("6.x"), None) => Some("Endwalker"),
                    (Some("7.x"), None) => Some("Dawntrail"),
                    _ => None,
                };
            }
            "div" if has_class(node, "mdl-quest") || has_class(node, "mdl-quest-main") => {
                self.quest(node)
            }
            "a" => self.link(node),
            "img" => {
                if !has_class(node, "mdl-img__visual")
                    && let Some(url) = property(node, "src").and_then(|url| art_url(&url))
                    && url.contains(".finalfantasyxiv.com/t/")
                {
                    self.end_block();
                    self.push(Block::Picture(url));
                }
            }
            "table" => {
                self.end_block();
                if let Some(table) = table(node) {
                    self.push(Block::Table(table));
                }
            }
            "ul" | "ol" | "dl" => {
                self.end_block();
                self.list(node);
            }
            // Some entries only hold another list.
            "li" if has_class(node, "mdl-list__non") => self.block(node),
            "li" | "dt" => {
                self.end_block();
                self.bullet = true;
                let outer = mem::take(&mut self.entry);
                self.block(node);
                self.bullet = false;
                self.entry = outer;
            }
            "dd" => {
                self.end_block();
                self.list(node);
            }
            "span" | "b" | "strong" | "i" | "em" | "u" | "font" | "small" | "sup" => {
                let aside = usize::from(has_class(node, "mdl-color__notes"));
                self.aside += aside;
                self.children(node);
                self.aside -= aside;
            }
            _ => self.block(node),
        }
    }

    fn link(&mut self, node: &Handle) {
        self.children(node);
        let label = content(node);
        if label.is_empty() {
            return;
        }
        if let Some(url) = property(node, "href")
            .filter(|url| !url.starts_with('#'))
            .and_then(|url| promotion_url(&url))
        {
            // Out of its sentence, "here" says nothing.
            let label = match label.as_str() {
                "here" | "Read on" => "Read more",
                label => label.trim_end_matches('.'),
            };
            let mut letters = label.chars();
            let label = letters
                .next()
                .map(|first| first.to_uppercase().chain(letters).collect())
                .unwrap_or_default();
            self.links.push((label, url));
        }
    }

    /// The level, place and person that a quest starts with go on one line.
    fn quest(&mut self, node: &Handle) {
        self.end_block();
        if let Some(title) = descendants(node).find(|node| tag(node, "h4")) {
            self.push(Block::Subheading(content(&title)));
        }
        let start = ["level", "place", "npc"]
            .iter()
            .filter_map(|part| class_text(node, &format!("mdl-quest__{part}")))
            .filter(|text| text != "???")
            .collect::<Vec<_>>()
            .join(" · ");
        let terms = class_text(node, "mdl-quest__terms").unwrap_or_default();
        for (text, aside) in [(start, false), (terms, true)] {
            if !text.is_empty() {
                self.push(Block::Text(Text {
                    text,
                    aside,
                    ..Default::default()
                }));
            }
        }
    }
}

/// A table without the empty columns that the Lodestone puts between the others.
fn table(node: &Handle) -> Option<Table> {
    let lines = |cell: &Handle| {
        let mut parser = Parser::default();
        parser.children(cell);
        let lines = parser.lines.iter().map(|(line, _)| line.trim());
        // Lists and pictures in a cell are rare. Their text is enough.
        let blocks = parser.notes.intro.iter().filter_map(|block| match block {
            Block::Text(text) => Some(text.text.as_str()),
            _ => None,
        });
        let lines: Vec<_> = blocks
            .chain(lines)
            .filter(|line| !line.is_empty())
            .collect();
        lines.join("\n")
    };
    let mut head = Vec::new();
    let mut widths = Vec::new();
    let mut rows: Vec<Vec<String>> = Vec::new();
    for row in descendants(node).filter(|node| tag(node, "tr")) {
        let children = row.children.borrow();
        let cells = || {
            children
                .iter()
                .filter(|node| tag(node, "td") || tag(node, "th"))
        };
        if head.is_empty() && rows.is_empty() && cells().all(|cell| tag(cell, "th")) {
            head = cells().map(lines).collect();
            widths = cells()
                .map(|cell| {
                    let width = property(cell, "width").unwrap_or_default();
                    width.trim_end_matches('%').parse().unwrap_or(0.)
                })
                .collect();
        } else {
            rows.push(cells().map(lines).collect());
        }
    }
    let columns = rows.iter().map(Vec::len).max()?.max(head.len());
    for row in rows.iter_mut().chain([&mut head]) {
        row.resize(columns, String::new());
    }
    widths.resize(columns, 0.);
    let used: Vec<_> = (0..columns)
        .filter(|&i| !head[i].is_empty() || rows.iter().any(|row| !row[i].is_empty()))
        .collect();
    if used.is_empty() {
        return None;
    }
    let pick = |row: Vec<String>| -> Vec<String> {
        let mut row: Vec<_> = row.into_iter().map(Some).collect();
        used.iter().filter_map(|&i| row[i].take()).collect()
    };
    let widths: Vec<f32> = used.iter().map(|&i| widths[i]).collect();
    let even = widths.iter().any(|&width| !(5. ..=100.).contains(&width));
    let head = pick(head);
    Some(Table {
        head: if head.iter().all(String::is_empty) {
            Vec::new()
        } else {
            head
        },
        rows: rows.into_iter().map(pick).collect(),
        widths: if even { vec![1.; used.len()] } else { widths },
    })
}

/// The patches, sections and tables that the player has open. `P` is a picture as the
/// interface shows it.
pub struct Reader<P>(HashMap<String, Patch<P>>);

pub struct Patch<P> {
    pub open: bool,
    pub loading: bool,
    /// Why there are no notes.
    pub failed: bool,
    /// The notes are a saved copy.
    pub saved: bool,
    pub notes: Option<Notes>,
    /// So few that every section opens with them.
    short: bool,
    sections: HashSet<usize>,
    tables: HashSet<(usize, usize)>,
    /// Empty while one loads, and for one that could not be loaded.
    pictures: HashMap<String, Option<P>>,
    missing: HashSet<String>,
}

impl<P> Default for Reader<P> {
    fn default() -> Self {
        Self(HashMap::new())
    }
}

impl<P> Default for Patch<P> {
    fn default() -> Self {
        Self {
            open: false,
            loading: false,
            failed: false,
            saved: false,
            notes: None,
            short: false,
            sections: HashSet::new(),
            tables: HashSet::new(),
            pictures: HashMap::new(),
            missing: HashSet::new(),
        }
    }
}

impl<P> Patch<P> {
    pub fn shows(&self, section: usize) -> bool {
        self.sections.contains(&section)
    }

    pub fn shows_all(&self, section: usize, block: usize) -> bool {
        self.tables.contains(&(section, block))
    }

    pub fn picture(&self, url: &str) -> Option<&P> {
        self.pictures.get(url)?.as_ref()
    }

    /// The picture could not be loaded.
    pub fn misses(&self, url: &str) -> bool {
        self.missing.contains(url)
    }

    pub fn sections(&self) -> impl Iterator<Item = usize> + '_ {
        self.sections.iter().copied()
    }

    pub fn tables(&self) -> impl Iterator<Item = (usize, usize)> + '_ {
        self.tables.iter().copied()
    }

    pub fn pictures(&self) -> impl Iterator<Item = (&str, &P)> {
        let loaded = self.pictures.iter();
        loaded.filter_map(|(url, picture)| Some((url.as_str(), picture.as_ref()?)))
    }

    pub fn missing(&self) -> impl Iterator<Item = &str> {
        self.missing.iter().map(String::as_str)
    }

    /// Open every section if the notes are short.
    fn open_short(&mut self) -> Vec<String> {
        let sections = self.notes.as_ref().filter(|_| self.short);
        let sections = 0..sections.map_or(0, |notes| notes.sections.len());
        sections.flat_map(|i| self.open_section(i)).collect()
    }

    fn open_section(&mut self, section: usize) -> Vec<String> {
        let Some(blocks) = self.notes.as_ref().and_then(|n| n.sections.get(section)) else {
            return Vec::new();
        };
        self.sections.insert(section);
        let mut wanted = Vec::new();
        for block in &blocks.blocks {
            if let Block::Picture(url) = block
                && !self.pictures.contains_key(url)
            {
                self.pictures.insert(url.clone(), None);
                wanted.push(url.clone());
            }
        }
        wanted
    }
}

impl<P> Reader<P> {
    pub fn get(&self, url: &str) -> Option<&Patch<P>> {
        self.0.get(url)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &Patch<P>)> {
        self.0.iter().map(|(url, patch)| (url.as_str(), patch))
    }

    /// Open a patch. Returns whether its notes still have to be loaded, or the pictures to load.
    pub fn open(&mut self, url: &str) -> (bool, Vec<String>) {
        let patch = self.0.entry(url.to_owned()).or_default();
        let opens = !mem::replace(&mut patch.open, true);
        let load = !patch.loading && patch.notes.is_none();
        if load {
            patch.loading = true;
            patch.failed = false;
        }
        (
            load,
            if opens {
                patch.open_short()
            } else {
                Vec::new()
            },
        )
    }

    /// Close a patch and its sections. Returns the pictures, which nothing shows any more.
    pub fn close(&mut self, url: &str) -> Vec<P> {
        let Some(patch) = self.0.get_mut(url) else {
            return Vec::new();
        };
        patch.open = false;
        patch.sections.clear();
        patch.tables.clear();
        patch.missing.clear();
        let pictures = mem::take(&mut patch.pictures);
        pictures.into_values().flatten().collect()
    }

    /// Close every other patch, so that this one is near the top. Returns their pictures.
    pub fn close_others(&mut self, url: &str) -> Vec<P> {
        let others: Vec<_> = self.0.keys().filter(|key| *key != url).cloned().collect();
        others.iter().flat_map(|url| self.close(url)).collect()
    }

    /// Ask for the notes again that the player opens next. They may have changed.
    pub fn forget_closed(&mut self) {
        self.0.retain(|_, patch| patch.open || patch.loading);
    }

    /// Returns the pictures to load.
    pub fn finish(&mut self, url: &str, result: Result<(Notes, bool), String>) -> Vec<String> {
        let Some(patch) = self.0.get_mut(url) else {
            return Vec::new();
        };
        patch.loading = false;
        patch.failed = result.is_err();
        let Ok((notes, saved)) = result else {
            return Vec::new();
        };
        let blocks = notes.sections.iter().flat_map(|section| &section.blocks);
        let short = blocks.map(Block::letters).sum::<usize>() < SHORT;
        patch.saved = saved;
        patch.short = short;
        patch.notes = Some(notes);
        if patch.open {
            patch.open_short()
        } else {
            Vec::new()
        }
    }

    /// Open or close a section. Returns the pictures to load.
    pub fn toggle_section(&mut self, url: &str, section: usize) -> Vec<String> {
        let Some(patch) = self.0.get_mut(url).filter(|patch| patch.open) else {
            return Vec::new();
        };
        if patch.sections.remove(&section) {
            Vec::new()
        } else {
            patch.open_section(section)
        }
    }

    pub fn show_all(&mut self, url: &str, section: usize, block: usize) {
        if let Some(patch) = self.0.get_mut(url) {
            patch.tables.insert((section, block));
        }
    }

    /// Returns the pictures that came too late.
    pub fn show_pictures(&mut self, url: &str, loaded: Vec<(String, Option<P>)>) -> Vec<P> {
        let mut late = Vec::new();
        let mut patch = self.0.get_mut(url);
        for (url, picture) in loaded {
            let slot = patch.as_mut().and_then(|patch| {
                if picture.is_none() && patch.pictures.contains_key(&url) {
                    patch.missing.insert(url.clone());
                }
                patch.pictures.get_mut(&url)
            });
            match slot {
                Some(slot) => late.extend(mem::replace(slot, picture)),
                None => late.extend(picture),
            }
        }
        late
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &[u8] = include_bytes!("../../tests/fixtures/lodestone/patch_notes.html");
    const URL: &str = "https://na.finalfantasyxiv.com/lodestone/topics/detail/0";
    const ART: &str = "https://img.finalfantasyxiv.com/t/0000_";

    fn text(text: &str, level: usize, bullet: bool, aside: bool) -> Block {
        Block::Text(Text {
            text: text.into(),
            level,
            bullet,
            aside,
        })
    }

    fn cells(cells: &[&str]) -> Vec<String> {
        cells.iter().map(|cell| cell.to_string()).collect()
    }

    #[test]
    fn notes_keep_their_sections_and_order() {
        let notes = parse(PAGE).unwrap();
        assert_eq!(
            notes.intro,
            [
                text(
                    "We are proud to present these notes.\n\nThey have two parts.",
                    0,
                    false,
                    false
                ),
                text("* Updated later.", 0, false, true),
            ]
        );
        let sections = notes.sections.iter();
        let sections: Vec<_> = sections
            .map(|section| (section.title.as_str(), section.group.as_deref()))
            .collect();
        assert_eq!(
            sections,
            [
                ("Quests", Some("Playable Content")),
                ("Housing", Some("Playable Content")),
                ("System", None),
                ("New Items", None),
            ]
        );
        assert_eq!(
            notes.sections[0].blocks,
            [
                Block::Heading {
                    text: "New quests have been added.".into(),
                    needs: Some("Dawntrail"),
                },
                Block::Picture(format!("{ART}0.png?1")),
                Block::Picture(format!("{ART}1.png?1")),
                Block::Subheading("A Fixture's Footsteps".into()),
                text("Level 100 · Solution Nine (X:12.6 Y:6.0)", 0, false, false),
                text("Players must first complete another quest.", 0, false, true),
                // Only a part of this change needs an expansion.
                Block::Heading {
                    text: "Places have changed.".into(),
                    needs: None,
                },
                text("Mist\nSold by:", 1, true, false),
                text("The Goblet", 2, true, false),
                text("* Not in winter.", 2, false, true),
                text("Read more about it here.", 0, false, false),
                Block::Link {
                    label: "Read more".into(),
                    url: "https://na.finalfantasyxiv.com/lodestone/playguide/".into(),
                },
                text("A later line, up or away.", 0, false, false),
            ]
        );
    }

    #[test]
    fn tables_lose_their_empty_columns() {
        let notes = parse(PAGE).unwrap();
        assert_eq!(
            notes.sections[1].blocks,
            [
                Block::Subheading("Cottages".into()),
                Block::Table(Table {
                    head: cells(&["Before", "After"]),
                    rows: vec![cells(&["200", "300"])],
                    widths: vec![47., 47.],
                }),
            ]
        );
        let [Block::Table(items)] = &notes.sections[3].blocks[..] else {
            panic!("{:?}", notes.sections[3]);
        };
        assert_eq!(items.head, ["Item", "Category"]);
        assert_eq!(items.widths, [1., 1.]);
        assert_eq!(items.rows.len(), 24);
        assert_eq!(
            items.rows[0],
            ["Fixture Sword 1\nGladiator's Arm", "Item Level: 601"]
        );
    }

    #[test]
    fn other_pages_are_no_notes() {
        assert!(parse(b"<html><body>Maintenance</body></html>").is_none());
        assert!(parse(b"<div class=news__detail__wrapper><p>An event</p></div>").is_none());
        for url in ["", "https://example.org/lodestone/topics/detail/0", URL] {
            assert!(load(url, true).is_err(), "{url}");
        }
    }

    fn finished() -> Result<(Notes, bool), String> {
        Ok((parse(PAGE).unwrap(), false))
    }

    /// The notes of a large patch.
    fn long() -> Result<(Notes, bool), String> {
        let mut notes = parse(PAGE).unwrap();
        let words = text(&"word ".repeat(SHORT / 5), 0, false, false);
        notes.sections[1].blocks.push(words);
        Ok((notes, true))
    }

    #[test]
    fn short_notes_open_with_every_section() {
        let mut reader = Reader::default();
        assert_eq!(reader.open(URL), (true, Vec::new()));
        assert!(reader.get(URL).unwrap().loading);
        // Another click while the notes load.
        assert_eq!(reader.open(URL), (false, Vec::new()));
        let wanted = reader.finish(URL, finished());
        assert_eq!(wanted, [format!("{ART}0.png?1"), format!("{ART}1.png?1")]);
        let [first, second] = &wanted[..] else {
            panic!("{wanted:?}")
        };
        let patch = reader.get(URL).unwrap();
        assert!(!patch.loading && !patch.saved && (0..4).all(|i| patch.shows(i)));
        let loaded = vec![(first.clone(), Some(1)), (second.clone(), None)];
        assert!(reader.show_pictures(URL, loaded).is_empty());
        let patch = reader.get(URL).unwrap();
        assert_eq!(patch.picture(first), Some(&1));
        assert!(!patch.misses(first) && patch.misses(second));

        reader.show_all(URL, 3, 0);
        assert!(reader.get(URL).unwrap().shows_all(3, 0));
        // What a closed patch showed is no longer needed, except for its text.
        assert_eq!(reader.close(URL), [1]);
        let patch = reader.get(URL).unwrap();
        assert!(!patch.open && !patch.shows(0) && !patch.shows_all(3, 0) && !patch.misses(second));
        assert_eq!(reader.open(URL), (false, wanted));
        assert!(reader.get(URL).unwrap().shows(3));
    }

    #[test]
    fn long_notes_open_section_by_section() {
        let mut reader = Reader::default();
        reader.open(URL);
        assert!(reader.finish(URL, long()).is_empty());
        let patch = reader.get(URL).unwrap();
        assert!(patch.saved && patch.sections().count() == 0);
        assert_eq!(reader.toggle_section(URL, 0).len(), 2);
        assert!(reader.get(URL).unwrap().shows(0));
        assert!(reader.toggle_section(URL, 0).is_empty());
        assert!(!reader.get(URL).unwrap().shows(0));
        // These pictures load already.
        assert!(reader.toggle_section(URL, 0).is_empty());
        assert!(reader.toggle_section(URL, 99).is_empty());

        // They arrive after the patch was closed.
        reader.close(URL);
        assert!(reader.toggle_section(URL, 0).is_empty());
        let late = vec![(format!("{ART}0.png?1"), Some(7))];
        assert_eq!(reader.show_pictures(URL, late), [7]);
        assert_eq!(
            reader.show_pictures("gone", vec![(String::new(), Some(8))]),
            [8]
        );
    }

    #[test]
    fn closed_and_failed_notes_are_asked_for_again() {
        let mut reader = Reader::<u8>::default();
        reader.open(URL);
        reader.open("other");
        reader.finish(URL, Err("offline".into()));
        assert!(reader.get(URL).unwrap().failed);
        assert!(reader.open(URL).0);
        assert!(!reader.get(URL).unwrap().failed);
        assert_eq!(reader.finish(URL, finished()).len(), 2);

        // The other one is still on its way, and stays closed when it arrives.
        reader.close_others(URL);
        assert!(reader.get(URL).unwrap().open && !reader.get("other").unwrap().open);
        reader.forget_closed();
        assert!(reader.get("other").is_some());
        assert!(reader.finish("other", finished()).is_empty());
        reader.forget_closed();
        assert!(reader.get("other").is_none() && reader.get(URL).is_some());
        assert!(reader.finish("other", finished()).is_empty());
    }
}
