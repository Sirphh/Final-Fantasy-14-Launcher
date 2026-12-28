use super::*;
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
        "Maintenance" => 0x70384a,
        "Update" => 0x305636,
        "Event" => 0x553b70,
        _ => 0x293d58,
    };
    text(label, 11.5 * scale, 0xf8f8ff)
        .font_weight(FontWeight::MEDIUM)
        .flex_none()
        .min_w(px(69. * scale))
        .px(px(6.))
        .line_height(px(21. * scale))
        .text_center()
        .rounded(px(4.))
        .bg(rgb(bg))
}

struct Tile<'a> {
    label: &'static str,
    title: &'a str,
    url: &'a str,
    image: Img,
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

    pub(super) fn headlines(
        &self,
        height: f32,
        scale: f32,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let count = if height >= 286. { 5 } else { 4 };
        let mut card = p
            .card()
            .h(px(height))
            .px_4()
            .py_1()
            .gap_0()
            .child(
                div()
                    .flex()
                    .flex_none()
                    .h(px(39. * scale))
                    .items_center()
                    .justify_between()
                    .child(text("News", 20. * scale, p.ink).font_weight(FontWeight::SEMIBOLD))
                    .child(
                        p.control("view-news")
                            .px_1()
                            .py_1()
                            .child(text("View All  ↗", 12. * scale, p.link))
                            .hover(|s| s.underline())
                            .on_click(cx.listener(|s, _, _, cx| s.navigate(Page::News, cx))),
                    ),
            )
            .child(p.line());
        if let Some(message) = self.feed_notice() {
            card = card.child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .min_h(px(28.))
                    .when(self.stories.is_empty(), |row| row.flex_1().justify_center())
                    .child(text(message, 13., p.muted))
                    .when(self.feed_error.is_some() && !self.loading, |row| {
                        row.child(
                            p.control("retry-news")
                                .px_2()
                                .child(text("Retry", 13., p.link))
                                .hover(|s| s.underline())
                                .on_click(cx.listener(|s, _, _, cx| s.refresh(cx))),
                        )
                    }),
            );
        }
        if self.stories.is_empty() {
            return card.child(p.line()).child(self.resource_links(p));
        }
        let rows = count - usize::from(self.feed_notice().is_some());
        for (index, story) in self.stories.iter().take(rows).enumerate() {
            let date = NaiveDate::parse_from_str(&story.date, "%Y-%m-%d")
                .map(|d| d.format("%b %-d").to_string())
                .unwrap_or_default();
            let url = story.url.clone();
            card = card.when(index > 0, |s| s.child(p.line())).child(
                p.control(("story", index))
                    .flex_1()
                    .min_h(px(0.))
                    .flex()
                    .items_center()
                    .gap_3()
                    .hover(|s| s.bg(rgb(p.hover)))
                    .child(
                        div()
                            .w(px(88. * scale))
                            .flex_none()
                            .flex()
                            .child(category_label(story, scale)),
                    )
                    .child(
                        text(story.title.clone(), 13.5 * scale, p.ink)
                            .min_w(px(0.))
                            .flex_1()
                            .line_clamp(1)
                            .text_ellipsis(),
                    )
                    .child(text(date, 12. * scale, p.muted).flex_none())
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

    pub(super) fn featured_tiles(&self, scale: f32, p: &Palette) -> [Div; 2] {
        let mut events = self
            .promotions
            .features
            .iter()
            .filter(|f| f.category == "EVENT")
            .filter_map(|event| {
                Some(Tile {
                    label: "Event",
                    title: &event.title,
                    url: &event.url,
                    image: img(event.art.clone()?)
                        .absolute()
                        .right_0()
                        .top_0()
                        .w(relative(0.74))
                        .h_full()
                        .object_fit(ObjectFit::Cover),
                })
            });
        // Keep a single seasonal event in the lower slot alongside Crossroads.
        let first = events.next();
        let second = events.next();
        let (top, bottom) = if second.is_some() {
            (first, second)
        } else {
            (None, first)
        };
        let top = top.unwrap_or_else(|| Tile {
            label: "Patch 7.1",
            title: "Crossroads",
            url: "https://na.finalfantasyxiv.com/dawntrail/patch_7_1/",
            image: img(self.artwork.crossroads.clone())
                .absolute()
                .right_0()
                .top(relative(-0.10))
                .w(relative(1.2))
                .h(relative(2.7))
                .object_fit(ObjectFit::Cover),
        });
        let bottom = bottom.unwrap_or_else(|| Tile {
            label: "Job Guide",
            title: "Pictomancer",
            url: "https://na.finalfantasyxiv.com/jobguide/pictomancer/",
            image: img(self.artwork.pictomancer.clone())
                .absolute()
                .right_0()
                .top_0()
                .w(relative(0.83))
                .h_full()
                .object_fit(ObjectFit::Cover),
        });
        [
            self.tile("top-tile", top, scale, p),
            self.tile("bottom-tile", bottom, scale, p),
        ]
    }

    fn tile(&self, id: &'static str, tile: Tile<'_>, scale: f32, p: &Palette) -> Div {
        let Tile {
            label,
            title,
            url,
            image,
        } = tile;
        let url = url.to_owned();
        let long = title.chars().count() > 24;
        div()
            .flex_1()
            .min_w(px(0.))
            .relative()
            .overflow_hidden()
            .rounded(px(9.))
            .bg(rgb(0x11182a))
            .child(div().absolute().inset_0().child(image))
            .child(div().absolute().inset_0().bg(linear_gradient(
                90.,
                linear_color_stop(rgba(0x0c1121fd), 0.26),
                linear_color_stop(rgba(0x10132509), 0.93),
            )))
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .px_4()
                    .flex()
                    .flex_col()
                    .justify_center()
                    .child(text(label, 14. * scale, 0xe6ebf6))
                    .child(
                        serif(
                            title.to_owned(),
                            scale * if long { 16. } else { 21. },
                            0xffffff,
                        )
                        .font_weight(FontWeight::SEMIBOLD)
                        .line_height(px(23. * scale))
                        .line_clamp(2),
                    ),
            )
            .child(super::home::media_frame(p))
            .child(
                p.control(id)
                    .absolute()
                    .inset_0()
                    .rounded(px(9.))
                    .hover(|s| s.border_color(rgb(p.link)))
                    .active(|s| s.bg(rgba(0x00000033)))
                    .tooltip(character::hint(self.cfg.theme, title, vec![]))
                    .on_click(move |_, _, cx| cx.open_url(&url)),
            )
    }
}
