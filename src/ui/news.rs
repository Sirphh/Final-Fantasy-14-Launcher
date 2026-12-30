use super::*;
use crate::artwork::{Bundled, TileArt};
use bulletin::Story;
use chrono::NaiveDate;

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
                        p.control("retry-news")
                            .flex_none()
                            .px_1()
                            .child(text("Retry", 12. * s, p.link))
                            .hover(|s| s.underline())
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
                        p.control("view-news")
                            .flex_none()
                            .mt(px(8. * s))
                            .mr(px(-2.))
                            .flex()
                            .items_center()
                            .gap(px(4. * s))
                            .child(text("View All", 13. * s, p.link))
                            .child(text("↗", 10. * s, p.link))
                            .hover(|s| s.underline())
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
        let mut body = p
            .card()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(text("News & Topics", 21., p.ink).font_weight(FontWeight::SEMIBOLD))
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .items_center()
                            .when(!self.offline && !self.loading, |row| {
                                row.child(p.button("refresh-news", "Refresh").on_click(
                                    cx.listener(|s, _, _, cx| {
                                        s.refresh(cx);
                                        s.refresh_promotions(cx);
                                    }),
                                ))
                            })
                            .child(p.link("news-site", "The Lodestone ↗", NEWS)),
                    ),
            )
            .when_some(self.feed_notice(), |list, message| {
                list.child(text(message, 13., p.muted))
            });
        for (i, story) in self.stories.iter().enumerate() {
            body = body.child(p.line()).child(
                self.news_entry(story, i, true, p)
                    .flex_none()
                    .min_h(px(54.)),
            );
        }
        div()
            .flex()
            .flex_col()
            .gap_3()
            .when(!self.promotions.features.is_empty(), |page| {
                page.child(self.hero((width * 0.29).clamp(224., 315.), p, cx))
            })
            .child(body)
            .child(self.resource_links(p))
            .child(self.worlds_summary(p, cx))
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
