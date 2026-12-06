use super::*;

impl Launcher {
    pub(super) fn cinematic(
        &self,
        size: Size<Pixels>,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let width = f32::from(size.width);
        let panel_width = (width * 0.32).max(254.);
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
                        linear_color_stop(rgba(0x090d17ef), 0.),
                        linear_color_stop(rgba(0x090d1700), 1.),
                    )),
            )
            .child(self.launch_panel(panel_width, size.height.into(), cx))
            .child(self.artwork_stage(stage_width, palette, cx))
    }

    fn launch_panel(&self, width: f32, height: f32, cx: &mut Context<Self>) -> Div {
        let palette = &DARK;
        let inset = px((width * 0.085).clamp(19., 46.));
        let compact = height < 590.;
        let logo_width =
            (width.min(366.) - 2. * f32::from(inset)).min(if compact && self.sign_in.is_some() {
                184.
            } else {
                366.
            });
        let content = div()
            .w_full()
            .max_w(px(366.))
            .mx_auto()
            .px(inset)
            .pt(px(12. + (height - 550.).max(0.) * 0.21))
            .pb_4()
            .flex()
            .flex_col()
            .gap(px(if compact { 12. } else { 23. }))
            .child(
                img(self.game_logo.clone())
                    .w(px(logo_width))
                    .h(px(logo_width * 0.3125))
                    .mx_auto()
                    .object_fit(ObjectFit::Contain),
            )
            .child(div().w_full().h(px(1.)).flex_none().bg(linear_gradient(
                90.,
                linear_color_stop(rgb(0x8e7450), 0.),
                linear_color_stop(rgba(0x8e745035), 1.),
            )))
            .child(self.launch_panel_body(palette, cx));

        div()
            .w(px(width))
            .h_full()
            .flex_none()
            .flex()
            .flex_col()
            .bg(rgba(0x0a101bee))
            .border_r_1()
            .border_color(rgba(0xc1a67955))
            .child(
                div()
                    .px(inset)
                    .pt(px(if compact { 12. } else { 22. }))
                    .pb_2()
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
                    .child(self.navigation(false, palette, cx)),
            )
            .child(
                div()
                    .id("launch-panel-scroll")
                    .flex_1()
                    .min_h(px(0.))
                    .overflow_y_scroll()
                    .child(content),
            )
            .child(
                div()
                    .px(inset)
                    .pt_2()
                    .pb(px(if compact { 12. } else { 19. }))
                    .flex_none()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(palette.line())
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_2()
                            .child(
                                palette
                                    .link(
                                        "guide",
                                        if compact {
                                            "Guide ↗"
                                        } else {
                                            "Play Guide ↗"
                                        },
                                        GUIDE,
                                    )
                                    .px_0()
                                    .text_size(px(11.)),
                            )
                            .child(
                                palette
                                    .link("community", "Community ↗", COMMUNITY)
                                    .px_0()
                                    .text_size(px(11.)),
                            )
                            .child(
                                palette
                                    .link("store", "Store ↗", STORE)
                                    .px_0()
                                    .text_size(px(11.)),
                            ),
                    )
                    .child(text(
                        "Unofficial FINAL FANTASY XIV launcher",
                        10.,
                        palette.muted,
                    )),
            )
    }

    fn launch_panel_body(&self, palette: &Palette, cx: &mut Context<Self>) -> Div {
        let body = div().flex().flex_col().gap_3();
        let body = match self.sign_in.as_ref() {
            Some(session) => match session.prompt.as_ref() {
                Some(prompt) => body.child(self.sign_in_prompt(prompt, true, palette, cx)),
                None => body.child(self.launch_status(palette)),
            }
            .children(self.cancel_button(palette, cx)),
            None => body
                .child(self.edition_picker(palette, cx))
                .child(self.launch_status(palette))
                .child(self.play_button(palette, cx)),
        };
        body.when(self.alert, |body| {
            body.child(self.launch_error(true, palette, cx))
        })
    }

    fn artwork_stage(&self, width: f32, palette: &Palette, cx: &mut Context<Self>) -> Div {
        let padding = if width < 590. { 16. } else { 26. };
        let overlay_width = (width * 0.76).max(460.).min(width - 2. * padding).min(680.);
        let content_width = overlay_width - 24.;
        let overlay = match self.page {
            Page::Home if self.news_open => Some((
                "stage-news",
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(self.news(NewsLayout::Cards { wide: false }, palette, cx))
                    .when(!self.promotions.features.is_empty(), |drawer| {
                        drawer.child(self.hero(208., cx))
                    })
                    .child(self.installation(palette, cx))
                    .child(self.worlds_summary(palette, cx)),
            )),
            Page::Worlds => Some(("stage-worlds", self.worlds_page(content_width, palette, cx))),
            Page::Settings => Some(("stage-settings", self.settings(true, palette, cx))),
            Page::Home => None,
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
                        .p_3()
                        .bg(rgba(match self.cfg.theme {
                            Theme::Dark => 0x0a101be8,
                            Theme::Light => 0xf0efe9f2,
                        }))
                        .border_1()
                        .border_color(rgb(palette.rule))
                        .child(overlay),
                )
            })
            .when(self.page == Page::Home, |stage| {
                let headline = self.stories.first().filter(|_| !self.news_open);
                stage.child(
                    DARK.control("news-drawer")
                        .absolute()
                        .left(px(padding))
                        .bottom_5()
                        .max_w(px((width - padding - 226.).clamp(190., 447.)))
                        .min_w(px(173.))
                        .p_3()
                        .flex()
                        .items_center()
                        .gap_3()
                        .bg(rgba(0x0a101be8))
                        .border_color(rgba(0xc1a6798a))
                        .hover(|s| s.bg(rgb(DARK.hover)))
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
                                    DARK.ink,
                                ))
                                .when_some(headline, |label, story| {
                                    label.child(
                                        text(story.title.clone(), 11., DARK.muted).truncate(),
                                    )
                                }),
                        )
                        .child(
                            text(if self.news_open { "↓" } else { "↑" }, 14., DARK.gold)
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

    pub(super) fn artwork_options(&self, palette: &Palette, cx: &mut Context<Self>) -> Div {
        palette
            .card()
            .child(serif("Expansion artwork", 22., palette.ink))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_1()
                    .children(artwork::EXPANSIONS.into_iter().map(|expansion| {
                        palette
                            .pair(artwork::title(expansion), self.cfg.artwork == expansion)
                            .on_click(cx.listener(move |s, _, _, cx| {
                                s.set_cfg(|c| c.artwork = expansion, cx)
                            }))
                    })),
            )
            .child(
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
    }
}
