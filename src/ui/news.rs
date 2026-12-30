use super::*;
use crate::artwork::{Bundled, TileArt};
use bulletin::Story;
use chrono::NaiveDate;

/// Widest that the News page gets.
pub(super) const WIDTH: f32 = 1200.;
/// Narrowest that one of its cards gets, and the space between them.
const CARD: f32 = 280.;
const GAP: f32 = 14.;
/// Height of a topic's banner on the Lodestone for each pixel of its width.
const BANNER: f32 = 188. / 720.;

/// How many cards of at least `card` fit side by side, up to `most`.
fn columns(width: f32, card: f32, most: u16) -> u16 {
    (((width + GAP) / (card + GAP)) as u16).clamp(1, most)
}

fn category(story: &Story) -> &'static str {
    let title = story.title.to_ascii_lowercase();
    match story.category.as_str() {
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

fn category_label(story: &Story, scale: f32) -> Div {
    let label = category(story);
    let bg = match label {
        "Maintenance" => 0x6e3044,
        "Update" => 0x305636,
        "Event" => 0x553b70,
        _ => 0x2a3c5a,
    };
    text(label, 12. * scale, 0xf3f5fb)
        .flex_none()
        .w(px(88. * scale))
        .line_height(px(22. * scale))
        .text_center()
        .rounded(px(4. * scale))
        .bg(rgb(bg))
}

/// Break a title into lines that fit `room`, between words only. GPUI would
/// also break before "!" and ")", which many headlines end with.
fn lines(title: &str, room: f32, width: impl Fn(char) -> f32) -> String {
    let mut lines = String::new();
    let mut used = 0.;
    for word in title.split_whitespace() {
        let word_width: f32 = word.chars().map(&width).sum();
        if !lines.is_empty() {
            let after_space = used + width(' ');
            let fits = after_space + word_width <= room;
            lines.push(if fits { ' ' } else { '\n' });
            used = if fits { after_space } else { 0. };
        }
        lines.push_str(word);
        used += word_width;
    }
    lines
}

struct Tile<'a> {
    label: &'static str,
    title: &'a str,
    url: &'a str,
    art: TileArt,
}

impl Launcher {
    fn feed_notice(&self) -> Option<&'static str> {
        let empty = self.stories.is_empty();
        if self.offline {
            Some(if empty {
                "Offline mode · Lodestone news is paused."
            } else {
                "Offline · Saved headlines"
            })
        } else if self.loading {
            Some(if empty {
                "Loading Lodestone news…"
            } else {
                "Refreshing…"
            })
        } else if self.feed_error.is_some() {
            Some(if empty {
                "Lodestone news is unavailable."
            } else {
                "Refresh failed · Saved headlines"
            })
        } else {
            None
        }
    }

    /// Home's News panel, with as many headlines as `rows` allows.
    pub(super) fn headlines(
        &self,
        rows: usize,
        s: f32,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let empty = self.stories.is_empty();
        let edge = translucent(p.rule, 0.73);
        let line = || div().h(px(1.)).w_full().flex_none().bg(edge);
        let notice = self.feed_notice().map(|message| {
            div()
                .min_w(px(0.))
                .flex()
                .items_center()
                .gap_2()
                .child(text(message, 12. * s, p.muted).whitespace_nowrap())
                .when(self.feed_error.is_some() && !self.loading, |row| {
                    row.child(
                        p.text_link("retry-news", "Retry", 12. * s, p.link)
                            .flex_none()
                            .px_1()
                            .on_click(cx.listener(|s, _, _, cx| s.refresh(cx))),
                    )
                })
        });
        let (beside, instead) = if empty {
            (None, notice)
        } else {
            (notice, None)
        };
        let mut card = div()
            .h(px(super::home::news_height(rows) * s))
            .min_w(px(0.))
            .px(px(18. * s))
            .pb(px(5. * s))
            .flex()
            .flex_col()
            .rounded(px(8. * s))
            .border_1()
            .border_color(edge)
            .bg(translucent(mix(p.canvas, p.surface, 0.72), 0.92))
            .child(
                div()
                    .flex_none()
                    .h(px(45. * s))
                    .pt(px(4. * s))
                    .flex()
                    .items_center()
                    .gap(px(12. * s))
                    .child(text("News", 21. * s, p.ink).font_weight(FontWeight::BOLD))
                    .children(beside.map(|notice| notice.pt(px(4. * s))))
                    .child(div().flex_1())
                    .child(
                        p.text_link("view-news", "View All", 13. * s, p.link)
                            .flex_none()
                            .mt(px(8. * s))
                            .mr(px(-2.))
                            .flex()
                            .items_center()
                            .gap(px(4. * s))
                            .child(text("↗", 10. * s, p.link))
                            .on_click(cx.listener(|s, _, _, cx| s.navigate(Page::News, cx))),
                    ),
            )
            .child(line());
        if empty {
            return card
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .items_center()
                        .justify_center()
                        .children(instead),
                )
                .child(line())
                .child(self.resource_links(p));
        }
        for (index, story) in self.stories.iter().take(rows).enumerate() {
            let date = NaiveDate::parse_from_str(&story.date, "%Y-%m-%d")
                .map(|d| d.format("%b %-d").to_string())
                .unwrap_or_default();
            let url = story.url.clone();
            card = card.when(index > 0, |card| card.child(line())).child(
                p.control(("story", index))
                    .flex_1()
                    .min_h(px(0.))
                    // Room for the hover fill, without moving the text.
                    .mx(px(-7.))
                    .px(px(6.))
                    .flex()
                    .items_center()
                    .gap(px(14. * s))
                    .hover(|s| s.bg(rgb(p.hover)))
                    .child(category_label(story, s))
                    .child(
                        text(story.title.clone(), 14. * s, p.ink)
                            .min_w(px(0.))
                            .flex_1()
                            .line_clamp(1)
                            .text_ellipsis(),
                    )
                    .child(text(date, 12. * s, p.muted).flex_none())
                    .tooltip(character::hint(
                        self.cfg.theme,
                        story.title.clone(),
                        vec![story.date.clone()],
                    ))
                    .on_click(move |_, _, cx| cx.open_url(&url)),
            );
        }
        card
    }

    fn resource_links(&self, p: &Palette) -> Div {
        div()
            .flex()
            .items_center()
            .justify_between()
            .flex_wrap()
            .py_2()
            .child(p.link("guide", "Play Guide ↗", GUIDE))
            .child(p.link("community", "Community ↗", COMMUNITY))
            .child(p.link("store", "Store ↗", STORE))
    }

    pub(super) fn news_page(&self, width: f32, p: &Palette, cx: &mut Context<Self>) -> Div {
        let across = columns(width, CARD, 3);
        let card = (width + GAP) / f32::from(across) - GAP;
        // Topics keep a place for their banners while those load.
        let (topics, notices): (Vec<_>, Vec<_>) =
            self.stories.iter().enumerate().partition(|(_, story)| {
                self.thumbnails.contains_key(&story.url)
                    || self.loading_thumbnails && story.category == "Topics"
            });
        let split = !topics.is_empty() && !notices.is_empty();
        let grid = |stories: Vec<(usize, &Story)>, banner: bool, cx: &App| {
            let cards = stories
                .into_iter()
                .map(|(index, story)| self.story_card(index, story, card, banner, p, cx));
            div().grid().grid_cols(across).gap(px(GAP)).children(cards)
        };
        let heading = div()
            .flex()
            .items_center()
            .flex_wrap()
            .gap_3()
            .child(text("News & Topics", 21., p.ink).font_weight(FontWeight::SEMIBOLD))
            .children(
                self.feed_notice()
                    .map(|message| text(message, 13., p.muted)),
            )
            .child(div().flex_1())
            .when(!self.offline && !self.loading, |row| {
                row.child(p.button("refresh-news", "Refresh").on_click(cx.listener(
                    |s, _, _, cx| {
                        s.refresh(cx);
                        s.refresh_promotions(cx);
                    },
                )))
            })
            .child(p.link("news-site", "The Lodestone ↗", NEWS));
        div()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .when(!self.promotions.features.is_empty(), |page| {
                page.child(self.hero((width * 0.25).clamp(224., 300.), p, cx))
            })
            .child(heading)
            .when(!topics.is_empty(), |page| {
                page.child(grid(topics, true, cx))
            })
            .when(split, |page| {
                page.child(
                    text("Notices", 17., p.ink)
                        .font_weight(FontWeight::SEMIBOLD)
                        .mt_2(),
                )
            })
            .when(!notices.is_empty(), |page| {
                page.child(grid(notices, false, cx))
            })
            .child(self.worlds_summary(columns(width, 210., 4), p, cx).mt_2())
            .child(self.resource_links(p).justify_start().gap_3())
    }

    /// A headline on the News page, in a card of the given width.
    fn story_card(
        &self,
        index: usize,
        story: &Story,
        width: f32,
        banner: bool,
        p: &Palette,
        cx: &App,
    ) -> Stateful<Div> {
        let url = story.url.clone();
        let date = NaiveDate::parse_from_str(&story.date, "%Y-%m-%d")
            .map(|date| date.format("%b %-d, %Y").to_string())
            .unwrap_or_default();
        let (size, pad) = (px(14.), px(12.));
        let fonts = cx.text_system();
        let sans = fonts.resolve_font(&font(SANS));
        let room = px(width) - (pad + px(1.)) * 2.;
        let title = lines(&story.title, room.into(), |letter| {
            let advance = fonts.advance(sans, size, letter);
            advance.map_or(size, |advance| advance.width).into()
        });
        p.control(("headline", index))
            .min_w(px(0.))
            .flex()
            .flex_col()
            .rounded(px(8.))
            .border_color(rgb(p.rule))
            .bg(rgb(p.surface))
            .hover(|s| s.bg(rgb(p.hover)))
            .when(banner, |card| {
                let height = width * BANNER;
                // Inside the card's border.
                let corner = px(7.);
                card.child(match self.thumbnails.get(&story.url) {
                    Some(picture) => picture
                        .image(width, height)
                        .w_full()
                        .object_fit(ObjectFit::Cover)
                        .overflow_hidden()
                        .rounded_t(corner)
                        .into_any_element(),
                    None => div()
                        .h(px(height))
                        .rounded_t(corner)
                        .bg(rgb(p.raised))
                        .into_any_element(),
                })
            })
            .child(
                div()
                    .p(pad)
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(category_label(story, 1.))
                            .child(text(date, 12., p.muted)),
                    )
                    .child(
                        text(title, 14., p.ink)
                            .line_height(px(20.))
                            .whitespace_nowrap(),
                    ),
            )
            .on_click(move |_, _, cx| cx.open_url(&url))
    }

    pub(super) fn patch_page(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let notes = &self.promotions.patches;
        let status = if self.promotions_loading {
            "Loading patch notes…"
        } else if self.offline && notes.is_empty() {
            "Offline · No saved patch notes."
        } else if notes.is_empty() {
            "The Lodestone patch archive is unavailable."
        } else if self.offline {
            "Offline · Saved patch notes"
        } else if self.promotions.cached {
            "Refresh failed · Saved patch notes"
        } else {
            "Latest patch series on the Lodestone"
        };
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
            .children(notes.iter().enumerate().map(|(i, note)| {
                div().child(p.line()).child(
                    p.link(
                        ("notes", i),
                        format!("{}   ↗", note.title),
                        note.url.clone(),
                    )
                    .mt_2()
                    .text_size(px(15.)),
                )
            }))
    }

    /// Home's two tiles: current events, then permanent features.
    pub(super) fn featured_tiles(&self, height: f32, s: f32, p: &Palette) -> [Div; 2] {
        let mut events = self.events.iter().map(|event| Tile {
            label: "Event",
            title: &event.title,
            url: &event.url,
            art: TileArt::Event(event.art.clone()),
        });
        // Keep a single seasonal event in the second tile alongside Crossroads.
        let (first, second) = match (events.next(), events.next()) {
            (event, None) => (None, event),
            events => events,
        };
        let first = first.unwrap_or(Tile {
            label: "Patch 7.1",
            title: "Crossroads",
            url: "https://na.finalfantasyxiv.com/dawntrail/patch_7_1/",
            art: TileArt::Bundled(Bundled::Crossroads),
        });
        let second = second.unwrap_or(Tile {
            label: "Job Guide",
            title: "Pictomancer",
            url: "https://na.finalfantasyxiv.com/jobguide/pictomancer/",
            art: TileArt::Bundled(Bundled::Pictomancer),
        });
        [
            self.tile("first-tile", first, height, s, p),
            self.tile("second-tile", second, height, s, p),
        ]
    }

    fn tile(&self, id: &'static str, tile: Tile<'_>, height: f32, s: f32, p: &Palette) -> Div {
        const GROUND: u32 = 0x0a0f19;
        let radius = px(8. * s);
        let url = tile.url.to_owned();
        // Two lines of text sit a little above the middle.
        let top = ((height / s - 60.) / 2.).clamp(10., 22.);
        div()
            .relative()
            .h(px(height))
            .min_w(px(0.))
            .rounded(radius)
            .bg(rgb(GROUND))
            .child(tile.art.cover(radius - px(1.)).absolute().inset(px(1.)))
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded(radius)
                    .bg(linear_gradient(
                        90.,
                        linear_color_stop(translucent(GROUND, 0.96), 0.),
                        linear_color_stop(translucent(GROUND, 0.25), 1.),
                    ))
                    .px(px(19. * s))
                    .pt(px((top + 1.) * s))
                    .child(text(tile.label, 13. * s, 0xf3f5fb).line_height(px(16. * s)))
                    .child(
                        self.home_serif(tile.title.to_owned(), 18. * s, 0xf3f5fb)
                            .font_weight(FontWeight::BOLD)
                            .line_height(px(20. * s))
                            .line_clamp(2),
                    ),
            )
            .child(
                p.control(id)
                    .absolute()
                    .inset_0()
                    .rounded(radius)
                    .border_color(translucent(p.rule, 0.5))
                    .hover(|s| s.border_color(rgb(p.link)))
                    .active(|s| s.bg(rgba(0x00000033)))
                    .tooltip(character::hint(
                        self.cfg.theme,
                        tile.title.to_owned(),
                        vec![],
                    ))
                    .on_click(move |_, _, cx| cx.open_url(&url)),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::lines;

    #[test]
    fn titles_break_between_words_only() {
        let monospace = |title, room| lines(title, room, |_| 1.);
        assert_eq!(
            monospace("Begins on  December 31!", 13.),
            "Begins on\nDecember 31!"
        );
        assert_eq!(
            monospace("Begins on December 31!", 12.),
            "Begins on\nDecember 31!"
        );
        assert_eq!(
            monospace("Begins on December 31!", 11.),
            "Begins on\nDecember\n31!"
        );
        assert_eq!(monospace("(New Sales Added!)", 17.), "(New Sales\nAdded!)");
        assert_eq!(monospace("Heavensturn Begins", 5.), "Heavensturn\nBegins");
        assert_eq!(monospace("", 5.), "");
    }
}
