//! The patch notes, which open in place: first a patch, then its sections.
use super::*;
use aethergate_core::lodestone::notes::{self, Block, Patch, Section, Table};

/// Longer lines are hard to read.
pub(super) const WIDTH: f32 = 960.;
/// How far each level is indented, and the room that a bullet takes.
const STEP: f32 = 18.;
/// The size of most of the Lodestone's pictures. It holds their place while they load.
const PICTURE: (f32, f32) = (530., 298.);
/// The padding and border of a card.
const INSET: f32 = 17.;

type Open = Patch<artwork::Picture>;

/// A name for a part of a patch. None has a thousand sections or blocks.
fn part(name: &'static str, path: [usize; 3]) -> ElementId {
    let [patch, section, block] = path;
    (name, (patch * 1000 + section) * 10_000 + block).into()
}

impl Launcher {
    /// Open an article. Patch notes open in the launcher.
    pub(crate) fn read(&mut self, url: &str, cx: &mut Context<Self>) {
        if self.promotions.patches.iter().any(|patch| patch.url == url) {
            self.navigate(Page::Patches, cx);
            for picture in self.notes.close_others(url) {
                picture.release(cx);
            }
            self.open_patch(url.to_owned(), cx);
        } else {
            cx.open_url(url);
        }
    }

    pub(crate) fn open_patch(&mut self, url: String, cx: &mut Context<Self>) {
        cx.notify();
        let (load, pictures) = self.notes.open(&url);
        if !load {
            return self.load_note_pictures(url, pictures, cx);
        }
        let offline = self.offline;
        let address = url.clone();
        let job = unblock(move || notes::load(&address, offline));
        cx.spawn(async move |view, cx| {
            let result = job.await;
            let _ = view.update(cx, |s, cx| {
                let pictures = s.notes.finish(&url, result);
                s.load_note_pictures(url, pictures, cx);
                cx.notify();
            });
        })
        .detach();
    }

    fn close_patch(&mut self, url: &str, cx: &mut Context<Self>) {
        for picture in self.notes.close(url) {
            picture.release(cx);
        }
        cx.notify();
    }

    fn load_note_pictures(&mut self, url: String, pictures: Vec<String>, cx: &mut Context<Self>) {
        if pictures.is_empty() {
            return;
        }
        let offline = self.offline;
        let job = unblock(move || {
            let show = |picture| artwork::Picture::new(artwork::render_image(picture));
            notes::pictures(pictures, offline)
                .into_iter()
                .map(|(url, picture)| (url, picture.map(show)))
                .collect()
        });
        cx.spawn(async move |view, cx| {
            let loaded = job.await;
            let _ = view.update(cx, |s, cx| {
                for late in s.notes.show_pictures(&url, loaded) {
                    late.release(cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn patch_page(&self, width: f32, p: &Palette, cx: &mut Context<Self>) -> Div {
        let patches = &self.promotions.patches;
        let status = if self.promotions_loading {
            "Loading patch notes…"
        } else if self.offline && patches.is_empty() {
            "Offline · No saved patch notes."
        } else if patches.is_empty() {
            "The Lodestone patch archive is unavailable."
        } else if self.offline {
            "Offline · Saved patch notes"
        } else if self.promotions.cached {
            "Refresh failed · Saved patch notes"
        } else {
            "Latest patch series on the Lodestone"
        };
        let mut list = div().flex().flex_col();
        for (index, patch) in patches.iter().enumerate() {
            let opened = self.notes.get(&patch.url).filter(|patch| patch.open);
            let url = patch.url.clone();
            let open = opened.is_some();
            list = list
                .child(p.line())
                .child(
                    fold(p, ("patch", index), open)
                        .min_h(px(44.))
                        .child(
                            text(patch.title.clone(), 16., p.ink)
                                .font_weight(FontWeight::SEMIBOLD)
                                .min_w(px(0.))
                                .flex_1(),
                        )
                        .child(chevron(open, p))
                        .on_click(cx.listener(move |s, _, _, cx| {
                            if open {
                                s.close_patch(&url, cx);
                            } else {
                                s.open_patch(url.clone(), cx);
                            }
                        })),
                )
                .children(opened.map(|notes| {
                    self.patch_notes(index, &patch.url, notes, width - 2. * INSET, p, cx)
                }));
        }
        p.card()
            .child(
                div()
                    .flex()
                    .gap_2()
                    .items_center()
                    .flex_wrap()
                    .child(
                        text("Patch Notes", 22., p.ink)
                            .font_weight(FontWeight::SEMIBOLD)
                            .mr_auto(),
                    )
                    .when(!self.offline && !self.promotions_loading, |row| {
                        row.child(
                            p.button("reload-patches", "Refresh")
                                .on_click(cx.listener(|s, _, _, cx| s.refresh_promotions(cx))),
                        )
                    })
                    .child(p.link("patch-archive", "Full archive ↗", PATCHES)),
            )
            .child(text(status, 13., p.muted))
            .child(list)
    }

    fn patch_notes(
        &self,
        index: usize,
        url: &str,
        patch: &Open,
        width: f32,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let notice = if patch.loading {
            Some("Loading the notes…")
        } else if patch.failed && self.offline {
            Some("These notes were not saved before you went offline.")
        } else if patch.failed {
            Some("The Lodestone did not send these notes.")
        } else if patch.saved && !self.offline {
            Some("The Lodestone is unavailable. This is a saved copy.")
        } else {
            None
        };
        let address = url.to_owned();
        let links =
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .when(patch.failed && !self.offline, |row| {
                    row.child(p.button(("retry-patch", index), "Retry").on_click(
                        cx.listener(move |s, _, _, cx| s.open_patch(address.clone(), cx)),
                    ))
                })
                .child(
                    p.link(("patch-site", index), "Open on the Lodestone ↗", url)
                        .ml(px(-5.)),
                );
        let notes = patch.notes.as_ref();
        let intro = notes.into_iter().flat_map(|notes| notes.intro.iter());
        let blocks = intro
            .enumerate()
            // Only sections have pictures and long tables.
            .map(|(i, block)| self.note(block, [index, 999, i], url, patch, width, p, cx));
        let blocks: Vec<_> = blocks.collect();
        let sections = notes.into_iter().flat_map(|notes| notes.sections.iter());
        let sections: Vec<_> = sections
            .enumerate()
            .map(|(i, section)| self.note_section(section, [index, i], url, patch, width, p, cx))
            .collect();
        div()
            .pt_2()
            .pb_3()
            .flex()
            .flex_col()
            .gap_2()
            .children(notice.map(|notice| text(notice, 13., p.muted)))
            .children(blocks)
            .child(links)
            .child(div().flex().flex_col().children(sections))
    }

    #[allow(clippy::too_many_arguments)]
    fn note_section(
        &self,
        section: &Section,
        [index, number]: [usize; 2],
        url: &str,
        patch: &Open,
        width: f32,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let open = patch.shows(number);
        let address = url.to_owned();
        let row = fold(p, part("patch-section", [index, number, 0]), open)
            .min_h(px(36.))
            .when(!open, |row| row.bg(rgb(p.raised)))
            .child(text(section.title.clone(), 14., p.ink).font_weight(FontWeight::SEMIBOLD))
            .child(
                text(section.group.clone().unwrap_or_default(), 12., p.muted)
                    .min_w(px(0.))
                    .flex_1()
                    .line_clamp(1)
                    .text_ellipsis(),
            )
            .child(chevron(open, p))
            .on_click(cx.listener(move |s, _, _, cx| {
                let pictures = s.notes.toggle_section(&address, number);
                s.load_note_pictures(address.clone(), pictures, cx);
                cx.notify();
            }));
        let blocks: Vec<_> = if open {
            let blocks = section.blocks.iter().enumerate();
            blocks
                .map(|(i, block)| {
                    let path = [index, number, i];
                    self.note(block, path, url, patch, width - 2. * STEP, p, cx)
                })
                .collect()
        } else {
            Vec::new()
        };
        div().pt(px(6.)).child(row).when(open, |view| {
            view.child(
                div()
                    .px(px(STEP))
                    .pt_1()
                    .pb_3()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .children(blocks),
            )
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn note(
        &self,
        block: &Block,
        path: [usize; 3],
        url: &str,
        patch: &Open,
        width: f32,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        match block {
            Block::Heading { text: title, needs } => div()
                .pt_3()
                .child(
                    text(title.clone(), 15., p.ink)
                        .line_height(px(22.))
                        .font_weight(FontWeight::SEMIBOLD),
                )
                .children(needs.map(|name| text(format!("Requires {name}"), 11., p.muted))),
            Block::Subheading(title) => text(title.clone(), 13., p.ink)
                .pt_1()
                .line_height(px(20.))
                .font_weight(FontWeight::SEMIBOLD),
            Block::Text(note) => {
                let (size, color) = if note.aside {
                    (12., p.muted)
                } else {
                    (13., p.ink)
                };
                let words = text(note.text.clone(), size, color)
                    .min_w(px(0.))
                    .flex_1()
                    .line_height(px(20.));
                div()
                    .pl(px(STEP * note.level as f32))
                    .flex()
                    .when(note.bullet, |row| {
                        row.child(
                            text("•", 13., p.muted)
                                .flex_none()
                                .w(px(STEP))
                                .line_height(px(20.)),
                        )
                    })
                    .child(words)
            }
            Block::Link { label, url } => div().flex().child(
                p.link(part("note-link", path), format!("{label} ↗"), url.clone())
                    .ml(px(-5.)),
            ),
            Block::Picture(picture) => {
                let frame = div().py_1();
                let fit = |(wide, high): (f32, f32)| {
                    let shown = wide.min(PICTURE.0).min(width).max(1.);
                    (shown, high * shown / wide)
                };
                match patch.picture(picture) {
                    Some(picture) => {
                        let (width, height) = fit(picture.size());
                        frame.child(picture.image(width, height).rounded(px(6.)))
                    }
                    None if patch.misses(picture) => {
                        frame.child(text("This picture is unavailable.", 12., p.muted))
                    }
                    None => {
                        let (width, height) = fit(PICTURE);
                        let place = div().w(px(width)).h(px(height));
                        frame.child(place.rounded(px(6.)).bg(rgb(p.raised)))
                    }
                }
            }
            Block::Table(table) => {
                let [_, section, block] = path;
                let whole = table.rows.len() <= Table::PREVIEW || patch.shows_all(section, block);
                let rows = if whole {
                    table.rows.len()
                } else {
                    Table::PREVIEW
                };
                let address = url.to_owned();
                note_table(table, rows, p).when(!whole, |view| {
                    let label = format!("Show all {} rows", table.rows.len());
                    view.child(
                        div().pt_2().flex().child(
                            p.button(part("whole-table", path), label)
                                .on_click(cx.listener(move |s, _, _, cx| {
                                    s.notes.show_all(&address, section, block);
                                    cx.notify();
                                })),
                        ),
                    )
                })
            }
        }
    }
}

/// A row that opens what is under it.
fn fold(p: &Palette, id: impl Into<ElementId>, open: bool) -> Stateful<Div> {
    p.control(id)
        .w_full()
        .px(px(10.))
        .flex()
        .items_center()
        .gap(px(10.))
        .when(open, |row| row.bg(rgb(p.selected)))
        .hover(|s| s.bg(rgb(p.hover)))
}

fn chevron(open: bool, p: &Palette) -> Div {
    text(if open { "⌄" } else { "›" }, 20., p.accent)
        .flex_none()
        .w(px(12.))
        .text_center()
}

fn note_table(table: &Table, rows: usize, p: &Palette) -> Div {
    let all: f32 = table.widths.iter().sum();
    let row = |cells: &[String], head: bool| {
        let cells = cells.iter().zip(&table.widths).map(|(cell, width)| {
            let color = if head { p.muted } else { p.ink };
            text(cell.clone(), if head { 12. } else { 13. }, color)
                .w(relative(width / all))
                .min_w(px(0.))
                .pr_3()
                .line_height(px(19.))
                .when(head, |cell| cell.font_weight(FontWeight::SEMIBOLD))
        });
        div()
            .py(px(5.))
            .flex()
            .border_b_1()
            .border_color(rgb(p.rule))
            .children(cells)
    };
    div()
        .children((!table.head.is_empty()).then(|| row(&table.head, true)))
        .children(table.rows.iter().take(rows).map(|cells| row(cells, false)))
}
