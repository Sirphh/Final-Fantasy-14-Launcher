use super::*;
use character::{History, Job, Role, Section};
use chrono::DateTime;

struct Layout {
    inset: f32,
    gap: f32,
    photo: f32,
    gear: f32,
    jobs: f32,
    stacked: bool,
    compact: bool,
    roomy: bool,
}

impl Layout {
    fn new(stage: f32) -> Self {
        let inset = (stage * 0.016).clamp(12., 24.);
        let width = stage.min(1560.) - 2. * inset;
        let gap = (width * 0.012).clamp(10., 18.);
        let stacked = width < 940.;
        let compact = width < 660.;
        let roomy = width >= 1120.;
        let photo = (width * 0.185).max(118.);
        let gear = if stacked {
            width.min(450.)
        } else {
            width * 0.305
        };
        let jobs =
            width - if stacked { 0. } else { gear + gap } - if compact { 0. } else { photo + gap };
        Self {
            inset,
            gap,
            photo,
            gear,
            jobs,
            stacked,
            compact,
            roomy,
        }
    }
}

fn panel(palette: &Palette) -> Div {
    let opacity = if palette.surface == 0 { 1. } else { 0.68 };
    div()
        .flex()
        .flex_col()
        .min_w(px(0.))
        .rounded(px(8.))
        .border_1()
        .border_color(translucent(palette.muted, 0.24))
        .bg(translucent(palette.surface, opacity))
}

fn heading(label: &str, palette: &Palette) -> Div {
    text(label.to_owned(), 17., palette.ink).font_weight(FontWeight::MEDIUM)
}

fn progress(current: u64, total: u64, palette: &Palette) -> Div {
    div()
        .w_full()
        .h(px(6.))
        .rounded(px(3.))
        .overflow_hidden()
        .bg(rgb(palette.raised))
        .child(
            div()
                .w(relative(current as f32 / total.max(1) as f32))
                .h_full()
                .bg(rgb(palette.accent)),
        )
}

fn count(number: u32) -> String {
    if number < 1000 {
        number.to_string()
    } else {
        format!("{},{:03}", count(number / 1000), number % 1000)
    }
}

fn timestamp(seconds: i64, format: &str) -> String {
    DateTime::from_timestamp(seconds, 0)
        .map(|time| time.format(format).to_string())
        .unwrap_or_else(|| "—".into())
}

fn role_category(role: &Role) -> usize {
    match role.name.as_str() {
        "Disciples of the Hand" => 1,
        "Disciples of the Land" => 2,
        _ => 0,
    }
}

impl CharacterView {
    fn symbol(&self, url: &Option<String>, size: f32, palette: &Palette) -> Div {
        div()
            .size(px(size))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .map(|block| match self.image(url) {
                Some(icon) => block.child(img(icon).size_full().object_fit(ObjectFit::Contain)),
                None => block.child(text("–", 12., palette.muted)),
            })
    }

    fn portrait(&self, profile: &Profile, layout: &Layout, palette: &Palette) -> Div {
        let frame = div()
            .relative()
            .w(px(layout.photo))
            .flex_none()
            .overflow_hidden()
            .rounded(px(8.))
            .border_1()
            .border_color(translucent(palette.muted, 0.38))
            .bg(rgb(palette.raised));
        if let Some(photo) = self.image(&profile.portrait) {
            frame.child(
                img(photo)
                    .absolute()
                    .top_0()
                    .left_0()
                    .w_full()
                    .h(relative(if layout.compact { 1. } else { 1.38 }))
                    .object_fit(ObjectFit::Cover),
            )
        } else if let Some(face) = self.image(&profile.character.avatar) {
            frame.flex().justify_center().child(
                img(face)
                    .w_full()
                    .h(px(layout.photo))
                    .object_fit(ObjectFit::Contain),
            )
        } else {
            frame
                .flex()
                .items_center()
                .justify_center()
                .child(text("—", 20., palette.muted))
        }
    }

    fn identity(&self, profile: &Profile, layout: &Layout, palette: &Palette) -> Div {
        let size = if layout.roomy { 16. } else { 14. };
        let crest = div().relative().size(px(28.)).flex_none().children(
            profile
                .crest
                .iter()
                .filter_map(|url| self.images.get(url))
                .map(|image| img(image.clone()).absolute().inset_0().size_full()),
        );
        let attribute = |value: String, icon: Option<Div>| {
            div()
                .flex()
                .gap_2()
                .items_center()
                .min_h(px(26.))
                .when(!layout.compact, |field| {
                    field.w(px(if layout.roomy { 305. } else { 254. }))
                })
                .children(icon)
                .child(text(value, size, palette.ink).min_w(px(0.)))
        };
        let line = || {
            div().flex().gap_1().map(|row| {
                if layout.compact {
                    row.flex_col().items_start()
                } else {
                    row.flex_wrap().items_center()
                }
            })
        };
        div()
            .min_w(px(0.))
            .flex()
            .flex_col()
            .justify_center()
            .gap(px(if layout.roomy { 11. } else { 6. }))
            .child(
                div()
                    .child(
                        serif(
                            profile.character.name.clone(),
                            if layout.roomy {
                                45.
                            } else if layout.compact {
                                28.
                            } else {
                                36.
                            },
                            palette.ink,
                        )
                        .line_height(relative(1.11)),
                    )
                    .when_some(profile.title.clone(), |block, title| {
                        block.child(serif(
                            format!("‹ {title} ›"),
                            if layout.roomy { 23. } else { 19. },
                            palette.link,
                        ))
                    }),
            )
            .child(
                line()
                    .when_some(profile.race.clone(), |row, value| {
                        row.child(attribute(value, None))
                    })
                    .child(attribute(profile.character.world.clone(), None)),
            )
            .when(
                profile.company.is_some() || profile.guild.is_some(),
                |block| {
                    block.child(
                        line()
                            .when_some(profile.company.clone(), |row, company| {
                                row.child(attribute(
                                    company,
                                    Some(self.symbol(&profile.insignia, 28., palette)),
                                ))
                            })
                            .when_some(profile.guild.clone(), |row, guild| {
                                row.child(attribute(
                                    guild,
                                    (!profile.crest.is_empty()).then_some(crest),
                                ))
                            }),
                    )
                },
            )
    }

    fn active(&self, profile: &Profile, layout: &Layout, theme: Theme, palette: &Palette) -> Div {
        let person = &profile.character;
        let experience = profile.active_job().and_then(|job| job.experience);
        let size = if layout.roomy { 62. } else { 49. };
        let active = div()
            .flex()
            .flex_1()
            .min_w(px(0.))
            .flex_col()
            .gap_1()
            .child(serif(
                person
                    .job
                    .clone()
                    .unwrap_or_else(|| "Job unavailable".into()),
                if layout.roomy { 24. } else { 21. },
                palette.ink,
            ))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .justify_between()
                    .items_center()
                    .when_some(person.level, |row, level| {
                        row.child(text(format!("Lv. {level}"), 16., palette.link))
                    })
                    .when_some(profile.average(), |row, average| {
                        row.child(text(format!("Item Level  {average}"), 15., palette.link))
                    }),
            )
            .when_some(experience, |block, (current, total)| {
                block.child(
                    div()
                        .id("active-xp")
                        .child(progress(current, total, palette))
                        .tooltip(hint(theme, format!("EXP  {current} / {total}"), vec![])),
                )
            });
        panel(palette)
            .flex_row()
            .items_center()
            .p(px(if layout.roomy { 18. } else { 12. }))
            .gap_4()
            .child(
                div()
                    .bg(rgb(palette.raised))
                    .rounded(px(4.))
                    .border_1()
                    .border_color(rgb(palette.rule))
                    .child(self.symbol(&profile.active_icon, size, palette)),
            )
            .child(active)
    }

    fn job(&self, job: &Job, named: bool, theme: Theme, palette: &Palette) -> Stateful<Div> {
        let level = job
            .level
            .map_or_else(|| "—".into(), |value| value.to_string());
        let mut info = vec![job.level.map_or_else(
            || "Not learned or unavailable".into(),
            |value| format!("Level {value}"),
        )];
        if let Some((current, total)) = job.experience {
            info.push(format!("EXP  {current} / {total}"));
        }
        div()
            .id(SharedString::from(format!("job-{}", job.name)))
            .flex()
            .min_w(px(0.))
            .items_center()
            .gap_2()
            .h(px(23.))
            .rounded(px(3.))
            .hover(|row| row.bg(rgb(palette.hover)))
            .child(self.symbol(&job.icon, 23., palette))
            .when(named, |row| {
                row.child(
                    text(job.name.clone(), 13., palette.ink)
                        .min_w(px(0.))
                        .flex_1()
                        .truncate(),
                )
            })
            .child(
                text(
                    level,
                    15.,
                    if job.level.is_some() {
                        palette.ink
                    } else {
                        palette.muted
                    },
                )
                .whitespace_nowrap()
                .flex_none(),
            )
            .tooltip(hint(theme, job.name.clone(), info))
    }

    fn role(&self, role: &Role, narrow: bool, theme: Theme, palette: &Palette) -> Div {
        let label = match role.name.as_str() {
            "Melee DPS" if narrow => "Melee",
            "Physical Ranged DPS" if narrow => "Phys. Ranged",
            "Magical Ranged DPS" if narrow => "Mag. Ranged",
            "Physical Ranged DPS" => "Physical Ranged",
            "Magical Ranged DPS" => "Magical Ranged",
            name => name,
        };
        div()
            .flex()
            .flex_col()
            .min_w(px(0.))
            .gap(px(if narrow { 0. } else { 1. }))
            .child(
                div()
                    .id(SharedString::from(format!("role-{}", role.name)))
                    .flex()
                    .items_center()
                    .gap_1()
                    .mb_1()
                    .h(px(20.))
                    .child(self.symbol(&role.icon, 16., palette))
                    .child(
                        text(
                            label.to_owned(),
                            if narrow { 11. } else { 12. },
                            palette.ink,
                        )
                        .whitespace_nowrap()
                        .flex_none(),
                    )
                    .tooltip(hint(theme, role.name.clone(), vec![])),
            )
            .children(
                role.jobs
                    .iter()
                    .map(|job| self.job(job, false, theme, palette)),
            )
    }

    fn levels(&self, profile: &Profile, width: f32, theme: Theme, palette: &Palette) -> Div {
        let Section::Public(roles) = &profile.jobs else {
            let message = if matches!(profile.jobs, Section::Private) {
                "Job levels are private."
            } else if self.loading.is_some() {
                "Loading job levels…"
            } else {
                "Job levels unavailable."
            };
            return text(message, 14., palette.muted).py_4();
        };
        let roles: Vec<_> = roles
            .iter()
            .filter(|role| role_category(role) == self.category)
            .collect();
        if roles.is_empty() {
            return text(
                "No job levels available in this category.",
                14.,
                palette.muted,
            );
        }
        if self.category != 0 {
            let jobs: Vec<_> = roles.into_iter().flat_map(|role| &role.jobs).collect();
            let columns = if width < 580. { 2 } else { 3 };
            return div()
                .flex()
                .flex_col()
                .gap_3()
                .children(jobs.chunks(columns).map(|row| {
                    div().flex().gap_4().children(row.iter().map(|job| {
                        self.job(job, true, theme, palette)
                            .w(px((width - 48.) / columns as f32))
                    }))
                }));
        }
        let columns = if width < 455. { 3 } else { 5 };
        div()
            .flex()
            .flex_col()
            .gap_4()
            .children(roles.chunks(columns).map(|row| {
                div()
                    .flex()
                    .children(row.iter().enumerate().map(|(index, role)| {
                        self.role(role, width < 600., theme, palette)
                            .flex_1()
                            .when(role.name.contains("Ranged"), |block| {
                                block.flex_basis(px(35.))
                            })
                            .when(index > 0, |block| {
                                block
                                    .border_l_1()
                                    .border_color(translucent(palette.muted, 0.14))
                                    .pl(px(if width < 550. { 6. } else { 12. }))
                            })
                    }))
            }))
    }
}

impl Launcher {
    fn job_panel(
        &self,
        profile: &Profile,
        layout: &Layout,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let state = &self.characters;
        let narrow = layout.jobs < 540.;
        let tabs = ["Combat", "Crafting", "Gathering"]
            .into_iter()
            .enumerate()
            .map(|(index, label)| {
                palette
                    .control(label)
                    .px(px(if narrow { 9. } else { 15. }))
                    .py_1()
                    .rounded(px(5.))
                    .when(state.category == index, |tab| {
                        tab.bg(rgb(palette.hover))
                            .border_color(translucent(palette.accent, 0.48))
                    })
                    .hover(|tab| tab.bg(rgb(palette.selected)))
                    .child(text(
                        label,
                        13.,
                        if state.category == index {
                            palette.ink
                        } else {
                            palette.muted
                        },
                    ))
                    .on_click(cx.listener(move |view, _, _, cx| {
                        view.characters.category = index;
                        cx.notify();
                    }))
            });
        panel(palette)
            .flex_grow()
            .px(px(if narrow { 10. } else { 16. }))
            .pt_2()
            .pb_3()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .flex_wrap()
                    .justify_between()
                    .child(heading("Job Levels", palette))
                    .child(div().flex().gap_1().children(tabs)),
            )
            .child(palette.line().opacity(0.5))
            .child(state.levels(profile, layout.jobs, self.cfg.theme, palette))
    }

    fn equipment(&self, profile: &Profile, layout: &Layout, palette: &Palette) -> Div {
        let state = &self.characters;
        let size = (layout.gear * 0.132).clamp(38., 54.);
        let labels = [
            "Main hand",
            "Off hand",
            "Head",
            "Body",
            "Hands",
            "",
            "Legs",
            "Feet",
            "Earrings",
            "Necklace",
            "Bracelets",
            "Ring",
            "Ring",
        ];
        let slots = |indices: [u8; 6]| {
            div()
                .flex()
                .flex_col()
                .gap_2()
                .justify_center()
                .children(indices.map(|index| {
                    let slot = profile.gear.iter().find(|slot| slot.index == index);
                    let item = slot.and_then(|slot| slot.item.as_ref());
                    let url = item.and_then(character::Item::url);
                    let label = labels[index as usize];
                    let mut lines = Vec::new();
                    let border = match item.and_then(|item| item.rarity.as_deref()) {
                        Some("epic") => 0xb48ad7,
                        Some("rare") => 0x749cd5,
                        Some("uncommon") => 0x6ab398,
                        _ => palette.rule,
                    };
                    let title = if let Some(item) = item {
                        lines.push(item.category.clone().unwrap_or_else(|| label.to_owned()));
                        if let Some(level) = item.level {
                            lines.push(format!("Item Level {level}"));
                        }
                        lines.extend(item.attributes.iter().cloned());
                        if !item.materia.is_empty() {
                            lines.push("Materia".into());
                            lines.extend(item.materia.iter().cloned());
                        }
                        if url.is_some() {
                            lines.push("Open in the Eorzea Database ↗".into());
                        }
                        item.name.clone()
                    } else {
                        lines.push(
                            if slot.is_some() {
                                "Item details unavailable"
                            } else {
                                "No equipment listed"
                            }
                            .into(),
                        );
                        label.into()
                    };
                    div()
                        .id(("equipment", index as usize))
                        .flex_none()
                        .size(px(size))
                        .flex()
                        .items_center()
                        .justify_center()
                        .border_1()
                        .border_color(rgb(border))
                        .rounded(px(4.))
                        .bg(rgb(palette.raised))
                        .overflow_hidden()
                        .hover(|block| block.border_color(rgb(palette.focus)))
                        .child(state.symbol(
                            &item.and_then(|item| item.icon.clone()),
                            size - 3.,
                            palette,
                        ))
                        .tooltip(hint(self.cfg.theme, title, lines))
                        .when_some(url, |block, url| {
                            block
                                .tab_index(0)
                                .cursor_pointer()
                                .focus(|block| block.border_color(rgb(palette.focus)))
                                .on_click(move |_, _, cx| cx.open_url(&url))
                        })
                }))
        };
        let photo = state.image(&profile.portrait);
        panel(palette)
            .w(px(layout.gear))
            .flex_none()
            .p(px(if layout.roomy { 18. } else { 12. }))
            .gap_3()
            .when(layout.stacked, |panel| panel.mx_auto())
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_1()
                    .child(heading("Equipment", palette))
                    .child(text(
                        profile.average().map_or_else(
                            || "Avg. item level  —".into(),
                            |level| format!("Avg. item level  {level}"),
                        ),
                        13.,
                        palette.muted,
                    )),
            )
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_grow()
                    .justify_between()
                    .min_h(px(size * 6. + 46.))
                    .when_some(photo.clone(), |row, photo| {
                        row.child(
                            div()
                                .absolute()
                                .inset_0()
                                .rounded(px(5.))
                                .overflow_hidden()
                                .child(
                                    img(photo)
                                        .absolute()
                                        .inset_0()
                                        .size_full()
                                        .object_fit(ObjectFit::Contain),
                                )
                                .children([90., 270.].map(|angle| {
                                    div().absolute().inset_0().bg(linear_gradient(
                                        angle,
                                        linear_color_stop(rgb(palette.surface), 0.02),
                                        linear_color_stop(translucent(palette.surface, 0.), 0.35),
                                    ))
                                })),
                        )
                    })
                    .child(slots(character::LEFT))
                    .when(photo.is_none(), |row| {
                        row.child(
                            text(
                                if state.loading.is_some() {
                                    "Loading…"
                                } else {
                                    "Portrait unavailable"
                                },
                                13.,
                                palette.muted,
                            )
                            .my_auto()
                            .text_center(),
                        )
                    })
                    .child(slots(character::RIGHT)),
            )
    }

    fn achievement_panel(
        &self,
        profile: &Profile,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let state = &self.characters;
        let mut block = panel(palette).px_4().py_3().gap_1();
        let Section::Public(history) = &profile.achievements else {
            let message = if matches!(profile.achievements, Section::Private) {
                "Achievements are private on Lodestone."
            } else if state.loading.is_some() {
                "Loading achievements…"
            } else {
                "Achievements unavailable."
            };
            return block.child(heading("Achievements", palette)).child(text(
                message,
                14.,
                palette.muted,
            ));
        };
        let mut status = div()
            .flex_1()
            .min_w(px(0.))
            .flex()
            .flex_col()
            .gap_1()
            .items_end();
        if let Some((current, total)) = history.progress() {
            let percent = current as f64 * 100. / total as f64;
            status = status
                .child(text(
                    format!("{} / {}  ({percent:.1}%)", count(current), count(total)),
                    13.,
                    palette.ink,
                ))
                .child(progress(current.into(), total.into(), palette));
        } else if let Some(completed) = history.completed {
            status = status.child(text(
                format!("{} completed", count(completed)),
                14.,
                palette.muted,
            ));
        }
        block = block.child(
            palette
                .control("toggle-history")
                .flex()
                .items_center()
                .gap_4()
                .hover(|row| row.bg(rgb(palette.hover)))
                .child(
                    div()
                        .flex()
                        .flex_1()
                        .flex_col()
                        .gap_1()
                        .child(heading("Achievements", palette))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_4()
                                .when_some(history.points, |row, points| {
                                    row.child(text(
                                        format!("{} pts", count(points)),
                                        21.,
                                        palette.link,
                                    ))
                                })
                                .child(status),
                        ),
                )
                .child(text(
                    if state.expanded { "⌄" } else { "›" },
                    24.,
                    palette.link,
                ))
                .on_click(cx.listener(|view, _, _, cx| {
                    view.characters.expanded = !view.characters.expanded;
                    cx.notify();
                })),
        );
        block
    }

    fn history(&self, history: &History, palette: &Palette, cx: &mut Context<Self>) -> Div {
        let selected = history
            .categories
            .iter()
            .find(|category| Some(category.id) == self.characters.achievement_filter);
        let mut categories = div().flex().flex_wrap().gap_2();
        for category in std::iter::once(None).chain(history.categories.iter().map(Some)) {
            let id = category.map(|category| category.id);
            let label = category.map_or_else(
                || "All".into(),
                |category| {
                    if let Some((current, total)) = category.progress {
                        format!("{}  {current}/{total}", category.name)
                    } else {
                        category.name.clone()
                    }
                },
            );
            categories = categories.child(
                palette
                    .button(("category", id.map_or(0, Id::get) as usize), label)
                    .px_2()
                    .when(id == selected.map(|category| category.id), |button| {
                        button
                            .border_color(rgb(palette.accent))
                            .bg(rgb(palette.selected))
                    })
                    .on_click(cx.listener(move |view, _, _, cx| {
                        view.characters.achievement_filter = id;
                        cx.notify();
                    })),
            );
        }
        let mut list = panel(palette)
            .p_4()
            .gap_2()
            .child(heading("Recent achievements", palette))
            .child(categories);
        let mut empty = true;
        for recent in &history.recent {
            if selected.is_some_and(|category| category.name != recent.category) {
                continue;
            }
            empty = false;
            list = list.child(palette.line().opacity(0.35)).child(
                div()
                    .flex()
                    .gap_2()
                    .items_center()
                    .child(text(recent.category.clone(), 13., palette.link).w(px(110.)))
                    .child(
                        text(recent.name.clone(), 14., palette.ink)
                            .min_w(px(0.))
                            .flex_1(),
                    )
                    .when_some(recent.date, |row, seconds| {
                        row.child(text(timestamp(seconds, "%Y-%m-%d"), 13., palette.muted))
                    }),
            );
        }
        list.when(empty, |block| {
            block.child(text(
                "No recent achievements listed for this category.",
                14.,
                palette.muted,
            ))
        })
    }

    fn details(
        &self,
        profile: &Profile,
        layout: &Layout,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let state = &self.characters;
        let label = if self.offline {
            "Cached · Offline"
        } else if state.cached {
            "Cached"
        } else {
            "Lodestone"
        };
        let date = timestamp(profile.updated as i64, "%Y-%m-%d %H:%M UTC");
        let fields = div()
            .flex()
            .flex_col()
            .gap_1()
            .child(heading("Details", palette))
            .children(profile.details.iter().map(|(name, value)| {
                div()
                    .flex()
                    .gap_3()
                    .child(
                        text(name.clone(), 13., palette.muted).w(px(if layout.roomy {
                            136.
                        } else {
                            84.
                        })),
                    )
                    .child(text(value.clone(), 14., palette.ink))
            }));
        let status = div()
            .flex()
            .flex_col()
            .gap_1()
            .child(text(
                format!("{label}  ·  Last updated"),
                13.,
                palette.muted,
            ))
            .child(text(date, 14., palette.ink))
            .when_some(state.loading, |status, message| {
                status.child(text(message, 13., palette.link))
            })
            .when_some(
                state.message.or_else(|| {
                    (profile.incomplete && state.loading.is_none())
                        .then_some("Some profile details are unavailable.")
                }),
                |status, message| status.child(text(message, 13., palette.caution)),
            );
        panel(palette)
            .p_4()
            .flex_row()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_3()
            .child(fields)
            .child(status)
            .child(self.profile_actions(profile.character.id, palette, cx))
    }

    pub(super) fn profile_page(
        &self,
        profile: &Profile,
        stage: f32,
        height: f32,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let layout = Layout::new(stage);
        let gap = px(layout.gap);
        let state = &self.characters;
        let offset = px(layout.photo + layout.gap);
        let summary = px(94.);
        let top = if layout.roomy {
            (height - 866.).clamp(24., 84.)
        } else {
            20.
        };
        let photo = state.portrait(profile, &layout, palette);
        let identity = state.identity(profile, &layout, palette);
        let jobs = div()
            .flex()
            .flex_col()
            .flex_grow()
            .gap(gap)
            .when(!layout.compact, |column| column.ml(offset))
            .child(state.active(profile, &layout, self.cfg.theme, palette))
            .child(self.job_panel(profile, &layout, palette, cx));
        let mut overview = div().relative().flex().flex_col().gap(gap);
        if layout.compact {
            overview = overview.child(div().flex().gap(gap).child(photo).child(identity.flex_1()));
        } else {
            overview = overview
                .child(photo.absolute().left_0().top_0().bottom(summary + gap))
                .child(identity.ml(offset + px(10.)).min_h(px(if layout.roomy {
                    174.
                } else {
                    136.
                })));
        }
        let main = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w(px(0.))
            .gap(gap)
            .child(jobs)
            .child(
                self.achievement_panel(profile, palette, cx)
                    .h(summary)
                    .flex_none(),
            );
        overview = overview.child(
            div()
                .flex()
                .gap(gap)
                .child(main)
                .when(!layout.stacked, |row| {
                    row.child(self.equipment(profile, &layout, palette))
                }),
        );
        div()
            .relative()
            .w_full()
            .max_w(px(1560.))
            .mx_auto()
            .px(px(layout.inset))
            .pt(px(top))
            .pb_5()
            .flex()
            .flex_col()
            .gap(gap)
            .child(overview)
            .when(state.expanded, |page| match &profile.achievements {
                Section::Public(history) => page.child(self.history(history, palette, cx)),
                _ => page,
            })
            .when(layout.stacked, |page| {
                page.child(self.equipment(profile, &layout, palette))
            })
            .child(self.details(profile, &layout, palette, cx))
    }
}

#[cfg(test)]
mod tests {
    use super::Layout;

    #[test]
    fn layout_reserves_readable_widths_across_breakpoints() {
        for stage in 510..=2200 {
            let layout = Layout::new(stage as f32);
            let available = (stage as f32).min(1560.) - 2. * layout.inset;
            assert!(layout.jobs >= 455.);
            assert!(layout.gear >= 280. && layout.gear <= available);
            let mut used = layout.jobs;
            if !layout.compact {
                used += layout.photo + layout.gap;
            }
            if !layout.stacked {
                used += layout.gear + layout.gap;
            }
            assert!((available - used).abs() < 0.01);
        }
        assert!(Layout::new(510.).compact);
        assert!(Layout::new(850.).stacked);
        assert!(!Layout::new(1000.).stacked);
        assert!(Layout::new(1340.).roomy);
    }
}
