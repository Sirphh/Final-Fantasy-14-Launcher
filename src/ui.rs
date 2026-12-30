use super::*;
use crate::{
    install::SteamFiles,
    lodestone::{Availability, DataCenter, PATCHES, WORLDS, World},
    theme::{Palette, THEMES, mix, translucent},
    // Every page inherits this one, which follows the interface size setting.
    zoom::{self, px},
};

mod character;
mod header;
mod home;
mod launch;
mod news;
#[cfg_attr(windows, path = "ui/setup_windows.rs")]
mod setup;
mod updates;
pub(crate) use character::CharacterView;
use header::Menu;
pub(crate) use header::OpenMenu;
pub(crate) use home::{HomeFonts, is_wide};
pub(crate) use launch::Integrity;
pub(crate) use setup::Wizard;
pub(crate) use updates::Updates;

const NEWS: &str = "https://na.finalfantasyxiv.com/lodestone/news/";
const GUIDE: &str = "https://na.finalfantasyxiv.com/game_manual/";
const COMMUNITY: &str = "https://na.finalfantasyxiv.com/lodestone/community/";
const STORE: &str = "https://store.finalfantasyxiv.com/ffxivstore/en-us/";
const DOWNLOAD: &str = "https://na.finalfantasyxiv.com/windows/download/";
#[cfg(unix)]
const XL_GUIDE: &str = "https://goatcorp.github.io/faq/steamdeck.html";
const SIDEBAR_WIDTH: f32 = 236.;
const SANS: &str = if cfg!(windows) {
    "Segoe UI"
} else {
    "Noto Sans"
};
const SERIF: &str = if cfg!(windows) {
    "Georgia"
} else {
    "Liberation Serif"
};

#[derive(Copy, Clone, PartialEq, Eq)]
enum NewsLayout {
    Cards { wide: bool },
    Headlines,
}

#[derive(Copy, Clone, PartialEq, Eq)]
enum PlayPlacement {
    Top,
    Sidebar,
    Bottom,
}

fn text(s: impl Into<SharedString>, size: f32, color: u32) -> Div {
    div()
        .text_size(px(size))
        .text_color(rgb(color))
        .child(s.into())
}

fn serif(s: impl Into<SharedString>, size: f32, color: u32) -> Div {
    text(s, size, color).font_family(SERIF)
}

fn gradient(angle: f32, start: u32, end: u32) -> Background {
    linear_gradient(
        angle,
        linear_color_stop(rgb(start), 0.),
        linear_color_stop(rgb(end), 1.),
    )
}

impl Palette {
    fn line(&self) -> Div {
        div().h(px(1.)).w_full().flex_none().bg(rgb(self.rule))
    }

    fn cap(&self, label: impl Into<SharedString>) -> Div {
        text(label, 10., self.accent).font_weight(FontWeight::SEMIBOLD)
    }

    fn card(&self) -> Div {
        div()
            .bg(rgb(self.surface))
            .rounded(px(8.))
            .border_1()
            .border_color(rgb(self.rule))
            .p_4()
            .flex()
            .flex_col()
            .gap_3()
            .min_w(px(0.))
    }

    fn control(&self, id: impl Into<ElementId>) -> Stateful<Div> {
        div()
            .id(id)
            .tab_index(0)
            .cursor_pointer()
            .rounded(px(6.))
            .border_1()
            .border_color(transparent_black())
            .active(|s| s.opacity(0.8))
            .focus(|s| s.border_color(rgb(self.focus)))
    }

    fn button(&self, id: impl Into<ElementId>, label: impl Into<SharedString>) -> Stateful<Div> {
        self.control(id)
            .flex()
            .items_center()
            .justify_center()
            .px_3()
            .min_h(px(32.))
            .bg(rgb(self.raised))
            .border_color(rgb(self.rule))
            .hover(|s| s.bg(rgb(self.hover)))
            .text_size(px(13.))
            .text_color(rgb(self.ink))
            .child(label.into())
    }

    fn primary(&self, id: &'static str, label: &'static str) -> Stateful<Div> {
        self.control(id)
            .h(px(44.))
            .flex()
            .items_center()
            .justify_center()
            .bg(gradient(180., self.primary_top, self.primary_bottom))
            .border_color(rgb(self.primary_top))
            .hover(|s| s.bg(rgb(self.primary_top)))
            .focus(|s| s.border_color(rgb(self.primary_ink)))
            .text_size(px(15.))
            .text_color(rgb(self.primary_ink))
            .font_weight(FontWeight::SEMIBOLD)
            .child(label)
    }

    fn link(
        &self,
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        url: impl Into<String>,
    ) -> Stateful<Div> {
        let url = url.into();
        self.control(id)
            .px_1()
            .py_1()
            .text_size(px(13.))
            .text_color(rgb(self.link))
            .hover(|s| s.underline())
            .child(label.into())
            .on_click(move |_, _, cx| cx.open_url(&url))
    }

    /// A text link that is underlined under the pointer. GPUI settles text
    /// decoration before it knows what is hovered, so the line is its own element.
    fn text_link(
        &self,
        id: &'static str,
        label: &'static str,
        size: f32,
        color: u32,
    ) -> Stateful<Div> {
        let line = div()
            .absolute()
            .left_0()
            .right_0()
            .bottom(px(size * 0.2))
            .h(px(1.))
            .group_hover(id, move |line| line.bg(rgb(color)));
        self.control(id).group(id).child(
            text(label, size, color)
                .relative()
                .whitespace_nowrap()
                .child(line),
        )
    }

    fn pair(&self, label: &'static str, selected: bool) -> Stateful<Div> {
        self.control(label)
            .flex_1()
            .flex()
            .justify_center()
            .items_center()
            .min_h(px(34.))
            .px_2()
            .border_color(rgb(if selected { self.accent } else { self.rule }))
            .bg(rgb(if selected { self.selected } else { self.raised }))
            .hover(|s| s.bg(rgb(self.hover)))
            .text_size(px(13.))
            .text_color(rgb(if selected { self.link } else { self.muted }))
            .child(label)
    }

    fn heading(&self, title: &'static str, sub: &'static str) -> Div {
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(serif(title, 24., self.ink))
            .child(text(sub, 13., self.muted))
    }

    fn dot(&self, color: u32) -> Div {
        div().size(px(7.)).flex_none().rounded_full().bg(rgb(color))
    }
}

impl Launcher {
    fn navigation(
        &self,
        sidebar: bool,
        scale: f32,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let mut nav = div().flex().gap_1().map(|row| {
            if sidebar {
                row.flex_col()
            } else {
                row.items_center()
            }
        });
        for (label, page) in [
            ("Home", Page::Home),
            ("Worlds", Page::Worlds),
            ("Character", Page::Character),
            ("Settings", Page::Settings),
        ] {
            let active = self.page == page;
            nav = nav.child(
                palette
                    .control(label)
                    .relative()
                    .px(px(if scale < 1. {
                        4.
                    } else if scale < 1.15 {
                        7.
                    } else {
                        10.
                    }))
                    .whitespace_nowrap()
                    .when(page == Page::Character && self.sign_in.is_some(), |item| {
                        item.opacity(0.45)
                    })
                    .h(px(39. * scale))
                    .flex()
                    .items_center()
                    .when(!sidebar, |item| item.justify_center())
                    .when(active, |s| {
                        s.bg(rgb(palette.raised)).child(
                            div()
                                .absolute()
                                .bottom_0()
                                .left_2()
                                .right_2()
                                .h(px(1.))
                                .bg(rgb(palette.accent)),
                        )
                    })
                    .hover(|s| s.bg(rgb(palette.hover)))
                    .child(text(
                        label,
                        14. * scale,
                        if active { palette.ink } else { palette.muted },
                    ))
                    .on_click(cx.listener(move |s, _, _, cx| s.navigate(page, cx))),
            );
        }
        nav
    }

    fn brand(&self, palette: &Palette) -> Div {
        div()
            .flex()
            .items_center()
            .gap_2()
            .flex_none()
            .child(img(self.emblem.clone()).size(px(45.)))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(serif("Aethergate", 25., palette.ink).line_height(px(27.)))
                    .child(text("Unofficial FFXIV launcher", 11., palette.muted)),
            )
    }

    fn header(&self, compact: bool, palette: &Palette, cx: &mut Context<Self>) -> Div {
        div()
            .bg(rgb(palette.surface))
            .flex_none()
            .border_b_1()
            .border_color(rgb(palette.rule))
            .child(
                div()
                    .mx_auto()
                    .w_full()
                    .max_w(px(1440.))
                    .h(px(70.))
                    .px_6()
                    .flex()
                    .items_center()
                    .gap_6()
                    .child(self.brand(palette))
                    .child(self.navigation(false, 1., palette, cx))
                    .child(div().flex_1())
                    .when(!compact, |bar| {
                        bar.child(palette.link("community", "Community ↗", COMMUNITY))
                            .child(palette.link("store", "Online Store ↗", STORE))
                    })
                    .child(palette.link("guide", "Play Guide ↗", GUIDE)),
            )
    }

    fn layout_picker(
        &self,
        selected: HomeLayout,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let choices = [
            ("Classic", HomeLayout::Current),
            ("Play First", HomeLayout::PlayFirst),
            ("News Desk", HomeLayout::NewsDesk),
            ("Compact Console", HomeLayout::CompactConsole),
        ];
        div()
            .flex_none()
            .bg(rgb(palette.surface))
            .border_b_1()
            .border_color(rgb(palette.rule))
            .child(
                div()
                    .mx_auto()
                    .w_full()
                    .max_w(px(1440.))
                    .px_6()
                    .py_2()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(palette.cap("LAYOUT DRAFTS").mr_2())
                    .children(choices.into_iter().map(|(label, layout)| {
                        palette
                            .button(("layout-draft", layout as usize), label)
                            .when(selected == layout, |item| item.bg(rgb(palette.selected)))
                            .on_click(cx.listener(move |s, _, _, cx| {
                                s.layout_draft = Some(layout);
                                s.navigate(Page::Home, cx);
                            }))
                    })),
            )
    }

    fn hero(&self, height: f32, palette: &Palette, cx: &mut Context<Self>) -> Stateful<Div> {
        let title_size = if height < 240. {
            26.
        } else if height < 270. {
            35.
        } else {
            46.
        };
        let feature = self.promotions.features.get(self.feature);
        let (label, title, cta, url) = match feature {
            Some(f) => (
                f.category,
                f.title.as_str(),
                match f.category {
                    "EXPANSION" => "Explore expansion ↗",
                    "PATCH RELEASE" => "Explore the release ↗",
                    _ => "View feature ↗",
                },
                f.url.as_str(),
            ),
            None => ("", "Final Fantasy XIV", "Open the Play Guide ↗", GUIDE),
        };

        let art = feature.and_then(|feature| feature.art.as_ref());
        let full_bleed = feature.is_some_and(|feature| feature.full_bleed);
        let visual = match art {
            Some(art) => img(art.clone())
                .size_full()
                .object_fit(if full_bleed {
                    ObjectFit::Cover
                } else {
                    ObjectFit::Contain
                })
                .with_animation(
                    ("promotion-art", self.feature_revision),
                    Animation::new(Duration::from_millis(330)),
                    |image, progress| image.opacity(progress),
                )
                .into_any_element(),
            None => div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .child(img(self.emblem.clone()).size(px(height * 0.80)))
                .into_any_element(),
        };

        let hero = div()
            .id("feature-carousel")
            .relative()
            .flex_none()
            .overflow_hidden()
            .rounded(px(2.))
            .h(px(height))
            .bg(if full_bleed {
                rgb(palette.surface).into()
            } else {
                gradient(108., palette.canvas, palette.surface)
            })
            .border_b_1()
            .border_color(rgb(palette.rule))
            .on_hover(cx.listener(|s, over: &bool, _, _| {
                s.feature_hovered = *over;
                s.feature_changed = Instant::now();
            }))
            .child(
                div()
                    .absolute()
                    .right_0()
                    .top_0()
                    .h_full()
                    .w(relative(if full_bleed { 0.69 } else { 0.63 }))
                    .overflow_hidden()
                    .when(!full_bleed, |s| s.px_5().py_4())
                    .child(visual),
            )
            .when(full_bleed, |element| {
                element.child(
                    div()
                        .absolute()
                        .top_0()
                        .left(relative(0.30))
                        .w(relative(0.20))
                        .h_full()
                        .bg(linear_gradient(
                            90.,
                            linear_color_stop(rgb(palette.surface), 0.),
                            linear_color_stop(translucent(palette.surface, 0.), 1.),
                        )),
                )
            })
            .child(
                div()
                    .absolute()
                    .left_0()
                    .top_0()
                    .h_full()
                    .w(relative(0.42))
                    .pl_7()
                    .pb(px(50.))
                    .flex()
                    .flex_col()
                    .justify_center()
                    .items_start()
                    .gap_2()
                    .when(!label.is_empty(), |s| s.child(palette.cap(label)))
                    .child(
                        serif(title.to_owned(), title_size, palette.ink)
                            .line_height(px(title_size + 1.))
                            .line_clamp(3),
                    )
                    .child(palette.link("feature-link", cta, url).mt_1()),
            )
            .when(art.is_some(), |element| {
                element.child(
                    text("© SQUARE ENIX", 10., palette.ink)
                        .absolute()
                        .right_3()
                        .bottom_2()
                        .rounded_sm()
                        .px_2()
                        .bg(translucent(palette.canvas, 0.9)),
                )
            });

        let count = self.promotions.features.len();
        hero.child(home::media_frame(palette))
            .when(count > 1, |element| {
                element.child(
                    div()
                        .absolute()
                        .left(px(28.))
                        .bottom(px(16.))
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            palette
                                .button("previous-feature", "‹")
                                .on_click(cx.listener(|s, _, _, cx| s.change_feature(false, cx))),
                        )
                        .child(text(
                            format!("{} / {count}", self.feature + 1),
                            11.,
                            palette.muted,
                        ))
                        .child(
                            palette
                                .button("next-feature", "›")
                                .on_click(cx.listener(|s, _, _, cx| s.change_feature(true, cx))),
                        )
                        .child(
                            palette
                                .button(
                                    "pause-feature",
                                    if self.feature_paused {
                                        "Resume"
                                    } else {
                                        "Pause"
                                    },
                                )
                                .on_click(cx.listener(|s, _, _, cx| {
                                    s.feature_paused = !s.feature_paused;
                                    s.feature_changed = Instant::now();
                                    cx.notify();
                                })),
                        ),
                )
            })
    }

    fn news(&self, layout: NewsLayout, palette: &Palette, cx: &mut Context<Self>) -> Div {
        let thumbnails = layout != NewsLayout::Headlines;
        let mut body = palette.card().gap_2().child(
            div()
                .flex()
                .justify_between()
                .items_center()
                .child(serif("News & Topics", 25., palette.ink))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .when(thumbnails && !self.thumbnails.is_empty(), |s| {
                            s.child(text("Images © SQUARE ENIX", 10., palette.muted))
                        })
                        .child(palette.link("all-news", "The Lodestone ↗", NEWS)),
                ),
        );
        if self.stories.is_empty() {
            let message = if self.offline {
                "Offline mode · Lodestone news is paused."
            } else if self.loading {
                "Loading Lodestone news…"
            } else {
                "Lodestone news is currently unavailable."
            };
            body = body.child(text(message, 13., palette.muted).py_2());
        }
        let mut stories: Vec<_> = self.stories.iter().take(8).collect();
        // Keep the lead headline, followed by the newest illustrated article.
        if thumbnails
            && let Some(index) = stories
                .iter()
                .position(|story| self.thumbnails.contains_key(&story.url))
            && index > 1
        {
            let article = stories.remove(index);
            stories.insert(1, article);
        }
        let columns = if layout == (NewsLayout::Cards { wide: true }) {
            2
        } else {
            1
        };
        for (row, stories) in stories.chunks(columns).enumerate() {
            let mut entries = div().flex().gap_3();
            for (column, story) in stories.iter().enumerate() {
                entries = entries.child(self.news_entry(
                    story,
                    row * columns + column,
                    thumbnails,
                    palette,
                ));
            }
            if stories.len() < columns {
                entries = entries.child(div().flex_1());
            }
            body = body
                .when(!thumbnails, |list| list.child(palette.line()))
                .child(entries);
        }
        body.when(self.feed_error.is_some() && !self.loading, |body| {
            body.child(
                palette
                    .button("retry-news", "Retry news")
                    .on_click(cx.listener(|s, _, _, cx| s.refresh(cx))),
            )
        })
    }

    fn news_entry(
        &self,
        story: &bulletin::Story,
        index: usize,
        thumbnail: bool,
        palette: &Palette,
    ) -> Stateful<Div> {
        let url = story.url.clone();
        let art = self.thumbnails.get(&url);
        let thumb = div()
            .w(px(84.))
            .h(px(39.))
            .rounded_md()
            .overflow_hidden()
            .flex_none()
            .bg(rgb(palette.raised))
            .flex()
            .items_center()
            .justify_center()
            .map(|body| match art {
                Some(image) => {
                    body.child(img(image.clone()).size_full().object_fit(ObjectFit::Cover))
                }
                None => body.child(text(
                    if story.category == "Maintenance" {
                        "!"
                    } else {
                        "◆"
                    },
                    15.,
                    palette.accent,
                )),
            });
        palette
            .control(("headline", index))
            .flex_1()
            .min_w(px(0.))
            .flex()
            .items_center()
            .gap_3()
            .p_1()
            .hover(|s| s.bg(rgb(palette.hover)))
            .when(thumbnail, |entry| entry.child(thumb))
            .child(
                div()
                    .min_w(px(0.))
                    .flex_1()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(palette.cap(story.category.clone()).line_height(px(14.)))
                            .when(!story.date.is_empty(), |s| {
                                s.child(
                                    text(story.date.clone(), 11., palette.muted)
                                        .line_height(px(14.)),
                                )
                            }),
                    )
                    .child(
                        text(story.title.clone(), 14., palette.ink)
                            .line_height(px(19.))
                            .line_clamp(2),
                    ),
            )
            .child(text("↗", 13., palette.link).pr_2().flex_none())
            .on_click(move |_, _, cx| cx.open_url(&url))
    }

    fn world_badge(&self, palette: &Palette, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        let name = self.cfg.pinned_world.as_ref()?;
        let status = self.worlds.status(name, self.offline, Instant::now());
        let (label, color) = availability_label(
            status
                .as_ref()
                .map_or(Availability::Unknown, |s| s.availability),
            palette,
        );
        Some(
            palette
                .control("pinned-world")
                .max_w_full()
                .flex()
                .flex_col()
                .gap_1()
                .px_3()
                .py_2()
                .rounded(px(5.))
                .bg(translucent(palette.canvas, 0.96))
                .border_color(rgb(palette.rule))
                .hover(|s| s.bg(rgb(palette.hover)))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(palette.dot(color))
                        .child(
                            text(name.clone(), 14., palette.ink)
                                .min_w(px(0.))
                                .truncate(),
                        )
                        .child(text(label, 12., color).flex_none()),
                )
                .when_some(status, |badge, status| {
                    let prefix = if status.last_known {
                        "Last known · "
                    } else {
                        ""
                    };
                    badge.child(text(
                        format!("{prefix}checked {} min ago", status.minutes),
                        11.,
                        palette.muted,
                    ))
                })
                .on_click(cx.listener(|s, _, _, cx| {
                    s.navigate(Page::Worlds, cx);
                    s.reveal_pin = true;
                })),
        )
    }

    fn pin_button(&self, name: &str, palette: &Palette, cx: &mut Context<Self>) -> Stateful<Div> {
        let pinned = self.cfg.pinned_world.as_deref() == Some(name);
        let next = (!pinned).then(|| name.to_owned());
        palette
            .control(SharedString::from(format!("pin-world-{name}")))
            .px_2()
            .py_1()
            .flex_none()
            .border_color(rgb(if pinned { palette.accent } else { palette.rule }))
            .hover(|s| s.bg(rgb(palette.hover)))
            .child(text(
                if pinned { "Unpin" } else { "Pin" },
                12.,
                palette.link,
            ))
            .on_click(cx.listener(move |s, _, _, cx| {
                s.reveal_pin = false;
                s.set_cfg(|cfg| cfg.pinned_world = next.clone(), cx);
            }))
    }

    fn world_notice(&self) -> &'static str {
        if self.offline {
            "Offline mode · live status is paused"
        } else if self.worlds.loading {
            "Checking Lodestone…"
        } else if self.worlds.failed {
            if self.worlds.regions.is_empty() {
                "World status is currently unavailable"
            } else {
                "Last known · refresh failed"
            }
        } else if self.worlds.regions.is_empty() {
            "Waiting for Lodestone status"
        } else {
            "The Lodestone · refreshes every 3 min"
        }
    }

    fn worlds_summary(&self, palette: &Palette, cx: &mut Context<Self>) -> Div {
        let mut body = palette
            .card()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(serif("World status", 23., palette.ink))
                    .child(
                        palette
                            .control("worlds-summary")
                            .px_1()
                            .py_1()
                            .child(text("All worlds ›", 13., palette.link))
                            .on_click(cx.listener(|s, _, _, cx| s.navigate(Page::Worlds, cx))),
                    ),
            )
            .child(text(self.world_notice(), 11., palette.muted));
        if let Some(region) = self.worlds.regions.get(self.worlds.selected) {
            body = body.child(palette.cap(region.name.clone()).mt_2());
            for center in &region.centers {
                let (label, color) = center_status(center, palette);
                body = body.child(
                    div()
                        .py_1()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(palette.dot(color))
                        .child(text(center.name.clone(), 14., palette.ink).flex_1())
                        .child(text(label, 12., palette.muted)),
                );
            }
        }
        body
    }

    fn installation(&self, palette: &Palette, cx: &mut Context<Self>) -> Div {
        let details = self.installation.as_ref();
        let mut body = palette
            .card()
            .gap_2()
            .child(
                div()
                    .flex()
                    .justify_between()
                    .items_center()
                    .child(serif("Installation", 23., palette.ink))
                    .child(
                        palette
                            .control("refresh-install")
                            .px_1()
                            .py_1()
                            .child(text("Check again", 12., palette.link))
                            .on_click(cx.listener(|s, _, _, cx| s.refresh_installation(cx))),
                    ),
            )
            .child(text(
                details.map_or("Checking local installation…", |game| game.state),
                14.,
                palette.ink,
            ));
        if let Some(game) = details {
            body = body.child(text(game.runtime.clone(), 12., palette.muted));
            if let Some(version) = &game.version {
                body = body.child(text(
                    format!("Installed build · {version}"),
                    12.,
                    palette.muted,
                ));
            }
        }
        body = body.child(palette.line().my_2());
        if let Some(patch) = self.promotions.patches.first() {
            body.child(palette.cap(if self.promotions.cached {
                "CACHED PATCH NOTES"
            } else {
                "LATEST PUBLISHED PATCH"
            }))
            .child(palette.link(
                "latest-patch",
                format!("{} ↗", patch.title),
                patch.url.clone(),
            ))
        } else {
            body.child(palette.link("patch-archive", "Patch notes ↗", PATCHES))
        }
    }

    fn home(&self, width: f32, height: f32, palette: &Palette, cx: &mut Context<Self>) -> Div {
        let stacked = width < 980.;
        let hero_height = (height * 0.39).clamp(228., 340.);
        let news_width = width - if stacked { 48. } else { 388. };
        let main = div()
            .min_w(px(0.))
            .flex_1()
            .flex()
            .flex_col()
            .gap_4()
            .child(self.hero(hero_height, palette, cx))
            .child(self.news(
                NewsLayout::Cards {
                    wide: news_width >= 742.,
                },
                palette,
                cx,
            ));
        let rail = div()
            .flex()
            .gap_4()
            .when(!stacked, |s| s.flex_col().flex_none().w(px(324.)))
            .child(
                self.worlds_summary(palette, cx)
                    .when(stacked, |s| s.flex_1()),
            )
            .child(self.installation(palette, cx).when(stacked, |s| s.flex_1()));

        div()
            .flex()
            .gap_4()
            .when(stacked, |s| s.flex_col())
            .child(main)
            .child(rail)
    }

    fn draft_home(
        &self,
        layout: HomeLayout,
        width: f32,
        height: f32,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        if layout == HomeLayout::Current {
            return self.home(width, height, palette, cx);
        }
        let console = layout == HomeLayout::CompactConsole;
        let news_desk = layout == HomeLayout::NewsDesk;
        let stacked = width < 980.;
        let side_rail = !console && !stacked;
        let installation = self.installation(palette, cx);
        let worlds = self.worlds_summary(palette, cx);
        let status = div()
            .flex()
            .gap_4()
            .when(side_rail, |rail| rail.flex_col().flex_none().w(px(300.)));
        let installation = installation.when(!side_rail, |card| card.flex_1());
        let worlds = worlds.when(!side_rail, |card| card.flex_1());
        let status = if news_desk {
            status.child(worlds).child(installation)
        } else {
            status.child(installation).child(worlds)
        };

        let news = self.news(NewsLayout::Headlines, palette, cx);
        let home = div().flex().flex_col().gap_4();
        if console {
            return home
                .child(status)
                .child(news)
                .child(self.hero(182., palette, cx));
        }

        let feature_height = if news_desk {
            (height * 0.31).clamp(200., 300.)
        } else {
            182.
        };
        let feature = self.hero(feature_height, palette, cx);
        let content = div().flex().gap_4().map(|body| {
            if stacked {
                body.flex_col()
            } else {
                body.items_start()
            }
        });
        if news_desk {
            home.child(feature)
                .child(content.child(news.flex_1()).child(status))
        } else {
            let feed = div()
                .flex_1()
                .min_w(px(0.))
                .flex()
                .flex_col()
                .gap_4()
                .child(feature)
                .child(news);
            home.child(if stacked {
                content.child(status).child(feed)
            } else {
                content.child(feed).child(status)
            })
        }
    }

    fn worlds_page(&self, width: f32, palette: &Palette, cx: &mut Context<Self>) -> Div {
        let mut page = div().flex().flex_col().gap_4().child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .flex_wrap()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(serif("World status", 34., palette.ink))
                        .child(text(self.world_notice(), 13., palette.muted)),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .when(!self.offline && !self.worlds.loading, |s| {
                            s.child(
                                palette
                                    .button("refresh-worlds", "Refresh")
                                    .on_click(cx.listener(|s, _, _, cx| s.refresh_worlds(cx))),
                            )
                        })
                        .child(palette.link("open-worlds", "Official status ↗", WORLDS)),
                ),
        );
        if let Some(name) = &self.cfg.pinned_world
            && self.worlds.find(name).is_none()
        {
            page = page.child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        text(name.clone(), 14., palette.ink)
                            .min_w(px(0.))
                            .truncate(),
                    )
                    .child(text("Status unavailable", 12., palette.muted))
                    .when(self.sign_in.is_none(), |row| {
                        row.child(self.pin_button(name, palette, cx))
                    }),
            );
        }
        if let Some(region) = self.worlds.regions.get(self.worlds.selected) {
            let mut selectors = div().flex().flex_wrap().gap_2();
            for (index, region) in self.worlds.regions.iter().enumerate() {
                selectors = selectors.child(
                    palette
                        .button(("world-region", index), region.name.clone())
                        .when(index == self.worlds.selected, |s| {
                            s.bg(rgb(palette.selected))
                        })
                        .on_click(cx.listener(move |s, _, _, cx| {
                            s.worlds.selected = index;
                            s.reveal_pin = false;
                            cx.notify();
                        })),
                );
            }
            page = page.child(selectors);
            let columns = if width >= 1180. {
                4
            } else if width >= 980. {
                3
            } else if width >= 565. {
                2
            } else {
                1
            };
            for row in region.centers.chunks(columns) {
                page = page.child(div().flex().gap_4().items_start().children(row.iter().map(
                    |dc| {
                        let (description, color) = center_status(dc, palette);
                        palette
                            .card()
                            .flex_1()
                            .gap_2()
                            .max_w(px(600.))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(palette.dot(color))
                                    .child(serif(dc.name.clone(), 24., palette.ink).flex_1())
                                    .child(text(description, 12., palette.muted)),
                            )
                            .child(palette.line())
                            .children(dc.worlds.iter().map(|world| {
                                let pinned = self.cfg.pinned_world.as_ref() == Some(&world.name);
                                world_row(world, self.worlds.failed, palette)
                                    .id(SharedString::from(format!("world-{}", world.name)))
                                    .when(pinned, |row| {
                                        row.anchor_scroll(Some(self.pinned_anchor.clone()))
                                            .bg(rgb(palette.selected))
                                    })
                                    .when(self.sign_in.is_none(), |row| {
                                        row.child(self.pin_button(&world.name, palette, cx))
                                    })
                            }))
                    },
                )));
            }
        }
        page
    }

    fn sign_in_prompt(
        &self,
        prompt: &Prompt,
        stacked: bool,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let field = |name, input: &Entity<sign_in::Input>| {
            div()
                .when(!stacked, |field| field.flex_1())
                .min_w(px(0.))
                .flex()
                .flex_col()
                .gap_1()
                .child(text(name, 12., palette.muted))
                .child(input.clone())
        };
        let form = match prompt {
            Prompt::Account {
                username,
                password,
                use_otp,
                windows_trial,
                ..
            } => div()
                .flex()
                .flex_col()
                .gap(px(if stacked { 8. } else { 12. }))
                .child(
                    div()
                        .flex()
                        .when(stacked, |fields| fields.flex_col())
                        .gap(px(if stacked { 8. } else { 12. }))
                        .child(field("Square Enix ID", username))
                        .child(field("Password", password)),
                )
                .child(
                    div()
                        .flex()
                        .when(!stacked, |fields| fields.flex_wrap())
                        .when(stacked, |fields| fields.flex_col())
                        .gap_2()
                        .child(
                            palette
                                .pair(
                                    if *use_otp {
                                        "One-time password ✓"
                                    } else {
                                        "One-time password"
                                    },
                                    *use_otp,
                                )
                                .when(stacked, |button| {
                                    button.flex_none().min_h(px(34.)).text_size(px(13.))
                                })
                                .on_click(cx.listener(|s, _, _, cx| {
                                    if let Some(Prompt::Account { use_otp, .. }) = s
                                        .sign_in
                                        .as_mut()
                                        .and_then(|sign_in| sign_in.prompt.as_mut())
                                    {
                                        *use_otp = !*use_otp;
                                        cx.notify();
                                    }
                                })),
                        )
                        .when_some(*windows_trial, |row, trial| {
                            row.child(
                                palette
                                    .pair(
                                        if trial {
                                            "Windows Free Trial ✓"
                                        } else {
                                            "Windows Free Trial"
                                        },
                                        trial,
                                    )
                                    .when(stacked, |button| {
                                        button.flex_none().min_h(px(34.)).text_size(px(13.))
                                    })
                                    .on_click(cx.listener(|s, _, _, cx| {
                                        if let Some(Prompt::Account {
                                            windows_trial: Some(trial),
                                            ..
                                        }) = s
                                            .sign_in
                                            .as_mut()
                                            .and_then(|sign_in| sign_in.prompt.as_mut())
                                        {
                                            *trial = !*trial;
                                            cx.notify();
                                        }
                                    })),
                            )
                        }),
                ),
            Prompt::Otp { code, .. } => div()
                .flex()
                .when(stacked, |row| row.flex_col())
                .max_w(px(320.))
                .child(field("Authenticator code", code)),
        };
        div()
            .when(!stacked, |form| {
                form.mx_auto().max_w(px(1440.)).px_6().pt_3()
            })
            .flex()
            .flex_col()
            .gap(px(if stacked { 8. } else { 12. }))
            .child(serif(
                match prompt {
                    Prompt::Account { .. } => "Sign in to Square Enix",
                    Prompt::Otp { .. } => "One-time password",
                },
                if stacked { 20. } else { 26. },
                palette.ink,
            ))
            .when(matches!(prompt, Prompt::Otp { .. }), |form| {
                form.child(text(
                    "Enter the six-digit code from your authenticator.",
                    13.,
                    palette.muted,
                ))
            })
            .child(form)
            .child(
                palette
                    .primary(
                        "submit-sign-in",
                        if matches!(prompt, Prompt::Account { .. }) {
                            "Sign in"
                        } else {
                            "Continue"
                        },
                    )
                    .map(|button| {
                        if stacked {
                            button.flex_none().h(px(44.)).text_size(px(17.))
                        } else {
                            button.max_w(px(158.))
                        }
                    })
                    .on_click(cx.listener(|s, _, _, cx| s.submit_prompt(cx))),
            )
    }

    fn play_button(&self, scale: f32, palette: &Palette, cx: &mut Context<Self>) -> Stateful<Div> {
        if matches!(self.session, Session::WaitingForFfxiv(_)) {
            palette
                .button("open-steam", "Open Steam")
                .h(px(44. * scale))
                .text_size(px(15. * scale))
                .on_click(cx.listener(|s, _, _, cx| s.open_steam(cx)))
        } else if self.play_blocked() {
            palette
                .button(
                    "active-launch",
                    if self.updates.installing() {
                        "Updating Aethergate"
                    } else if self.session.running() {
                        "Game running"
                    } else if matches!(self.session, Session::HandedOff(..)) {
                        "Play requested"
                    } else if self.sign_in.is_some() {
                        "Play in progress"
                    } else {
                        "Launcher active"
                    },
                )
                .h(px(47. * scale))
                .text_size(px(13. * scale))
                .cursor_default()
                .tab_stop(false)
        } else {
            palette
                .primary(
                    "play",
                    if self.session == Session::SteamUnconfirmed {
                        "Retry"
                    } else {
                        "Play"
                    },
                )
                .h(px(44. * scale))
                .text_size(px(15. * scale))
                .on_click(cx.listener(|s, _, _, cx| s.play(cx)))
        }
    }

    fn launch_notices(&self, palette: &Palette, cx: &mut Context<Self>) -> Option<Div> {
        let prompt = self
            .sign_in
            .as_ref()
            .and_then(|state| state.prompt.as_ref());
        if prompt.is_none() && !self.alert {
            return None;
        }
        Some(
            div()
                .flex_none()
                .bg(rgb(palette.surface))
                .when_some(prompt, |bar, prompt| {
                    bar.child(self.sign_in_prompt(prompt, false, palette, cx).pb_3())
                })
                .when(self.alert, |bar| {
                    bar.child(self.launch_error(false, palette, cx))
                }),
        )
    }

    fn report_button(
        &self,
        id: &'static str,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let label = if self.report_copied.is_some_and(|(button, _)| button == id) {
            "Launch report copied"
        } else {
            "Copy launch report"
        };
        palette
            .button(id, label)
            .flex_none()
            .on_click(cx.listener(move |s, _, _, cx| s.copy_launch_report(id, cx)))
    }

    fn launch_error(&self, stacked: bool, palette: &Palette, cx: &mut Context<Self>) -> Div {
        div().bg(rgb(palette.alert_fill)).child(
            div()
                .flex()
                .gap_2()
                .map(|row| {
                    if stacked {
                        row.flex_col().p_3()
                    } else {
                        row.mx_auto().max_w(px(1440.)).px_6().py_2().items_center()
                    }
                })
                .child(
                    text(self.message.clone(), 13., palette.alert)
                        .when(!stacked, |message| message.flex_1().line_clamp(3)),
                )
                .when(
                    self.integrated_fallback.is_some() && !self.play_blocked(),
                    |row| {
                        row.child(
                            palette
                                .button("external-fallback", "Open external launcher")
                                .flex_none()
                                .when(stacked, |button| button.min_h(px(42.)).text_size(px(15.)))
                                .on_click(
                                    cx.listener(|s, _, _, cx| s.launch_external_fallback(cx)),
                                ),
                        )
                    },
                )
                .child(self.report_button("report-error", palette, cx)),
        )
    }

    fn current_route(&self) -> String {
        let cfg = if matches!(
            self.session,
            Session::WaitingForFfxiv(_) | Session::SteamUnconfirmed
        ) {
            self.steam_attempt.as_ref().unwrap_or(&self.cfg)
        } else {
            &self.cfg
        };
        if cfg.edition == Edition::Steam {
            let engine = if cfg.uses_integrated_sign_in() {
                "Integrated sign-in"
            } else if cfg.native_backend && cfg!(unix) {
                "XLCore [XLM]"
            } else {
                "Steam"
            };
            let entry = if cfg.steam_trial {
                "Free Trial"
            } else {
                "Full Game"
            };
            format!("{engine} · {entry}")
        } else if cfg.uses_integrated_sign_in() {
            "Windows · Integrated sign-in".into()
        } else if cfg!(windows) {
            if cfg.native_backend {
                "Windows · XIVLauncher".into()
            } else {
                "Windows · Official".into()
            }
        } else if cfg.native_backend {
            "Windows · XIVLauncher.Core".into()
        } else {
            "Windows · Wine".into()
        }
    }

    fn steam_files(&self) -> Option<SteamFiles> {
        if self.cfg.edition != Edition::Steam
            || self.play_blocked()
            || self.session == Session::SteamUnconfirmed
        {
            return None;
        }
        self.installation.as_ref()?.steam
    }

    fn steam_hint(&self, files: SteamFiles, palette: &Palette, cx: &mut Context<Self>) -> Div {
        let trial = self.cfg.steam_trial;
        let (selected, other) = if trial {
            ("Free Trial", "Full Game")
        } else {
            ("Full Game", "Free Trial")
        };
        let hint = div().flex().flex_col().gap_1();
        let message = match files {
            SteamFiles::Found => {
                return hint.child(text("Game files detected", 12., palette.muted));
            }
            SteamFiles::Missing => "Game files not found".into(),
            SteamFiles::Unknown => "Couldn’t inspect Steam libraries".into(),
            SteamFiles::OtherEdition => format!("{selected} selected · {other} detected"),
        };
        let mismatch = files == SteamFiles::OtherEdition;
        hint.child(text(message, 12., palette.caution))
            .when(mismatch, |hint| {
                hint.child(text(
                    "Files don’t confirm your account’s license.",
                    11.,
                    palette.muted,
                ))
            })
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_x_3()
                    .items_center()
                    .when(mismatch, |row| {
                        row.child(
                            palette
                                .control("switch-steam-entry")
                                .child(text(format!("Use {other}"), 12., palette.link))
                                .hover(|s| s.underline())
                                .on_click(cx.listener(move |s, _, _, cx| {
                                    if s.cfg.steam_trial == trial
                                        && s.steam_files() == Some(SteamFiles::OtherEdition)
                                    {
                                        s.set_cfg(|cfg| cfg.steam_trial = !trial, cx);
                                    }
                                })),
                        )
                    })
                    .child(
                        palette
                            .control("steam-library")
                            .child(text("Open Steam Library", 12., palette.link))
                            .hover(|s| s.underline())
                            .on_click(cx.listener(|s, _, _, cx| s.open_steam(cx))),
                    ),
            )
    }

    fn edition_picker(&self, scale: f32, palette: &Palette, cx: &mut Context<Self>) -> Div {
        let steam = self.cfg.edition == Edition::Steam;
        let account = |label, selected| {
            palette
                .pair(label, selected)
                .min_h(px(34. * scale))
                .text_size(px(13. * scale))
        };
        div()
            .flex()
            .flex_col()
            .gap_1()
            .flex_none()
            .child(palette.cap("SERVICE ACCOUNT").text_size(px(10. * scale)))
            .child(
                div()
                    .flex()
                    .gap(px(4. * scale))
                    .child(account("Steam", steam).on_click(
                        cx.listener(|s, _, _, cx| s.set_cfg(|c| c.edition = Edition::Steam, cx)),
                    ))
                    .child(account("Windows", !steam).on_click(
                        cx.listener(|s, _, _, cx| s.set_cfg(|c| c.edition = Edition::Windows, cx)),
                    )),
            )
    }

    fn launch_status(&self, palette: &Palette, cx: &mut Context<Self>) -> Div {
        div()
            .min_w(px(0.))
            .flex()
            .flex_col()
            .gap(px(2.))
            .child(text(self.session.label(), 14., palette.ink))
            .child(text(self.current_route(), 12., palette.muted))
            .when(
                self.session == Session::SteamUnconfirmed && !self.alert,
                |status| status.child(self.report_button("report-timeout", palette, cx)),
            )
            .when_some(
                self.steam_files().filter(|_| self.layout_draft.is_some()),
                |status, files| status.child(self.steam_hint(files, palette, cx)),
            )
            .when_some(self.sign_in.as_ref(), |s, state| {
                s.when_some(state.progress, |row, progress| {
                    row.child(div().h(px(4.)).w_full().bg(rgb(palette.rule)).child(
                        div().h_full().w(relative(progress as f32)).bg(gradient(
                            90.,
                            palette.primary_bottom,
                            palette.primary_top,
                        )),
                    ))
                })
                .when(!state.details.is_empty(), |row| {
                    row.child(text(state.details.clone(), 12., palette.muted))
                })
            })
            .when(!self.message.is_empty() && !self.alert, |s| {
                s.child(text(self.message.clone(), 12., palette.muted).line_clamp(2))
            })
    }

    fn cancel_button(&self, palette: &Palette, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        self.sign_in
            .as_ref()
            .filter(|session| session.can_cancel)
            .map(|_| {
                palette
                    .button("cancel-sign-in", "Cancel")
                    .flex_none()
                    .on_click(cx.listener(|s, _, _, cx| s.cancel_sign_in(cx)))
            })
    }

    fn launch_controls(
        &self,
        placement: PlayPlacement,
        compact: bool,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let sidebar = placement == PlayPlacement::Sidebar;
        let account = self
            .edition_picker(1., palette, cx)
            .when(!sidebar, |section| {
                section.w(px(if compact { 188. } else { 225. }))
            });
        let status = self
            .launch_status(palette, cx)
            .when(!sidebar, |section| section.flex_1());
        let cancel = self.cancel_button(palette, cx);
        let play = self.play_button(1., palette, cx).map(|button| {
            if sidebar {
                button.w_full()
            } else {
                button.w(px(190.))
            }
        });
        let controls = div().flex_none().flex().map(|row| {
            if sidebar {
                row.flex_col().gap_2()
            } else {
                row.mx_auto()
                    .max_w(px(1440.))
                    .w_full()
                    .px_6()
                    .py_3()
                    .items_center()
                    .gap_4()
            }
        });

        if placement == PlayPlacement::Top {
            controls
                .child(play)
                .child(account)
                .child(status)
                .children(cancel)
        } else {
            controls
                .child(account)
                .child(status)
                .children(cancel)
                .child(play)
        }
    }

    fn action_bar(
        &self,
        placement: PlayPlacement,
        compact: bool,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        div()
            .flex_none()
            .bg(rgb(palette.surface))
            .border_color(rgb(palette.rule))
            .map(|bar| {
                if placement == PlayPlacement::Top {
                    bar.border_b_1()
                } else {
                    bar.border_t_1()
                }
            })
            .child(self.launch_controls(placement, compact, palette, cx))
    }

    fn console_sidebar(&self, show_links: bool, palette: &Palette, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .flex_col()
            .flex_none()
            .w(px(SIDEBAR_WIDTH))
            .p_4()
            .gap_4()
            .bg(rgb(palette.surface))
            .border_r_1()
            .border_color(rgb(palette.rule))
            .child(self.brand(palette))
            .child(self.navigation(true, 1., palette, cx))
            .when(show_links, |sidebar| {
                sidebar.child(
                    div()
                        .flex()
                        .flex_col()
                        .items_start()
                        .child(palette.link("guide", "Play Guide ↗", GUIDE))
                        .child(palette.link("community", "Community ↗", COMMUNITY))
                        .child(palette.link("store", "Online Store ↗", STORE)),
                )
            })
            .child(div().flex_1())
            .child(self.launch_controls(PlayPlacement::Sidebar, false, palette, cx))
    }

    fn field_row(
        &self,
        field: Field,
        label: &'static str,
        auto: &'static str,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let path = field.path(&self.cfg);
        let val = path
            .as_ref()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|| auto.to_owned());
        let mut row = div().flex().items_center().gap_2().pt_2().pb_2().child(
            div()
                .flex_1()
                .min_w(px(0.))
                .flex()
                .flex_col()
                .child(text(label, 14., palette.ink))
                .child(text(val, 12., palette.muted).truncate()),
        );
        if path.is_some() {
            row = row.child(
                palette
                    .control((label, 1usize))
                    .px_2()
                    .py_1()
                    .child(text("Reset", 12., palette.link))
                    .on_click(cx.listener(move |s, _, _, cx| s.reset_field(field, cx))),
            );
        }
        row.child(
            palette
                .button(label, "Browse…")
                .on_click(cx.listener(move |s, _, _, cx| s.pick(field, cx))),
        )
    }
    fn game_options(&self, compact: bool, palette: &Palette, cx: &mut Context<Self>) -> Div {
        let engine = self.cfg.native_backend;
        #[cfg(unix)]
        let integrated = self.cfg.uses_integrated_sign_in();
        let cards = div().flex().gap_3();
        let cards = if compact {
            cards.flex_col()
        } else {
            cards.items_start()
        };
        let card = || palette.card().flex_1();
        #[cfg(windows)]
        let left = card()
            .child(palette.heading(
                "Play options",
                "Steam accounts always open the selected Steam library entry.",
            ))
            .child(palette.cap("SQUARE ENIX WINDOWS LAUNCHER"))
            .child(
                div()
                    .flex()
                    .gap_1()
                    .child(palette.pair("Official", !engine).on_click(cx.listener(
                        |s, _, _, cx| {
                            s.set_cfg(
                                |c| {
                                    c.native_backend = false;
                                    c.integrated_login = false;
                                },
                                cx,
                            )
                        },
                    )))
                    .child(palette.pair("XIVLauncher", engine).on_click(cx.listener(
                        |s, _, _, cx| {
                            s.set_cfg(
                                |c| {
                                    c.native_backend = true;
                                    c.integrated_login = false;
                                },
                                cx,
                            )
                        },
                    ))),
            )
            .child(text(
                "XIVLauncher requires a separate installation. Choose your game folder there.",
                13.,
                palette.muted,
            ))
            .child(palette.link(
                "xl-help",
                "XIVLauncher for Windows ↗",
                "https://goatcorp.github.io/",
            ));
        #[cfg(unix)]
        let left = card()
            .child(palette.heading(
                "Play options",
                "Choose who handles account verification and updates.",
            ))
            .child(palette.cap("LAUNCHER ENGINE"))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_1()
                    .child(palette.pair("Official", !engine).on_click(
                        cx.listener(|s, _, _, cx| s.set_cfg(|c| { c.native_backend = false; c.integrated_login = false; }, cx)),
                    ))
                    .child(palette.pair("External XIVLauncher.Core", engine && !integrated).on_click(
                        cx.listener(|s, _, _, cx| s.set_cfg(|c| { c.native_backend = true; c.integrated_login = false; }, cx)),
                    ))
                    .child(palette.pair("Integrated sign-in", integrated).on_click(
                        cx.listener(|s, _, _, cx| s.set_cfg(|c| { c.native_backend = true; c.integrated_login = true; }, cx)),
                    )),
            )
            .child(text(
                "Integrated sign-in needs the Aethergate-compatible XIVLauncher.Core build. Native Steam also needs the Aethergate hook for XLCore [XLM].",
                13.,
                palette.muted,
            ))
            .child(palette.link("xl-help", "XIVLauncher setup guide  ↗", XL_GUIDE));
        let left = left
            .child(palette.line())
            .child(palette.cap("STEAM LIBRARY ENTRY"))
            .child(
                div()
                    .flex()
                    .gap_1()
                    .child(palette.pair("Full Game", !self.cfg.steam_trial).on_click(
                        cx.listener(|s, _, _, cx| s.set_cfg(|c| c.steam_trial = false, cx)),
                    ))
                    .child(palette.pair("Free Trial", self.cfg.steam_trial).on_click(
                        cx.listener(|s, _, _, cx| s.set_cfg(|c| c.steam_trial = true, cx)),
                    )),
            )
            .child(text(
                "Select the library entry that matches your Steam service account.",
                13.,
                palette.muted,
            ));
        let right =
            card()
                .child(palette.heading(
                    "Square Enix Windows edition",
                    if cfg!(windows) {
                        "Use the official installer or select an existing boot executable."
                    } else {
                        "Use the same Wine prefix for installation and play."
                    },
                ))
                .when(cfg!(unix), |card| {
                    card.child(self.field_row(
                        Field::Prefix,
                        "Wine prefix",
                        "Wine default ($WINEPREFIX or ~/.wine)",
                        palette,
                        cx,
                    ))
                })
                .child(self.field_row(
                    Field::Boot,
                    "Installed boot executable",
                    "Detect in the standard install folder",
                    palette,
                    cx,
                ))
                .child(self.field_row(
                    Field::Setup,
                    "Website installer",
                    "Select your downloaded ffxivsetup.exe",
                    palette,
                    cx,
                ))
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .items_center()
                        .child(palette.button("run-setup", "Run installer").on_click(
                            cx.listener(|s, _, _, cx| s.launch(LaunchMode::Installer, cx)),
                        ))
                        .child(palette.link("download", "Official download  ↗", DOWNLOAD)),
                );
        cards.child(left).child(right)
    }

    fn settings(
        &self,
        width: f32,
        compact: bool,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let appearance_columns = if width >= 560. { 4 } else { 2 };
        let close = self.cfg.close_on_game_start;
        let general = palette
            .card()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .flex_wrap()
                    .gap_2()
                    .child(serif("General", 22., palette.ink))
                    .child(self.report_button("report-settings", palette, cx)),
            )
            .child(
                palette
                    .pair("Close launcher when game starts", close)
                    .child(if close { "  ·  On" } else { "  ·  Off" })
                    .on_click(cx.listener(|s, _, _, cx| {
                        s.set_cfg(|cfg| cfg.close_on_game_start = !cfg.close_on_game_start, cx)
                    })),
            )
            .when(!close, |card| {
                card.child(palette.cap("WHEN THE GAME STARTS"))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_1()
                            .child(
                                palette
                                    .pair("Stay open", !self.cfg.minimize_on_game_start)
                                    .on_click(cx.listener(|s, _, _, cx| {
                                        s.set_cfg(|cfg| cfg.minimize_on_game_start = false, cx)
                                    })),
                            )
                            .child(
                                palette
                                    .pair("Minimize", self.cfg.minimize_on_game_start)
                                    .on_click(cx.listener(|s, _, _, cx| {
                                        s.set_cfg(|cfg| cfg.minimize_on_game_start = true, cx)
                                    })),
                            ),
                    )
                    .when(self.cfg.minimize_on_game_start, |card| {
                        card.child(
                            div().flex().child(
                                palette
                                    .pair("Restore on game exit", self.cfg.restore_on_game_exit)
                                    .on_click(cx.listener(|s, _, _, cx| {
                                        s.set_cfg(
                                            |cfg| {
                                                cfg.restore_on_game_exit = !cfg.restore_on_game_exit
                                            },
                                            cx,
                                        )
                                    })),
                            ),
                        )
                    })
            });
        let appearance = palette
            .card()
            .child(serif("Appearance", 22., palette.ink))
            .child(
                palette
                    .pair(
                        "Show primary character on Home",
                        self.cfg.characters.show_on_home,
                    )
                    .child(if self.cfg.characters.show_on_home {
                        "  ·  On"
                    } else {
                        "  ·  Off"
                    })
                    .on_click(cx.listener(|view, _, _, cx| {
                        view.set_cfg(
                            |cfg| {
                                cfg.characters.show_on_home = !cfg.characters.show_on_home;
                            },
                            cx,
                        )
                    })),
            )
            .child(
                div()
                    .grid()
                    .grid_cols(appearance_columns)
                    .gap_2()
                    .children(THEMES.map(|theme| {
                        let preset = Palette::for_theme(theme);
                        palette
                            .pair(preset.name, self.cfg.theme == theme)
                            .gap_2()
                            .child(palette.dot(preset.primary_bottom))
                            .on_click(
                                cx.listener(move |s, _, _, cx| s.set_cfg(|c| c.theme = theme, cx)),
                            )
                    })),
            )
            .child(palette.cap("INTERFACE SIZE"))
            .child(
                div()
                    .flex()
                    .gap_2()
                    .children(zoom::SIZES.map(|(size, label)| {
                        palette
                            .pair(label, self.cfg.interface_size == size)
                            .on_click(cx.listener(move |s, _, _, cx| {
                                s.set_cfg(|c| c.interface_size = size, cx)
                            }))
                    })),
            );
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .flex_wrap()
                    .gap_2()
                    .child(serif("Settings", 30., palette.ink))
                    .when(!self.busy && !self.updates.installing(), |header| {
                        header.child(
                            palette
                                .button("open-setup-wizard", "Setup wizard")
                                .on_click(cx.listener(|s, _, _, cx| s.reopen_setup(cx))),
                        )
                    })
                    .child(
                        palette
                            .button("back", "←  Back to Home")
                            .on_click(cx.listener(|s, _, _, cx| s.navigate(Page::Home, cx))),
                    ),
            )
            .child(general)
            .child(appearance)
            .when(self.layout_draft.is_none(), |settings| {
                settings.child(self.artwork_options(appearance_columns, palette, cx))
            })
            .child(self.game_options(compact, palette, cx))
            .child(self.update_settings(palette, cx))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_3()
                    .items_center()
                    .child(palette.link(
                        "mog-station",
                        "Mog Station ↗",
                        "https://www.mogstation.com/",
                    ))
                    .child(palette.link(
                        "support",
                        "Square Enix support ↗",
                        "https://support.na.square-enix.com/",
                    ))
                    .child(palette.link("community-settings", "Community ↗", COMMUNITY))
                    .child(palette.link("store-settings", "Online Store ↗", STORE))
                    .child(div().flex_1())
                    .child(text("English (NA)", 11., palette.muted)),
            )
    }
}

fn center_status(center: &DataCenter, palette: &Palette) -> (String, u32) {
    let count = center.worlds.len();
    let online = center
        .worlds
        .iter()
        .filter(|world| world.availability == Availability::Online)
        .count();
    let unknown = center
        .worlds
        .iter()
        .filter(|world| world.availability == Availability::Unknown)
        .count();
    if unknown == count {
        ("Status unknown".into(), palette.muted)
    } else if online == count {
        (format!("{online}/{count} online"), palette.online)
    } else if online + unknown == count {
        (format!("{online}/{count} confirmed online"), palette.muted)
    } else {
        (format!("{online}/{count} online"), palette.caution)
    }
}

fn availability_label(availability: Availability, palette: &Palette) -> (&'static str, u32) {
    match availability {
        Availability::Online => ("Online", palette.online),
        Availability::PartialMaintenance => ("Partial maintenance", palette.caution),
        Availability::Maintenance => ("Maintenance", palette.alert),
        Availability::Unknown => ("Status unavailable", palette.muted),
    }
}

fn world_row(world: &World, stale: bool, palette: &Palette) -> Div {
    let (availability, color) = availability_label(world.availability, palette);
    let classification = world.classification.as_deref().unwrap_or("");
    let creation = match world.character_creation {
        Some(true) => "New characters open",
        Some(false) => "New characters restricted",
        None => "",
    };
    let details = [classification, creation]
        .into_iter()
        .filter(|v| !v.is_empty())
        .collect::<Vec<_>>()
        .join(" · ");
    div()
        .flex()
        .items_start()
        .gap_2()
        .child(palette.dot(color).mt_2())
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .child(text(world.name.clone(), 14., palette.ink).line_height(px(19.)))
                .when(!details.is_empty(), |s| {
                    s.child(text(details, 11., palette.muted).line_height(px(16.)))
                }),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .items_end()
                .child(text(availability, 12., color).line_height(px(19.)))
                .when(
                    stale && world.availability != Availability::Unknown,
                    |label| {
                        label.child(text("Last known", 11., palette.muted).line_height(px(16.)))
                    },
                ),
        )
}

impl Launcher {
    fn draft_shell(
        &self,
        layout: HomeLayout,
        size: Size<f32>,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let sidebar =
            layout == HomeLayout::CompactConsole && size.width >= 980. && size.height >= 530.;
        let width = size.width - if sidebar { SIDEBAR_WIDTH } else { 0. };
        let compact = width < 980.;
        let top_play = layout == HomeLayout::PlayFirst && self.page == Page::Home;
        let (id, page) = match self.page {
            Page::Home => (
                ElementId::from(("home-scroll", layout as usize)),
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .children(
                        self.world_badge(palette, cx)
                            .map(|badge| div().flex().child(badge)),
                    )
                    .child(self.draft_home(layout, width, size.height, palette, cx)),
            ),
            Page::News | Page::Patches | Page::Manage | Page::GameSettings => {
                unreachable!("only available in the main layout")
            }
            Page::Worlds => (
                ElementId::from("worlds-scroll"),
                self.worlds_page(width, palette, cx),
            ),
            Page::Character => return self.character_page(size, palette, cx),
            Page::Settings => (
                ElementId::from("settings-scroll"),
                self.settings(width - 48., compact, palette, cx),
            ),
        };
        let content = div()
            .flex_1()
            .min_w(px(0.))
            .flex()
            .flex_col()
            .child(
                div()
                    .id(id)
                    .flex_1()
                    .min_h(px(0.))
                    .overflow_y_scroll()
                    .when(self.page == Page::Worlds, |page| {
                        page.track_scroll(&self.world_scroll)
                    })
                    .child(div().w_full().max_w(px(1440.)).mx_auto().p_6().child(page)),
            )
            .children(
                self.launch_notices(palette, cx)
                    .map(|notices| notices.border_t_1().border_color(rgb(palette.rule))),
            )
            .when(!sidebar && !top_play, |content| {
                content.child(self.action_bar(PlayPlacement::Bottom, compact, palette, cx))
            });
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(self.layout_picker(layout, palette, cx))
            .when(!sidebar, |shell| {
                shell.child(self.header(compact, palette, cx))
            })
            .when(top_play, |shell| {
                shell.child(self.action_bar(PlayPlacement::Top, compact, palette, cx))
            })
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h(px(0.))
                    .when(sidebar, |row| {
                        row.child(self.console_sidebar(size.height >= 620., palette, cx))
                    })
                    .child(content),
            )
    }
}

impl Render for Launcher {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(state) = &mut self.sign_in
            && std::mem::take(&mut state.focus_prompt)
            && let Some(prompt) = &state.prompt
        {
            let focus = prompt.first().read(cx).focus.clone();
            window.defer(cx, move |window, _| focus.focus(window));
        }
        // Resolve by name after a refresh or region reorder. Scroll only on a
        // badge click, once GPUI has laid out the destination row.
        if self.page == Page::Worlds
            && self.reveal_pin
            && self.wizard.is_none()
            && let Some(name) = &self.cfg.pinned_world
            && let Some((region, _)) = self.worlds.find(name)
        {
            self.worlds.selected = region;
            self.reveal_pin = false;
            self.pinned_anchor.scroll_to(window, cx);
            window.request_animation_frame();
        }
        let client = matches!(window.window_decorations(), Decorations::Client { .. })
            && !window.is_fullscreen();
        let size = zoom::apply(self.cfg.interface_size, window);
        let palette = Palette::for_theme(self.cfg.theme);
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(palette.canvas))
            .font_family(SANS)
            .text_size(px(14.))
            .text_color(rgb(palette.ink))
            .track_focus(&self.root_focus)
            .tab_group()
            .on_key_down(cx.listener(|s, event: &KeyDownEvent, w, cx| {
                match event.keystroke.key.as_str() {
                    key @ ("up" | "down") => {
                        if let Some(menu) = &s.menu {
                            menu.step(key == "up", w);
                            cx.stop_propagation();
                        }
                    }
                    "escape" if s.menu.is_some() => {
                        s.dismiss_menu(w, cx);
                        cx.stop_propagation();
                    }
                    key @ ("escape" | "enter")
                        if s.page == Page::Character && s.character_key(key, w, cx) =>
                    {
                        cx.stop_propagation()
                    }
                    "tab" => {
                        s.dismiss_menu(w, cx);
                        if event.keystroke.modifiers.shift {
                            w.focus_prev()
                        } else {
                            w.focus_next()
                        }
                        cx.stop_propagation()
                    }
                    "escape" if s.sign_in.as_ref().is_some_and(|session| session.can_cancel) => {
                        s.cancel_sign_in(cx)
                    }
                    "enter"
                        if s.sign_in
                            .as_ref()
                            .and_then(|session| session.prompt.as_ref())
                            .is_some_and(|prompt| match prompt {
                                Prompt::Account {
                                    username, password, ..
                                } => {
                                    username.read(cx).focus.is_focused(w)
                                        || password.read(cx).focus.is_focused(w)
                                }
                                Prompt::Otp { code, .. } => code.read(cx).focus.is_focused(w),
                            }) =>
                    {
                        s.submit_prompt(cx);
                        cx.stop_propagation();
                    }
                    "escape" if s.wizard.is_some() => {
                        s.dismiss_setup(cx);
                        cx.stop_propagation();
                    }
                    "escape" if s.page != Page::Home => s.navigate(Page::Home, cx),
                    _ => {}
                }
            }))
            .child(if let Some(wizard) = &self.wizard {
                self.setup_wizard(wizard, client, palette, cx)
            } else {
                match self.layout_draft {
                    Some(layout) => self.draft_shell(layout, size, palette, cx),
                    None => self.launcher_shell(size, client, palette, cx),
                }
            })
            .when(client && !window.is_maximized(), |root| {
                root.children(header::resize_handles())
            })
    }
}
