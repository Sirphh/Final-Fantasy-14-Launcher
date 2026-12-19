use ffxiv_native_launcher::core::Theme;

use super::*;

impl Launcher {
    pub(super) fn cinematic(
        &self,
        size: Size<Pixels>,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        if self.page == Page::Character {
            return self.character_page(size, palette, cx);
        }
        let width = f32::from(size.width);
        let panel_width = (width * 0.36).clamp(292., 760.);
        let stage_width = width - panel_width;
        div()
            .size_full()
            .relative()
            .flex()
            .overflow_hidden()
            .child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left(px(panel_width - 46.))
                    .right_0()
                    .child(self.backdrop.clone()),
            )
            .child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left(px(panel_width - 46.))
                    .w(px(180.))
                    .bg(linear_gradient(
                        90.,
                        linear_color_stop(translucent(palette.canvas, 0.94), 0.),
                        linear_color_stop(translucent(palette.canvas, 0.), 1.),
                    )),
            )
            .child(self.launch_panel(panel_width, size.height.into(), palette, cx))
            .child(self.artwork_stage(stage_width, palette, cx))
    }

    fn launch_panel(
        &self,
        width: f32,
        height: f32,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let logo = if self.cfg.theme == Theme::Light {
            ImageSource::from(self.light_game_logo.clone())
        } else {
            ImageSource::from(self.game_logo.clone())
        };
        let inset = (width * 0.07).clamp(18., 48.);
        let compact = height < 590.;
        let scale = if compact {
            1.08
        } else {
            (width / 385.).min(height / 590.).clamp(1.22, 1.6)
        };
        let content_width = (width - 2. * inset).min(640.);
        let mut logo_width = content_width.min(height * 0.55);
        if compact {
            let reserved = match self.steam_files() {
                Some(SteamFiles::OtherEdition) => 330.,
                Some(SteamFiles::Missing | SteamFiles::Unknown) => 290.,
                _ => 250.,
            };
            logo_width = logo_width.min((height - reserved).max(140.));
        }
        let inset = px(inset);
        let content = div()
            .w_full()
            .max_w(px(content_width))
            .mx_auto()
            .my_auto()
            .py(px(if compact { 8. } else { 12. }))
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(if compact { 6. } else { 10. * scale }))
            .child(
                img(logo)
                    .w(px(logo_width))
                    .h(px(logo_width * 0.3125))
                    .mx_auto()
                    .object_fit(ObjectFit::Contain),
            )
            .child(div().w_full().h(px(1.)).flex_none().bg(linear_gradient(
                90.,
                linear_color_stop(translucent(palette.accent, 0.65), 0.),
                linear_color_stop(translucent(palette.accent, 0.2), 1.),
            )))
            .child(self.launch_panel_body(scale, palette, cx));

        let footer_link = |id, label, url| {
            palette
                .link(id, label, url)
                .px_0()
                .text_size(px(10. * scale))
        };

        div()
            .w(px(width))
            .h_full()
            .flex_none()
            .flex()
            .flex_col()
            .bg(rgb(palette.canvas))
            .border_r_1()
            .border_color(rgb(palette.rule))
            .child(
                div()
                    .px(inset)
                    .pt(px(if compact { 12. } else { 22. }))
                    .pb(px(if compact { 4. } else { 8. }))
                    .flex_none()
                    .flex()
                    .flex_col()
                    .gap(px(if compact { 6. } else { 13. }))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(img(self.emblem.clone()).size(px(31.)))
                            .child(serif("Aethergate", 23., palette.ink))
                            .when(self.offline, |brand| {
                                brand.child(text("Offline", 11., palette.muted).ml_auto())
                            }),
                    )
                    .child(self.navigation(
                        false,
                        (content_width / 315.).clamp(0.9, scale),
                        palette,
                        cx,
                    )),
            )
            .child(
                div()
                    .id("launch-panel-scroll")
                    .flex_1()
                    .min_h(px(0.))
                    .flex()
                    .flex_col()
                    .overflow_y_scroll()
                    .child(content),
            )
            .child(
                div()
                    .px(inset)
                    .pt(px(if compact { 4. } else { 8. }))
                    .pb(px(if compact { 8. } else { 19. }))
                    .flex_none()
                    .flex()
                    .flex_col()
                    .gap(px(if compact { 4. } else { 8. }))
                    .child(palette.line())
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_x_2()
                            .child(footer_link("guide", "Play Guide ↗", GUIDE))
                            .child(footer_link("community", "Community ↗", COMMUNITY))
                            .child(footer_link("store", "Store ↗", STORE)),
                    )
                    .child(text(
                        "Unofficial FINAL FANTASY XIV launcher",
                        10.,
                        palette.muted,
                    )),
            )
    }

    fn launch_panel_body(&self, scale: f32, palette: &Palette, cx: &mut Context<Self>) -> Div {
        let body = div().flex().flex_col().gap(px(6. * scale));
        let body = match self.sign_in.as_ref() {
            Some(session) => match session.prompt.as_ref() {
                Some(prompt) => body.child(self.sign_in_prompt(prompt, true, palette, cx)),
                None => body.child(self.launch_status(palette, cx)),
            }
            .children(
                self.cancel_button(palette, cx)
                    .map(|button| button.min_h(px(34. * scale)).text_size(px(13. * scale))),
            ),
            None => body
                .child(self.edition_picker(scale, palette, cx))
                .child(self.launch_status(palette, cx))
                .child(self.play_button(scale, palette, cx)),
        };
        body.when(self.alert, |body| {
            body.child(self.launch_error(true, palette, cx))
        })
    }

    fn artwork_stage(&self, width: f32, palette: &Palette, cx: &mut Context<Self>) -> Div {
        let padding = if width < 590. { 16. } else { 26. };
        let overlay_width = (width * 0.76).max(460.).min(width - 2. * padding).min(680.);
        let content_width = overlay_width - 24.;
        let panel_color = translucent(
            palette.canvas,
            if self.cfg.theme == Theme::OledBlack {
                1.
            } else {
                0.94
            },
        );
        let overlay = match self.page {
            Page::Home if self.news_open => Some((
                "stage-news",
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(self.news(NewsLayout::Cards { wide: false }, palette, cx))
                    .when(!self.promotions.features.is_empty(), |drawer| {
                        drawer.child(self.hero(208., palette, cx))
                    })
                    .child(self.installation(palette, cx))
                    .child(self.worlds_summary(palette, cx)),
            )),
            Page::Worlds => Some(("stage-worlds", self.worlds_page(content_width, palette, cx))),
            Page::Settings => Some((
                "stage-settings",
                self.settings(content_width, true, palette, cx),
            )),
            Page::Home | Page::Character => None,
        };
        div()
            .relative()
            .h_full()
            .min_w(px(0.))
            .flex_1()
            .when_some(overlay, |stage, (id, overlay)| {
                stage.child(
                    div()
                        .id(id)
                        .absolute()
                        .top(px(padding))
                        .bottom(px(84.))
                        .left(px(padding))
                        .w(px(overlay_width))
                        .overflow_y_scroll()
                        .when(self.page == Page::Worlds, |page| {
                            page.track_scroll(&self.world_scroll)
                        })
                        .p_3()
                        .bg(panel_color)
                        .border_1()
                        .border_color(rgb(palette.rule))
                        .child(overlay),
                )
            })
            .when(self.page == Page::Home, |stage| {
                let headline = self.stories.first().filter(|_| !self.news_open);
                stage
                    .when(!self.news_open, |stage| {
                        stage.child(
                            div()
                                .absolute()
                                .top_5()
                                .left_5()
                                .max_w(px(width - 40.))
                                .flex()
                                .flex_col()
                                .items_start()
                                .gap_2()
                                .children(self.primary_preview(palette, cx))
                                .children(self.world_badge(palette, cx)),
                        )
                    })
                    .child(
                        palette
                            .control("news-drawer")
                            .absolute()
                            .left(px(padding))
                            .bottom_5()
                            .max_w(px((width - padding - 226.).clamp(190., 447.)))
                            .min_w(px(173.))
                            .p_3()
                            .flex()
                            .items_center()
                            .gap_3()
                            .bg(panel_color)
                            .border_color(rgb(palette.rule))
                            .hover(|s| s.bg(rgb(palette.hover)))
                            .child(
                                div()
                                    .min_w(px(0.))
                                    .flex()
                                    .flex_col()
                                    .gap_1()
                                    .child(text(
                                        if self.news_open {
                                            "Close news & updates"
                                        } else {
                                            "News & updates"
                                        },
                                        13.,
                                        palette.ink,
                                    ))
                                    .when_some(headline, |label, story| {
                                        label.child(
                                            text(story.title.clone(), 11., palette.muted)
                                                .truncate(),
                                        )
                                    }),
                            )
                            .child(
                                text(if self.news_open { "↓" } else { "↑" }, 14., palette.accent)
                                    .ml_auto()
                                    .flex_none(),
                            )
                            .on_click(cx.listener(|s, _, _, cx| {
                                s.news_open = !s.news_open;
                                cx.notify();
                            })),
                    )
            })
    }

    pub(super) fn artwork_options(
        &self,
        columns: u16,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let custom = self.cfg.custom_artwork.is_some();
        let options = std::iter::once(None).chain(artwork::EXPANSIONS.map(Some));
        palette
            .card()
            .child(serif("Home artwork", 22., palette.ink))
            .child(
                div()
                    .grid()
                    .grid_cols(columns)
                    .gap_2()
                    .children(options.map(|expansion| {
                        palette
                            .pair(
                                expansion.map_or("Theme default", artwork::title),
                                self.cfg.artwork == expansion,
                            )
                            .on_click(cx.listener(move |s, _, _, cx| {
                                s.set_cfg(|c| c.artwork = expansion, cx)
                            }))
                    })),
            )
            .when(!custom, |card| {
                card.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(text("Rotate every 30 seconds", 13., palette.muted))
                        .child(
                            palette
                                .button(
                                    "rotate-artwork",
                                    if self.cfg.rotate_artwork {
                                        "Rotation on"
                                    } else {
                                        "Rotation off"
                                    },
                                )
                                .on_click(cx.listener(|s, _, _, cx| {
                                    s.set_cfg(|c| c.rotate_artwork = !c.rotate_artwork, cx)
                                })),
                        ),
                )
            })
            .child(palette.line())
            .child(self.field_row(
                Field::Artwork,
                "Custom artwork",
                "Choose a local PNG or JPEG",
                palette,
                cx,
            ))
            .when(custom, |card| {
                card.child(text(
                    "Custom artwork overrides the built-in selection and pauses rotation.",
                    13.,
                    palette.muted,
                ))
            })
            .when_some(self.backdrop.read(cx).custom_error(), |card, err| {
                card.child(text(
                    format!("Showing built-in artwork. {err}"),
                    13.,
                    palette.alert,
                ))
            })
    }
}
