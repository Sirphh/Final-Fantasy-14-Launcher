use super::*;

impl Launcher {
    pub(super) fn character_discovery(&mut self, cx: &mut Context<Self>) {
        self.characters.reset(cx);
        let palette = Palette::for_theme(self.cfg.theme);
        let field =
            |cx: &mut Context<_>| cx.new(|cx| sign_in::Input::new(false, false, palette, cx));
        self.characters.form = Some(Discovery {
            input: field(cx),
            world: field(cx),
            results: None,
            preview: None,
        });
        cx.notify();
    }

    pub(super) fn search_characters(&mut self, cx: &mut Context<Self>) {
        if self.offline || self.characters.loading.is_some() {
            return;
        }
        let Some(form) = &mut self.characters.form else {
            return;
        };
        form.results = None;
        form.preview = None;
        let world = form.world.read(cx).value().trim();
        let world = self
            .worlds
            .regions
            .iter()
            .flat_map(|region| &region.centers)
            .flat_map(|center| &center.worlds)
            .find(|entry| entry.name.eq_ignore_ascii_case(world))
            .map_or(world, |entry| &entry.name);
        match Query::parse(form.input.read(cx).value(), world) {
            Ok(query) => self.character_request(Request::Find(query), cx),
            Err(error) => {
                self.characters.message = Some(error);
                cx.notify();
            }
        }
    }

    fn save_character(&mut self, cx: &mut Context<Self>) {
        let Some(profile) = self
            .characters
            .form
            .as_ref()
            .and_then(|form| form.preview.as_ref())
        else {
            return;
        };
        let id = profile.character.id;
        if self.cfg.characters.saved.contains(&id) {
            self.select_character(id, cx);
            return;
        }
        self.set_cfg_then(
            move |cfg| cfg.characters.add(id),
            None,
            move |view, cx| {
                // The user may have started a different search during the save.
                if let Some(form) = &mut view.characters.form
                    && form.preview.as_ref().is_some_and(|p| p.character.id == id)
                    && let Some(profile) = form.preview.take()
                {
                    view.characters.form = None;
                    view.characters
                        .receive(Update::Profile(profile.clone(), false), cx);
                    view.character_request(Request::Add(profile), cx);
                }
            },
            cx,
        );
    }

    pub(super) fn discovery_page(
        &self,
        form: &Discovery,
        stage: f32,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let compact = stage < 670.;
        let state = &self.characters;
        let busy = state.loading.is_some();
        let field = |label, input: &Entity<sign_in::Input>| {
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(text(label, 13., palette.muted))
                .child(input.clone())
        };
        let page = div()
            .relative()
            .w_full()
            .max_w(px(840.))
            .mx_auto()
            .p(px(if compact { 16. } else { 36. }))
            .pt(px(if compact { 28. } else { 74. }))
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(serif("Add a character", 32., palette.ink))
                    .when(self.cfg.characters.current().is_some(), |row| {
                        row.child(
                            palette
                                .button("close-search", "Cancel")
                                .on_click(cx.listener(|view, _, _, cx| view.open_character(cx))),
                        )
                    }),
            );
        if self.offline {
            return page.child(text("Discovery is offline. Select a saved character or restart without --offline to search Lodestone.", 15., palette.muted));
        }
        let mut page = page
            .child(
                palette
                    .card()
                    .rounded(px(6.))
                    .child(text(
                        "Find a public Lodestone profile. No sign-in required.",
                        15.,
                        palette.ink,
                    ))
                    .child(
                        div()
                            .flex()
                            .gap_3()
                            .when(compact, |row| row.flex_col())
                            .when(!compact, |row| row.items_end())
                            .child(
                                field("Character name, ID or profile URL", &form.input)
                                    .min_w(px(0.))
                                    .when(!compact, |field| field.flex_1()),
                            )
                            .child(
                                field("Home world (optional)", &form.world)
                                    .when(!compact, |field| field.w(px(172.))),
                            )
                            .child(
                                palette
                                    .primary("character-search", "Search")
                                    .px_5()
                                    .h(px(36.))
                                    .when(busy, |button| button.opacity(0.6).cursor_default())
                                    .on_click(
                                        cx.listener(|view, _, _, cx| view.search_characters(cx)),
                                    ),
                            ),
                    ),
            )
            .when_some(state.message, |page, message| {
                page.child(text(message, 14., palette.alert))
            })
            .when_some(state.loading, |page, message| {
                page.child(text(message, 14., palette.muted))
            });
        if let Some(profile) = &form.preview {
            let person = &profile.character;
            let saved = self.cfg.characters.saved.contains(&person.id);
            let photo = if let Some(image) = state.image(&profile.portrait) {
                div().child(
                    img(image)
                        .w(px(if compact { 124. } else { 170. }))
                        .h(px(if compact { 169. } else { 232. }))
                        .object_fit(ObjectFit::Contain),
                )
            } else {
                avatar(state.image(&person.avatar), 100., palette)
            };
            page = page.child(
                palette
                    .card()
                    .rounded(px(6.))
                    .flex_row()
                    .items_center()
                    .gap_5()
                    .child(photo.flex_none())
                    .child(
                        div()
                            .min_w(px(0.))
                            .flex_1()
                            .flex()
                            .flex_col()
                            .items_start()
                            .gap_2()
                            .child(serif(
                                person.name.clone(),
                                if compact { 24. } else { 30. },
                                palette.ink,
                            ))
                            .when_some(profile.title.clone(), |block, title| {
                                block.child(text(title, 15., palette.link))
                            })
                            .child(text(person.world.clone(), 14., palette.ink))
                            .child(text(job_label(person), 14., palette.muted))
                            .child(
                                palette
                                    .primary(
                                        "save-character",
                                        if saved {
                                            "View saved profile"
                                        } else {
                                            "Add character"
                                        },
                                    )
                                    .px_4()
                                    .mt_2()
                                    .h(px(38.))
                                    .on_click(
                                        cx.listener(|view, _, _, cx| view.save_character(cx)),
                                    ),
                            )
                            .child(palette.link(
                                "open-preview",
                                "Open on Lodestone ↗",
                                character::profile_url(person.id),
                            )),
                    ),
            );
        }
        if let Some(results) = &form.results {
            if results.is_empty() {
                return page.child(text(
                    "No characters found. Check the spelling or try another home world.",
                    14.,
                    palette.muted,
                ));
            }
            page = page
                .child(text(
                    "Select a match to preview · Up to 50 results",
                    13.,
                    palette.muted,
                ))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .children(results.iter().map(|person| {
                            let id = person.id;
                            palette
                                .control(("result", id.get() as usize))
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .justify_between()
                                .px_3()
                                .py_2()
                                .gap_2()
                                .bg(rgb(palette.surface))
                                .hover(|row| row.bg(rgb(palette.hover)))
                                .child(text(person.name.clone(), 15., palette.ink))
                                .child(text(format!("{}    ›", person.world), 13., palette.link))
                                .on_click(cx.listener(move |view, _, _, cx| {
                                    if view.characters.loading.is_none()
                                        && let Some(form) = &mut view.characters.form
                                    {
                                        form.preview = None;
                                        view.character_request(
                                            Request::Find(Query::Preview(id)),
                                            cx,
                                        );
                                    }
                                }))
                        })),
                );
        }
        page
    }
}
