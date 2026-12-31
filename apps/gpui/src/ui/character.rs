use super::*;
use crate::lodestone::character::{self, Id, Identity, Profile, Query, Request, Service, Update};
use aethergate_core::Theme;

type Artwork = Arc<RenderImage>;

mod discovery;
mod profile;

#[derive(Default)]
pub(crate) struct CharacterView {
    service: Arc<Service>,
    directory: HashMap<Id, (Identity, Option<Artwork>)>,
    profile: Option<Box<Profile>>,
    images: HashMap<String, Artwork>,
    cached: bool,
    loading: Option<&'static str>,
    message: Option<&'static str>,
    task: Option<Task<()>>,
    form: Option<Discovery>,
    removing: bool,
    category: usize,
    expanded: bool,
    achievement_filter: Option<Id>,
}

struct Discovery {
    input: Entity<sign_in::Input>,
    world: Entity<sign_in::Input>,
    results: Option<Vec<Identity>>,
    preview: Option<Box<Profile>>,
}

impl CharacterView {
    fn reset(&mut self, cx: &mut Context<Launcher>) {
        self.task.take();
        self.profile = None;
        self.form = None;
        self.message = None;
        self.loading = None;
        self.removing = false;
        self.expanded = false;
        self.achievement_filter = None;
        self.category = 0;
        self.clear_images(cx);
    }

    fn clear_images(&mut self, cx: &mut Context<Launcher>) {
        for (_, image) in self.images.drain() {
            cx.drop_image(image, None);
        }
    }

    fn image(&self, url: &Option<String>) -> Option<Artwork> {
        self.images.get(url.as_ref()?).cloned()
    }

    fn receive(&mut self, update: Update<Artwork>, cx: &mut Context<Launcher>) {
        match update {
            Update::Profile(profile, cached) => {
                let person = &profile.character;
                let avatar = self.image(&person.avatar);
                self.directory.insert(person.id, (person.clone(), avatar));
                self.cached = cached;
                self.profile = Some(profile);
            }
            Update::Results(rows) => {
                if let Some(form) = &mut self.form {
                    form.results = Some(rows);
                }
            }
            Update::Preview(profile) => {
                if let Some(form) = &mut self.form {
                    form.preview = Some(profile);
                }
            }
            Update::Image(url, image) => {
                for (person, avatar) in self.directory.values_mut() {
                    if person.avatar.as_ref() == Some(&url) {
                        *avatar = image.clone();
                    }
                }
                if let Some(old) = self.images.remove(&url) {
                    cx.drop_image(old, None);
                }
                if let Some(image) = image {
                    self.images.insert(url, image);
                }
            }
            Update::Notice(message) => self.message = Some(message),
            Update::Stage(message) => self.loading = Some(message),
        }
    }
}

impl Launcher {
    pub(crate) fn load_character_directory(&self, cx: &mut Context<Self>) {
        if self.cfg.characters.saved.is_empty() {
            return;
        }
        let saved = self.cfg.characters.saved.clone();
        let service = self.characters.service.clone();
        let task = cx.background_spawn(async move {
            saved
                .into_iter()
                .filter_map(|id| {
                    let (person, image) = service.summary(id)?;
                    Some((id, (person, image.map(artwork::render_image))))
                })
                .collect::<Vec<_>>()
        });
        cx.spawn(async move |view, cx| {
            let directory = task.await;
            let _ = view.update(cx, |view, cx| {
                for (id, person) in directory {
                    if view.cfg.characters.saved.contains(&id)
                        && !(view.page == Page::Character
                            && view.cfg.characters.current() == Some(id))
                    {
                        view.characters.directory.entry(id).or_insert(person);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn character_request(&mut self, request: Request, cx: &mut Context<Self>) {
        let state = &mut self.characters;
        state.task.take();
        if matches!(request, Request::Find(_)) {
            state.clear_images(cx);
        }
        let target = match &request {
            Request::Open { id, .. } | Request::Find(Query::Preview(id)) => Some(*id),
            _ => None,
        };
        state.loading = Some(match request {
            Request::Find(Query::Search { .. }) => "Searching Lodestone…",
            Request::Open { refresh: true, .. } => "Refreshing profile…",
            _ => "Loading profile…",
        });
        state.message = None;
        let service = state.service.clone();
        let (tx, rx) = async_channel::bounded(16);
        let work = cx.background_spawn(async move {
            service.run_with_images(request, tx, artwork::render_image)
        });
        state.task = Some(cx.spawn(async move |view, cx| {
            while let Ok(update) = rx.recv().await {
                if view
                    .update(cx, |view, cx| {
                        view.characters.receive(update, cx);
                        cx.notify();
                    })
                    .is_err()
                {
                    return;
                }
            }
            let result = work.await;
            let _ = view.update(cx, |view, cx| {
                let state = &mut view.characters;
                state.loading = None;
                if let Err(error) = result {
                    if let Some(id) = target
                        && matches!(
                            error,
                            character::Failure::Missing | character::Failure::Private
                        )
                    {
                        state.directory.remove(&id);
                        state.profile = None;
                        state.clear_images(cx);
                    }
                    state.cached = true;
                    state.message = Some(error.message());
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    pub(crate) fn open_character(&mut self, cx: &mut Context<Self>) {
        if let Some(id) = self.cfg.characters.current() {
            if self.characters.loading.is_some() && self.characters.form.is_none() {
                return;
            }
            self.load_character(id, cx);
        } else {
            self.character_discovery(cx);
        }
    }

    fn select_character(&mut self, id: Id, cx: &mut Context<Self>) {
        let page = self.page;
        if self.cfg.characters.current() != Some(id) || self.settings.writing() {
            self.set_cfg_then(
                move |cfg| {
                    if cfg.characters.saved.contains(&id) {
                        cfg.characters.selected = Some(id);
                    }
                },
                None,
                move |view, cx| {
                    if view.cfg.characters.current() == Some(id) {
                        if view.page == page && page == Page::Home {
                            view.characters.reset(cx);
                            view.navigate(Page::Character, cx);
                        } else if view.page == Page::Character {
                            view.load_character(id, cx);
                        } else {
                            view.characters.reset(cx);
                        }
                    }
                },
                cx,
            );
        } else if page == Page::Home {
            self.navigate(Page::Character, cx);
        } else if self.characters.form.is_some() || self.characters.loading.is_none() {
            self.load_character(id, cx);
        }
    }

    fn load_character(&mut self, id: Id, cx: &mut Context<Self>) {
        self.characters.reset(cx);
        self.character_request(
            Request::Open {
                id,
                offline: self.offline,
                refresh: false,
            },
            cx,
        );
    }

    fn remove_character(&mut self, id: Id, cx: &mut Context<Self>) {
        self.set_cfg_then(
            move |cfg| cfg.characters.remove(id),
            None,
            move |view, cx| {
                view.characters.reset(cx);
                view.characters.directory.remove(&id);
                let service = view.characters.service.clone();
                cx.background_spawn(async move { service.forget(id) })
                    .detach();
                if view.page == Page::Character {
                    view.open_character(cx);
                }
            },
            cx,
        );
    }

    pub(super) fn character_key(
        &mut self,
        key: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if key == "escape" && self.characters.removing {
            self.characters.removing = false;
        } else if let Some(form) = &self.characters.form {
            if key == "enter"
                && (form.input.read(cx).focus.is_focused(window)
                    || form.world.read(cx).focus.is_focused(window))
            {
                self.search_characters(cx);
            } else if key == "escape" && self.cfg.characters.current().is_some() {
                self.open_character(cx);
                window.focus(&self.root_focus);
            } else {
                return false;
            }
        } else {
            return false;
        }
        cx.notify();
        true
    }

    pub(super) fn primary_preview(
        &self,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Option<Stateful<Div>> {
        if !self.cfg.characters.show_on_home || self.sign_in.is_some() {
            return None;
        }
        let id = self.cfg.characters.primary()?;
        let (person, image) = self.characters.directory.get(&id)?;
        Some(
            palette
                .control("primary-character")
                .max_w_full()
                .px_3()
                .py_2()
                .flex()
                .items_center()
                .gap_3()
                .rounded(px(5.))
                .bg(translucent(palette.canvas, 0.96))
                .border_color(rgb(palette.rule))
                .hover(|item| item.bg(rgb(palette.hover)))
                .child(avatar(image.clone(), 44., palette))
                .child(
                    div()
                        .min_w(px(0.))
                        .child(text(person.name.clone(), 15., palette.ink).truncate())
                        .child(
                            text(
                                format!("{}  ·  {}", job_label(person), person.world),
                                12.,
                                palette.muted,
                            )
                            .truncate(),
                        ),
                )
                .tooltip(hint(
                    self.cfg.theme,
                    "Primary character",
                    vec!["Saved Lodestone snapshot".into()],
                ))
                .on_click(cx.listener(move |view, _, _, cx| {
                    view.select_character(id, cx);
                })),
        )
    }

    fn character_sidebar(&self, width: f32, palette: &Palette, cx: &mut Context<Self>) -> Div {
        let inset = (width * 0.08).clamp(10., 30.).min((width - 229.) / 2.);
        let roomy = width >= 310.;
        let chars = &self.cfg.characters;
        let state = &self.characters;
        let mut list = div()
            .id("character-list")
            .flex_1()
            .min_h(px(0.))
            .overflow_y_scroll();
        for id in chars.saved.iter().copied() {
            let selected = chars.current() == Some(id) && state.form.is_none();
            let primary = chars.primary() == Some(id);
            let entry = state.directory.get(&id);
            let name = entry
                .map(|(person, _)| person.name.clone())
                .unwrap_or_else(|| format!("Lodestone #{id}"));
            let world = entry
                .map(|(person, _)| person.world.clone())
                .unwrap_or_else(|| "Not cached".into());
            list = list.child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .mb_1()
                    .px_1()
                    .rounded(px(6.))
                    .border_1()
                    .border_color(translucent(
                        palette.accent,
                        if selected { 0.78 } else { 0. },
                    ))
                    .when(selected, |row| row.bg(rgb(palette.selected)))
                    .hover(|row| row.bg(rgb(palette.hover)))
                    .child(
                        palette
                            .control(("choose-character", id.get() as usize))
                            .min_w(px(0.))
                            .flex_1()
                            .py_2()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(avatar(
                                entry.and_then(|(_, image)| image.clone()),
                                if roomy { 46. } else { 36. },
                                palette,
                            ))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.))
                                    .child(text(name, if roomy { 16. } else { 14. }, palette.ink))
                                    .child(text(
                                        world,
                                        if roomy { 14. } else { 12. },
                                        palette.muted,
                                    )),
                            )
                            .on_click(cx.listener(move |view, event, window, cx| {
                                if matches!(event, ClickEvent::Mouse(_)) {
                                    window.focus(&view.root_focus);
                                }
                                view.select_character(id, cx);
                            })),
                    )
                    .child(
                        palette
                            .control(("star-character", id.get() as usize))
                            .p_1()
                            .text_size(px(18.))
                            .text_color(if primary {
                                rgb(palette.accent)
                            } else {
                                translucent(palette.muted, 0.52)
                            })
                            .hover(|star| star.text_color(rgb(palette.focus)))
                            .child(if primary { "★" } else { "☆" })
                            .tooltip(hint(
                                self.cfg.theme,
                                if primary {
                                    "Primary character"
                                } else {
                                    "Set as primary"
                                },
                                vec![],
                            ))
                            .on_click(cx.listener(move |view, _, _, cx| {
                                view.set_cfg(move |cfg| cfg.characters.make_primary(id), cx)
                            })),
                    ),
            );
        }
        div()
            .flex_none()
            .h_full()
            .w(px(width))
            .px(px(inset))
            .py_4()
            .flex()
            .flex_col()
            .gap_3()
            .border_r_1()
            .border_color(translucent(palette.muted, 0.29))
            .when(self.layout_draft.is_some(), |sidebar| {
                sidebar
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .pl_1()
                            .child(img(self.emblem.clone()).size(px(25.)))
                            .child(serif("Aethergate", 20., palette.ink))
                            .when(self.offline, |row| {
                                row.child(text("Offline", 11., palette.muted).ml_auto())
                            }),
                    )
                    .child(self.navigation(
                        false,
                        ((width - 2. * inset) / 298.).clamp(0.87, 1.06),
                        palette,
                        cx,
                    ))
            })
            .child(
                div()
                    .mt_3()
                    .pl_1()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(text("Characters", 18., palette.ink))
                    .child(
                        palette
                            .button("add-character", "+")
                            .w(px(32.))
                            .px_0()
                            .rounded(px(5.))
                            .text_size(px(22.))
                            .tooltip(hint(self.cfg.theme, "Add character", vec![]))
                            .on_click(cx.listener(|view, _, window, cx| {
                                view.character_discovery(cx);
                                if let Some(form) = &view.characters.form {
                                    form.input.read(cx).focus.focus(window);
                                }
                            })),
                    ),
            )
            .child(list)
            .when(state.profile.is_some(), |bar| {
                bar.when_some(state.loading, |bar, message| {
                    bar.child(text(message, 12., palette.link))
                })
            })
            .when_some(
                chars.current().filter(|_| state.form.is_none()),
                |bar, id| {
                    if state.removing {
                        bar.child(text(
                            "Remove this saved profile and its local snapshot?",
                            13.,
                            palette.ink,
                        ))
                        .child(
                            div()
                                .flex()
                                .gap_2()
                                .child(
                                    palette
                                        .button("confirm-remove", "Remove")
                                        .text_color(rgb(palette.alert))
                                        .on_click(cx.listener(move |view, _, _, cx| {
                                            view.remove_character(id, cx)
                                        })),
                                )
                                .child(palette.button("cancel-remove", "Cancel").on_click(
                                    cx.listener(|view, _, _, cx| {
                                        view.characters.removing = false;
                                        cx.notify();
                                    }),
                                )),
                        )
                    } else {
                        bar.child(
                            palette
                                .control("remove-character")
                                .py_1()
                                .text_size(px(12.))
                                .text_color(rgb(palette.muted))
                                .hover(|item| item.text_color(rgb(palette.alert)))
                                .child("Remove selected character")
                                .on_click(cx.listener(|view, _, _, cx| {
                                    view.characters.removing = true;
                                    cx.notify();
                                })),
                        )
                    }
                },
            )
            .child(text(
                "The Lodestone   ·   © SQUARE ENIX",
                11.,
                palette.muted,
            ))
    }

    pub(super) fn character_page(
        &self,
        size: Size<f32>,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let Size { width, height } = size;
        let rail = (width * zoom::zoom() * 0.217).max(250.);
        let stage = width - rail;
        let state = &self.characters;
        let mut content = div()
            .relative()
            .w_full()
            .min_h(px(height))
            .flex()
            .flex_col();
        // The layout drafts have no artwork behind the whole page.
        let banner = self.backdrop.read(cx).expansion_image();
        if let Some(image) = banner.filter(|_| self.layout_draft.is_some()) {
            let opacity = if self.cfg.theme == Theme::Light {
                0.37
            } else {
                0.61
            };
            content = content.child(
                div()
                    .absolute()
                    .top_0()
                    .right_0()
                    .w(relative(0.71))
                    .h(px(305.))
                    .overflow_hidden()
                    .child(
                        img(image)
                            .absolute()
                            .inset_0()
                            .size_full()
                            .object_fit(ObjectFit::Cover)
                            .opacity(opacity),
                    )
                    .child(div().absolute().inset_0().bg(linear_gradient(
                        90.,
                        linear_color_stop(rgb(palette.canvas), 0.12),
                        linear_color_stop(translucent(palette.canvas, 0.), 0.93),
                    )))
                    .child(div().absolute().inset_0().bg(linear_gradient(
                        0.,
                        linear_color_stop(rgb(palette.canvas), 0.),
                        linear_color_stop(translucent(palette.canvas, 0.), 0.88),
                    ))),
            );
        }
        if self.alert {
            content = content.child(text(self.message.clone(), 13., palette.alert).p_3());
        }
        content = if let Some(form) = &state.form {
            content.child(self.discovery_page(form, stage, palette, cx))
        } else if let Some(profile) = &state.profile {
            content.child(self.profile_page(profile, stage, height, palette, cx))
        } else {
            content.child(
                div()
                    .m_auto()
                    .p_6()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .items_start()
                    .child(serif("Character profile", 32., palette.ink))
                    .child(text(
                        state
                            .message
                            .or(state.loading)
                            .unwrap_or("Select a saved character."),
                        15.,
                        palette.muted,
                    ))
                    .when_some(self.cfg.characters.current(), |block, id| {
                        block.child(self.profile_actions(id, palette, cx))
                    }),
            )
        };
        let key = match &state.form {
            Some(form) => (
                "character-search",
                form.preview
                    .as_ref()
                    .map_or(0, |preview| preview.character.id.get() as usize),
            ),
            None => (
                "character-stage",
                self.cfg
                    .characters
                    .current()
                    .map_or(0, |id| id.get() as usize),
            ),
        };
        div()
            .size_full()
            .flex()
            .overflow_hidden()
            .child(self.character_sidebar(rail, palette, cx))
            .child(
                div()
                    .id(key)
                    .min_w(px(0.))
                    .flex_1()
                    .h_full()
                    .overflow_y_scroll()
                    .child(content),
            )
    }

    fn profile_actions(&self, id: Id, palette: &Palette, cx: &mut Context<Self>) -> Div {
        let disabled = self.offline || self.characters.loading.is_some();
        div()
            .flex()
            .items_center()
            .gap_3()
            .child(palette.link(
                "lodestone-profile",
                "Lodestone ↗",
                character::profile_url(id),
            ))
            .child(
                palette
                    .button(
                        "refresh-profile",
                        if self.characters.loading.is_some() {
                            "Refreshing…"
                        } else {
                            "↻  Refresh"
                        },
                    )
                    .rounded(px(5.))
                    .when(disabled, |btn| btn.opacity(0.55).cursor_default())
                    .when(!disabled, |btn| {
                        btn.on_click(cx.listener(move |view, _, _, cx| {
                            if view.characters.loading.is_none() {
                                view.character_request(
                                    Request::Open {
                                        id,
                                        refresh: true,
                                        offline: view.offline,
                                    },
                                    cx,
                                );
                            }
                        }))
                    }),
            )
    }
}

fn job_label(person: &Identity) -> String {
    let name = person.job.as_deref().unwrap_or("Job unavailable");
    person
        .level
        .map_or_else(|| name.to_owned(), |level| format!("{name}  Lv. {level}"))
}

fn avatar(image: Option<Artwork>, size: f32, palette: &Palette) -> Div {
    div()
        .size(px(size))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .overflow_hidden()
        .rounded(px(4.))
        .border_1()
        .border_color(translucent(palette.muted, 0.32))
        .bg(rgb(palette.raised))
        .map(|view| match image {
            Some(image) => view.child(img(image).size_full().object_fit(ObjectFit::Cover)),
            None => view.child(text("—", 14., palette.muted)),
        })
}

#[derive(Clone)]
struct Hint {
    title: String,
    lines: Vec<String>,
    theme: Theme,
}

pub(super) fn hint(
    theme: Theme,
    title: impl Into<String>,
    lines: Vec<String>,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let hint = Hint {
        theme,
        title: title.into(),
        lines,
    };
    move |_, cx| cx.new(|_| hint.clone()).into()
}

impl Render for Hint {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::for_theme(self.theme);
        // Only a definite width leaves room for the second row of a long line.
        let long = |line: &String| line.chars().count() > 38;
        let wraps = long(&self.title) || self.lines.iter().any(long);
        palette
            .card()
            // A tooltip is drawn outside the window's root element.
            .font_family(fonts::chosen().sans.clone())
            .p_3()
            .gap_1()
            .max_w(px(340.))
            .when(wraps, |card| card.w(px(340.)))
            .rounded(px(5.))
            .child(text(self.title.clone(), 14., palette.link).font_weight(FontWeight::SEMIBOLD))
            .children(
                self.lines
                    .iter()
                    .map(|line| text(line.clone(), 13., palette.ink)),
            )
    }
}
