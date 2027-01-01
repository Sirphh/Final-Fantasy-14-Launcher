//! The patch notes, which open in place: first a patch, then its sections.
use aethergate_core::lodestone::notes::{self, Block, Patch, Reader, Section, Table};
use serde_json::{Map, Value, json};

use crate::{
    Model,
    images::{self, Image},
};

struct Picture {
    image: Image,
    size: (u32, u32),
}

/// What the notes say is much longer than what is open, and changes less often. So they
/// reach the interface apart.
#[derive(Default)]
pub(super) struct Notes {
    reader: Reader<Picture>,
    changed: bool,
    turned: bool,
}

impl Notes {
    pub(super) fn start(&mut self) {
        self.changed = true;
        self.turned = true;
    }

    pub(super) fn forget_closed(&mut self) {
        self.reader.forget_closed();
        self.start();
    }
}

impl Model {
    pub(crate) fn notes_command(&mut self, action: &str, value: &str) {
        self.content.notes.turned = true;
        let mut parts = value.split(' ');
        let url = parts.next().unwrap_or_default();
        let mut number = || parts.next().and_then(|part| part.parse::<usize>().ok());
        let reader = &mut self.content.notes.reader;
        match action {
            "notes.toggle" if reader.get(url).is_some_and(|patch| patch.open) => {
                reader.close(url);
            }
            "notes.toggle" | "notes.retry" => self.open_patch(url),
            "notes.read" => {
                reader.close_others(url);
                self.open_patch(url);
            }
            "notes.section" => {
                if let Some(section) = number() {
                    let pictures = reader.toggle_section(url, section);
                    self.load_note_pictures(url, pictures);
                }
            }
            "notes.table" => {
                if let (Some(section), Some(block)) = (number(), number()) {
                    reader.show_all(url, section, block);
                }
            }
            _ => {}
        }
    }

    fn open_patch(&mut self, url: &str) {
        let patches = &self.content.promotions.patches;
        if !patches.iter().any(|patch| patch.url == url) {
            return;
        }
        let (load, pictures) = self.content.notes.reader.open(url);
        if !load {
            return self.load_note_pictures(url, pictures);
        }
        self.content.notes.changed = true;
        let offline = self.offline;
        let address = url.to_owned();
        let url = url.to_owned();
        self.work(
            move || notes::load(&address, offline),
            move |m, result| {
                m.content.notes.start();
                let pictures = m.content.notes.reader.finish(&url, result);
                m.load_note_pictures(&url, pictures);
            },
        );
    }

    fn load_note_pictures(&self, url: &str, pictures: Vec<String>) {
        if pictures.is_empty() {
            return;
        }
        let offline = self.offline;
        let url = url.to_owned();
        self.work(
            move || {
                notes::pictures(pictures, offline)
                    .into_iter()
                    .map(|(url, picture)| {
                        let picture = picture.map(|picture| Picture {
                            size: picture.dimensions(),
                            image: images::put(picture),
                        });
                        (url, picture)
                    })
                    .collect()
            },
            move |m, loaded| {
                m.content.notes.turned = true;
                m.content.notes.reader.show_pictures(&url, loaded);
            },
        );
    }

    /// What the notes say, by their address.
    pub(crate) fn take_notes_view(&mut self) -> Option<Value> {
        let notes = &mut self.content.notes;
        std::mem::take(&mut notes.changed).then(|| view(&notes.reader, notes_view))
    }

    /// What is open of them.
    pub(crate) fn take_reading_view(&mut self) -> Option<Value> {
        let notes = &mut self.content.notes;
        std::mem::take(&mut notes.turned).then(|| view(&notes.reader, reading_view))
    }
}

fn view(reader: &Reader<Picture>, patch: fn(&Patch<Picture>) -> Value) -> Value {
    let patches = reader.iter().map(|(url, notes)| (url.into(), patch(notes)));
    patches.collect::<Map<_, _>>().into()
}

fn notes_view(patch: &Patch<Picture>) -> Value {
    let notes = patch.notes.as_ref();
    let blocks = |blocks: &[Block]| blocks.iter().map(block_view).collect::<Vec<_>>();
    let section = |section: &Section| {
        json!({
            "title": section.title, "group": section.group.as_deref().unwrap_or_default(),
            "blocks": blocks(&section.blocks),
        })
    };
    json!({
        "loading": patch.loading, "failed": patch.failed, "saved": patch.saved,
        "intro": notes.map(|notes| blocks(&notes.intro)).unwrap_or_default(),
        "sections": notes.map_or(Vec::new(), |notes| notes.sections.iter().map(section).collect()),
    })
}

fn reading_view(patch: &Patch<Picture>) -> Value {
    let pictures = patch.pictures().map(|(url, picture)| {
        let (width, height) = picture.size;
        let view = json!({"source": picture.image.url(), "width": width, "height": height});
        (url.to_owned(), view)
    });
    let mut sections: Vec<_> = patch.sections().collect();
    let mut tables: Vec<_> = patch.tables().map(|(s, b)| format!("{s} {b}")).collect();
    let mut missing: Vec<_> = patch.missing().collect();
    // An unchanged view must not look like a change.
    sections.sort_unstable();
    tables.sort_unstable();
    missing.sort_unstable();
    json!({
        "open": patch.open, "sections": sections, "tables": tables,
        "pictures": pictures.collect::<Map<_, _>>(), "missing": missing,
    })
}

fn block_view(block: &Block) -> Value {
    match block {
        Block::Heading { text, needs } => {
            json!({"kind": "heading", "text": text, "needs": needs.unwrap_or_default()})
        }
        Block::Subheading(text) => json!({"kind": "subheading", "text": text}),
        Block::Text(text) => json!({
            "kind": "text", "text": text.text, "level": text.level, "bullet": text.bullet,
            "aside": text.aside,
        }),
        Block::Link { label, url } => json!({"kind": "link", "text": label, "url": url}),
        Block::Picture(url) => json!({"kind": "picture", "url": url}),
        Block::Table(table) => {
            let all: f32 = table.widths.iter().sum();
            let widths: Vec<_> = table.widths.iter().map(|width| width / all).collect();
            json!({
                "kind": "table", "head": table.head, "rows": table.rows, "widths": widths,
                "preview": Table::PREVIEW,
            })
        }
    }
}
