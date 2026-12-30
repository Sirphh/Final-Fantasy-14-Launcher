use super::header::icon;
use super::*;
use ffxiv_native_launcher::core::ExpansionArtwork::{self, *};

/// The mockups' typefaces, or those of the other tabs where they aren't installed.
pub(crate) struct HomeFonts {
    pub sans: &'static str,
    pub serif: &'static str,
}

impl HomeFonts {
    pub fn new(cx: &App) -> Self {
        let installed = cx.text_system().all_font_names();
        let pick = |wanted: &'static str, fallback: &'static str| {
            if installed.iter().any(|name| name == wanted) {
                wanted
            } else {
                fallback
            }
        };
        Self {
            sans: pick("Roboto", SANS),
            serif: pick("Noto Serif", SERIF),
        }
    }
}

// GPUI masks overflow to a rectangle even on a rounded parent. Cover
// the four corners of edge-to-edge imagery without resizing the texture.
pub(super) fn media_frame(p: &Palette) -> Div {
    let background = p.canvas;
    let r = px(9.);
    div()
        .absolute()
        .inset_0()
        .child(
            canvas(
                |_, _, _| (),
                move |bounds, _, window, _| {
                    let mut path = PathBuilder::fill();
                    for (x, dx) in [(bounds.left(), r), (bounds.right(), -r)] {
                        for (y, dy) in [(bounds.top(), r), (bounds.bottom(), -r)] {
                            path.move_to(point(x, y));
                            path.line_to(point(x + dx, y));
                            path.cubic_bezier_to(
                                point(x, y + dy),
                                point(x + dx * 0.448, y),
                                point(x, y + dy * 0.448),
                            );
                            path.close();
                        }
                    }
                    if let Ok(corners) = path.build() {
                        window.paint_path(corners, rgb(background));
                    }
                },
            )
            .size_full(),
        )
        .child(
            div()
                .absolute()
                .inset_0()
                .rounded(r)
                .border_1()
                .border_color(translucent(p.muted, 0.24)),
        )
}

struct Layout {
    width: f32,
    height: f32,
    header: f32,
    padding: f32,
    gap: f32,
    rail: f32,
    content: f32,
}

impl Layout {
    fn new(width: f32, height: f32) -> Self {
        let padding = (width * 0.016).clamp(12., 32.);
        let gap = (width * 0.02).clamp(14., 36.);
        let rail = (width * 0.23).clamp(254., 420.);
        let content = width - 2. * padding - gap - rail;
        let header = (height * 0.21).min(width * 0.123).clamp(92., 218.);
        Self {
            width,
            height,
            header,
            padding,
            gap,
            rail,
            content,
        }
    }

    fn sections(&self) -> (f32, f32, f32) {
        let tile_height = if self.content < 690. {
            (self.content * 0.18).max(88.)
        } else {
            0.
        };
        let gap = self.gap * 0.75;
        let available = self.height
            - self.header
            - 2. * self.gap
            - gap
            - tile_height
            - if tile_height > 0. { gap } else { 0. };
        let banner = (available * 0.58)
            .min(self.content * 0.41)
            .min(available - 185.)
            .clamp(170., 486.);
        let lower = (available - banner).clamp(185., 314.);
        (banner, lower, tile_height)
    }
}

impl Launcher {
    pub(super) fn launcher_shell(
        &self,
        viewport: Size<Pixels>,
        client: bool,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let l = Layout::new(viewport.width.into(), viewport.height.into());
        let header = if self.page == Page::Home {
            l.header
        } else {
            l.header.min(116.)
        };
        let shell = div()
            .size_full()
            .flex()
            .flex_col()
            .child(self.masthead(l.width, header, client, p, cx));
        if self.page == Page::Character {
            return shell.child(div().flex_1().min_h(px(0.)).child(self.character_page(
                size(viewport.width, viewport.height - px(header)),
                p,
                cx,
            )));
        }
        let settings_locked =
            self.sign_in.is_some() && matches!(self.page, Page::Settings | Page::GameSettings);
        let page = match self.page {
            Page::Home => self.front_page(&l, p, cx),
            Page::News => self.news_page(l.content, p, cx),
            Page::Patches => self.patch_page(p, cx),
            Page::Manage => self.manage_game(p, cx),
            Page::GameSettings => self.game_options(l.content < 870., p, cx),
            Page::Worlds => self.worlds_page(l.content, p, cx),
            Page::Settings => self.settings(l.content, l.content < 870., p, cx),
            Page::Character => unreachable!(),
        };
        shell.child(
            div()
                .flex_1()
                .min_h(px(0.))
                .flex()
                .px(px(l.padding))
                .gap(px(l.gap))
                .child(
                    div()
                        .id(("page", self.page as usize))
                        .flex_1()
                        .min_w(px(0.))
                        .overflow_y_scroll()
                        .when(self.page == Page::Worlds, |body| {
                            body.track_scroll(&self.world_scroll)
                        })
                        .child(
                            div()
                                .py(px(l.gap))
                                .when(settings_locked, |body| {
                                    body.child(
                                        text(
                                            "Preferences are read-only during integrated sign-in.",
                                            14.,
                                            p.caution,
                                        )
                                        .mb_3(),
                                    )
                                })
                                .child(page),
                        ),
                )
                .child(
                    div()
                        .id("launch-scroll")
                        .w(px(l.rail))
                        .flex_none()
                        .overflow_y_scroll()
                        .child(
                            div()
                                .py(px(l.gap))
                                .flex()
                                .flex_col()
                                .gap_3()
                                .child(self.launch_panel(l.rail, l.height, p, cx))
                                .when(self.page == Page::Home, |rail| {
                                    rail.children(self.primary_preview(p, cx))
                                        .children(self.world_badge(p, cx))
                                }),
                        ),
                ),
        )
    }

    fn front_page(&self, l: &Layout, p: &Palette, cx: &mut Context<Self>) -> Div {
        let (banner, lower, tile_height) = l.sections();
        let stack = tile_height > 0.;
        let gap = l.gap * 0.75;
        let tiles = div()
            .flex()
            .gap(px(gap * 0.7))
            .when(!stack, |row| row.flex_col().w(relative(0.40)).flex_none())
            .when(stack, |row| row.h(px(tile_height)))
            .children(self.featured_tiles((l.content / 920.).clamp(0.8, 1.2), p));
        div()
            .flex()
            .flex_col()
            .gap(px(gap))
            .child(self.banner(l.content, banner, p, cx))
            .child(
                div()
                    .flex()
                    .gap(px(if stack { gap } else { l.gap }))
                    .when(stack, |row| row.flex_col())
                    .child(
                        self.headlines(lower, (l.width / 1280.).clamp(1., 1.24), p, cx)
                            .when(!stack, |news| news.flex_1()),
                    )
                    .child(tiles),
            )
    }

    fn banner(&self, width: f32, height: f32, p: &Palette, cx: &mut Context<Self>) -> Div {
        let scene = self.backdrop.read(cx);
        let selected = scene.selected();
        let slides: Vec<_> = scene
            .has_custom()
            .then_some(None)
            .into_iter()
            .chain([Dawntrail, Endwalker, Shadowbringers].map(Some))
            .collect();
        let active = slides.iter().position(|s| *s == selected).unwrap_or(0);
        let (description, url) = match selected {
            Some(Dawntrail) => (
                "Journey to Tural",
                "https://na.finalfantasyxiv.com/dawntrail/",
            ),
            Some(Endwalker) => (
                "Beyond the Final Days",
                "https://na.finalfantasyxiv.com/endwalker/",
            ),
            Some(Shadowbringers) => (
                "Become the Warrior of Darkness",
                "https://na.finalfantasyxiv.com/shadowbringers/",
            ),
            None => ("Explore Eorzea", GUIDE),
        };
        let compact = height < 235. || width < 640.;
        let button = if compact {
            29.
        } else {
            (width / 23.).clamp(38., 50.)
        };
        let art_width = (width * 0.55).min((height - button - 70.) / 0.385);
        let foreground = match selected {
            Some(Dawntrail) => img(self.artwork.dawntrail_logo.clone())
                .w(px(art_width))
                .h(px(art_width * 0.5))
                .object_fit(ObjectFit::Contain)
                .mt(px(-art_width * 0.07))
                .mb(px(-art_width * 0.075))
                .into_any_element(),
            Some(expansion) => serif(
                artwork::title(expansion),
                (width * 0.05).clamp(22., 62.).min(height * 0.22),
                0xffebc2,
            )
            .into_any_element(),
            None => img(self.game_logo.clone())
                .w(px(art_width * 0.67))
                .h(px(art_width * 0.21))
                .object_fit(ObjectFit::Contain)
                .into_any_element(),
        };
        let mut hero = div()
            .relative()
            .flex_none()
            .h(px(height))
            .overflow_hidden()
            .rounded(px(10.))
            .bg(rgb(0x0a1020))
            .child(div().absolute().inset_0().child(self.backdrop.clone()))
            .child(div().absolute().inset_0().bg(linear_gradient(
                90.,
                linear_color_stop(
                    rgba(0x090c17e8),
                    if matches!(selected, Some(Endwalker | Shadowbringers)) {
                        0.36
                    } else {
                        0.03
                    },
                ),
                linear_color_stop(rgba(0x0b0d1900), 0.71),
            )))
            .child(div().absolute().inset_0().bg(linear_gradient(
                0.,
                linear_color_stop(rgba(0x070a16a1), 0.),
                linear_color_stop(rgba(0x070a1600), 0.35),
            )))
            .child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left_0()
                    .w(relative(0.60))
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .pb(px(if compact { 12. } else { 28. }))
                    .child(foreground)
                    .child(
                        serif(
                            description,
                            (width * 0.027).clamp(15., 34.).min(height * 0.12),
                            0xfff8ea,
                        )
                        .text_center(),
                    )
                    .child(
                        p.control("explore-expansion")
                            .mt(px(if compact { 6. } else { 14. }))
                            .w(px(button * 3.8))
                            .h(px(button))
                            .rounded(px(9.))
                            .flex()
                            .justify_center()
                            .items_center()
                            .bg(rgba(0x141723bb))
                            .border_color(rgb(0xe5cda4))
                            .hover(|s| s.bg(rgb(0x303349)))
                            .child(text("Learn More", (button * 0.4).max(13.), 0xfff5e2))
                            .on_click(move |_, _, cx| cx.open_url(url)),
                    ),
            )
            .when(selected.is_some(), |b| {
                b.child(
                    text("© SQUARE ENIX", 10., 0xeeeeee)
                        .absolute()
                        .right_3()
                        .bottom_2(),
                )
            });
        for (next, slide) in [
            (false, slides[(active + slides.len() - 1) % slides.len()]),
            (true, slides[(active + 1) % slides.len()]),
        ] {
            let size = if compact { 28. } else { 36. };
            let name = if next {
                "Next feature"
            } else {
                "Previous feature"
            };
            hero = hero.child(
                p.control(name)
                    .absolute()
                    .top(px((height - size) * 0.5))
                    .when(next, |b| b.right_2())
                    .when(!next, |b| b.left_2())
                    .size(px(size))
                    .rounded(px(9.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(rgba(0x090d18ac))
                    .hover(|s| s.bg(rgba(0x090d18ef)))
                    .child(icon(
                        if next {
                            "M8 4l8 8-8 8"
                        } else {
                            "M16 4l-8 8 8 8"
                        },
                        20.,
                        0xf5f5ff,
                    ))
                    .tooltip(character::hint(self.cfg.theme, name, vec![]))
                    .on_click(cx.listener(move |s, _, _, cx| s.select_slide(slide, cx))),
            );
        }
        hero.child(media_frame(p)).child(
            div()
                .absolute()
                .bottom(px(5.))
                .left_0()
                .right_0()
                .flex()
                .justify_center()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .rounded(px(9.))
                        .px_1()
                        .bg(rgba(0x060a157f))
                        .children(slides.into_iter().enumerate().map(|(i, slide)| {
                            p.control(("slide", i))
                                .size(px(20.))
                                .flex()
                                .items_center()
                                .justify_center()
                                .hover(|s| s.bg(rgba(0xffffff33)))
                                .child(p.dot(if i == active { 0xffffff } else { 0x878990 }))
                                .tooltip(character::hint(
                                    self.cfg.theme,
                                    slide.map_or("Custom artwork", artwork::title),
                                    vec![],
                                ))
                                .on_click(cx.listener(move |s, _, _, cx| s.select_slide(slide, cx)))
                        })),
                ),
        )
    }

    /// Display type on Home, which has its own faces.
    pub(super) fn home_serif(&self, s: impl Into<SharedString>, size: f32, color: u32) -> Div {
        text(s, size, color).font_family(self.home_fonts.serif)
    }

    fn select_slide(&mut self, slide: Option<ExpansionArtwork>, cx: &mut Context<Self>) {
        self.backdrop
            .update(cx, |scene, cx| scene.select(slide, cx));
    }
}

impl Launcher {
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

#[cfg(test)]
mod tests {
    use super::Layout;

    #[test]
    fn home_preserves_play_space_and_fits_standard_desktops() {
        for (width, height) in [
            (760., 470.),
            (960., 640.),
            (1024., 600.),
            (1280., 800.),
            (1672., 941.),
            (1920., 1080.),
        ] {
            let l = Layout::new(width, height);
            let (banner, news, tiles) = l.sections();
            assert!(l.rail >= 254. && l.content >= 460.);
            assert!(banner >= 170. && news >= 185.);
            if width >= 1024. {
                assert_eq!(tiles, 0.);
                assert!((0.72..=0.78).contains(&(l.content / (l.content + l.rail))));
                assert!(l.header + 2.75 * l.gap + banner + news <= height + 1.);
            } else {
                assert!(tiles >= 88.);
            }
        }
    }
}
