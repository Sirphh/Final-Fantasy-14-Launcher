use super::*;
use crate::artwork::Bundled;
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
    height: f32,
    padding: f32,
    gap: f32,
    rail: f32,
    content: f32,
}

impl Layout {
    fn new(room: Size<f32>, zoom: f32) -> Self {
        // Proportions come from the window itself, so a smaller interface
        // shrinks them too. The page gets the room that frees up.
        let window = room.map(|edge| edge * zoom);
        let padding = (window.width * 0.016).clamp(12., 32.);
        let gap = (window.width * 0.02).clamp(14., 36.);
        let rail = (window.width * 0.23).clamp(254., 420.);
        let content = room.width - 2. * padding - gap - rail;
        Self {
            height: room.height,
            padding,
            gap,
            rail,
            content,
        }
    }
}

/// A band across the window that goes from one strength of a color to another.
fn shade(top: f32, bottom: f32, color: u32, from: f32, to: f32) -> Div {
    div()
        .absolute()
        .left_0()
        .right_0()
        .top(px(top))
        .h(px(bottom - top))
        .bg(linear_gradient(
            180.,
            linear_color_stop(translucent(color, from), 0.),
            linear_color_stop(translucent(color, to), 1.),
        ))
}

/// Home's geometry in interface pixels. The wide arrangement is measured from the
/// 1280 × 800 mockup, the tall one from 960 × 1080. docs/home-design.md lists
/// these values for the Qt frontend.
struct Frame {
    width: f32,
    height: f32,
    wide: bool,
    /// 1 at the mockup sizes. Larger windows enlarge the whole composition, and
    /// the interface size setting shrinks the result.
    scale: f32,
    /// Scale of the expansion title, which gives way first in short windows.
    title: f32,
    /// Bottom edge of the artwork, and where it starts to fade out.
    art: f32,
    fade: f32,
    news_rows: usize,
    tile_height: f32,
}

pub(super) const HEADER: f32 = 144.;
const PAD: f32 = 32.;
const LAUNCH_WIDTH: f32 = 300.;
/// Version picker, Play and the links beneath it in the tall arrangement.
const LAUNCH_HEIGHT: f32 = 187.;
const TITLE_HEIGHT: f32 = 231.;

pub(super) fn news_height(rows: usize) -> f32 {
    52. + 39. * rows as f32
}

pub(crate) fn is_wide(room: Size<f32>) -> bool {
    room.width >= 1000. && room.width >= room.height * 1.15
}

impl Frame {
    fn new(room: Size<f32>, zoom: f32, p: &Palette) -> Self {
        let Size { width, height } = room;
        let wide = is_wide(room);
        let (mock_width, mock_height) = if wide { (1280., 800.) } else { (960., 1080.) };
        let scale = (width / mock_width).min(height / mock_height);
        let scale = (scale * zoom).clamp(1., 1.5);
        // Everything below is in mockup pixels until it is scaled at the end.
        let body = height / scale - HEADER - PAD;
        let rows = |fits: &dyn Fn(f32) -> bool| {
            (2..=4)
                .rev()
                .find(|&rows| fits(news_height(rows)))
                .unwrap_or(2)
        };
        let (news_rows, tile_height, title, panels) = if wide {
            // The two tiles together stand 6 px taller than News.
            let news_rows = rows(&|news| body - news - 6. >= 155.);
            let panels = news_height(news_rows) + 6.;
            (
                news_rows,
                (panels - 14.) / 2.,
                ((body - panels - 16.) / TITLE_HEIGHT).clamp(0.6, 1.),
                panels,
            )
        } else {
            let free = body - 63.;
            let tile = (free - LAUNCH_HEIGHT - news_height(4)).clamp(80., 128.);
            let news_rows = rows(&|news| free - tile - news >= LAUNCH_HEIGHT);
            let panels = news_height(news_rows) + 16. + tile;
            (
                news_rows,
                tile,
                ((free + 16. - panels) / TITLE_HEIGHT).clamp(0.8, 1.),
                panels,
            )
        };
        let (fade, art) = if p.is_light() {
            // Dark text on a half-faded picture is hard to read. End the art
            // above the panels instead.
            let end = height - (PAD + panels + 8.) * scale;
            let blend = if wide { height * 0.1 } else { 24. * scale };
            (end - blend, end)
        } else if wide {
            (height * 0.5, height * 0.9)
        } else {
            (height * 0.45, height * 0.722)
        };
        Self {
            width,
            height,
            wide,
            scale,
            title: title * scale,
            art: art.round(),
            fade: fade.round(),
            news_rows,
            tile_height: tile_height * scale,
        }
    }

    /// Where the artwork starts to fade behind the other pages, and where it ends.
    /// `gap` is the space between the header and the page.
    fn page_fade(&self, gap: f32, p: &Palette) -> (f32, f32) {
        let header = HEADER * self.scale;
        if p.is_light() {
            // Dark text on a half-faded picture is hard to read, so be done with
            // it before the page starts. The Character page leaves 20 px.
            (header, header + gap.min(20.))
        } else {
            (header * 0.2, (self.height * 0.5).max(header * 2.2))
        }
    }
}

impl Launcher {
    pub(super) fn launcher_shell(
        &self,
        room: Size<f32>,
        client: bool,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        if self.page == Page::Home {
            return self.home_screen(room, client, p, cx);
        }
        let l = Layout::new(room, zoom::zoom());
        let f = Frame::new(room, zoom::zoom(), p);
        let header = HEADER * f.scale;
        let shell = div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .child(self.page_artwork(&f, l.gap, p))
            .child(self.masthead(f.width, f.scale, client, p, cx));
        if self.page == Page::Character {
            return shell.child(div().flex_1().min_h(px(0.)).child(self.character_page(
                size(room.width, room.height - header),
                p,
                cx,
            )));
        }
        let settings_locked =
            self.sign_in.is_some() && matches!(self.page, Page::Settings | Page::GameSettings);
        // Rows that stretch across a wide window are hard to follow.
        let (settings, split) = settings::fit(l.content);
        let limit = match self.page {
            Page::News => news::WIDTH,
            Page::Settings | Page::GameSettings => settings,
            Page::Manage => settings::COLUMN,
            _ => l.content,
        };
        let width = l.content.min(limit);
        let page = match self.page {
            Page::News => self.news_page(width, p, cx),
            Page::Patches => self.patch_page(p, cx),
            Page::Manage => self.manage_game(p, cx),
            Page::GameSettings => self.game_options(!split, p, cx),
            Page::Worlds => self.worlds_page(width, p, cx),
            Page::Settings => self.settings(width, p, cx),
            Page::Home | Page::Character => unreachable!(),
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
                                .when(width < l.content, |body| body.w(px(width)).mx_auto())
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
                                .child(self.launch_panel(l.rail, l.height, p, cx)),
                        ),
                ),
        )
    }

    fn home_screen(
        &self,
        room: Size<f32>,
        client: bool,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let f = Frame::new(room, zoom::zoom(), p);
        let s = f.scale;
        let title = self.home_title(f.title, p, cx).ml(px(12. * s));
        let news = self.headlines(f.news_rows, s, p, cx);
        let tiles = self.featured_tiles(f.tile_height, s, p);
        let launch = self
            .home_launch(s, f.wide, p, cx)
            .flex_none()
            .w(px(LAUNCH_WIDTH * s));
        let body = div()
            .relative()
            .min_h(px(f.height - HEADER * s))
            .px(px(PAD * s))
            .pb(px(PAD * s))
            .flex()
            .child(
                text("© SQUARE ENIX", 10. * s, p.muted)
                    .absolute()
                    .right(px(PAD * s))
                    .bottom(px((PAD * 0.5 - 8.) * s)),
            );
        let body = if f.wide {
            let content = f.width - (2. * PAD + LAUNCH_WIDTH + 20.) * s;
            body.gap(px(20. * s))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .flex_1()
                                .flex()
                                .flex_col()
                                .justify_center()
                                .pb(px(12. * s))
                                .child(title),
                        )
                        .child(
                            div()
                                .flex_none()
                                .flex()
                                .items_end()
                                .gap(px(16. * s))
                                .child(news.flex_1())
                                .child(
                                    div()
                                        .flex_none()
                                        .w(px((content * 0.3237).max(200. * s)))
                                        .flex()
                                        .flex_col()
                                        .gap(px(14. * s))
                                        .children(tiles),
                                ),
                        ),
                )
                .child(launch)
        } else {
            body.flex_col()
                .justify_end()
                .pt(px(16. * s))
                .child(
                    // Both columns stretch and end at the bottom by themselves.
                    // Taffy misjudges their height under `items_end`.
                    div()
                        .flex()
                        .justify_between()
                        .gap(px(20. * s))
                        .mb(px(31. * s))
                        .child(title.flex_shrink().min_w(px(0.)).justify_end())
                        .child(launch.mb(px(3. * s))),
                )
                .child(news.mb(px(16. * s)))
                .child(
                    div()
                        .flex()
                        .gap(px(12. * s))
                        .children(tiles.map(|tile| tile.flex_1())),
                )
        };
        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .font_family(self.home_fonts.sans)
            .child(self.home_artwork(&f, p))
            .child(self.masthead(f.width, s, client, p, cx))
            .child(
                div()
                    .id("home")
                    .flex_1()
                    .min_h(px(0.))
                    .overflow_y_scroll()
                    .child(body),
            )
    }

    /// The artwork, darkened behind the tabs and faded into the page below.
    fn home_artwork(&self, f: &Frame, p: &Palette) -> Div {
        let scene = p.scene();
        let hold = (f.height * 0.19).max((HEADER + 4.) * f.scale).round();
        self.scenery(f, f.art, p)
            .child(shade(0., hold, scene, 0.95, 0.78))
            .child(shade(
                hold,
                (hold + f.height * 0.15).round(),
                scene,
                0.78,
                0.,
            ))
            .child(shade(f.fade, f.art, p.canvas, 0., 1.))
    }

    /// The same artwork behind the top of another page, dark on the left behind
    /// the wordmarks and tabs, and gone before the page gets long.
    fn page_artwork(&self, f: &Frame, gap: f32, p: &Palette) -> Div {
        let scene = p.scene();
        let (fade, end) = f.page_fade(gap, p);
        // The tabs end 669 px into the mockup. Reach well past them, or a bright
        // picture swallows the last ones in a narrow window.
        let reach = (f.width * 0.8).max(1070. * f.scale);
        // The fade below also darkens the ground behind the tabs, except in Light.
        let dim = if p.is_light() { 0.45 } else { 0.3 };
        self.scenery(f, end, p)
            .child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left_0()
                    .w(px(reach))
                    .bg(linear_gradient(
                        90.,
                        linear_color_stop(translucent(scene, 0.9), 0.125),
                        linear_color_stop(translucent(scene, 0.), 1.),
                    )),
            )
            .child(div().absolute().inset_0().bg(translucent(scene, dim)))
            .child(shade(fade, end, p.canvas, 0., 1.))
    }

    /// The artwork down to `end`. The picture has the same place on every page, so
    /// it stays put when the player changes tabs.
    fn scenery(&self, f: &Frame, end: f32, p: &Palette) -> Div {
        div()
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .h(px(end))
            .overflow_hidden()
            .bg(rgb(p.scene()))
            .child(div().h(px(f.art)).child(self.backdrop.clone()))
    }

    fn home_title(&self, s: f32, p: &Palette, cx: &mut Context<Self>) -> Div {
        let scene = self.backdrop.read(cx);
        // Name the slide that is still being decoded instead of flashing
        // another title at startup.
        let selected = scene
            .selected()
            .or_else(|| (!scene.has_custom()).then(|| self.cfg.artwork.unwrap_or(p.artwork)));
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
        // Bright art needs a soft shadow under text. GPUI can't blur, so spread
        // faint copies around it.
        let shaded = |label: &'static str, size: f32, line: f32, color: u32| {
            let label = |color| {
                self.home_serif(label, size * s, color)
                    .line_height(px(line * s))
            };
            let shadow = [0., 1., 2., 3., 4., 5., 6., 7.].map(|step| {
                let (y, x) = (step * std::f32::consts::FRAC_PI_4).sin_cos();
                let reach = if step % 2. == 0. { 3. } else { 1.5 };
                label(p.scene())
                    .absolute()
                    .w_full()
                    .left(px(x * reach * s))
                    .top(px((y * reach + 1.) * s))
                    .opacity(0.13)
            });
            div()
                .relative()
                .children(shadow)
                .child(label(color).relative())
        };
        let heading = match selected {
            // The wordmark has transparent margins, so pull its neighbors in.
            Some(Dawntrail) => Bundled::DawntrailLogo
                .image(380. * s, 190. * s)
                .ml(px(-26. * s))
                .mt(px(-33.5 * s))
                .mb(px(-18.5 * s))
                .into_any_element(),
            Some(expansion) => {
                shaded(artwork::title(expansion), 46., 58., 0xffebc2).into_any_element()
            }
            None => Bundled::GameLogo
                .image(288. * s, 90. * s)
                .ml(px(-2. * s))
                .mb(px(8. * s))
                .into_any_element(),
        };
        let button = (44. * s).max(32.);
        div()
            .flex_none()
            .flex()
            .flex_col()
            .items_start()
            .child(heading)
            .child(shaded(description, 30., 40., 0xf3f5fb))
            .child(
                div()
                    .mt(px(9. * s))
                    .flex()
                    .items_center()
                    .gap(px(10. * s))
                    .child(
                        p.control("explore-expansion")
                            .h(px(button))
                            .px(px((24. * s).max(16.)))
                            .rounded(px(8. * s))
                            .flex()
                            .justify_center()
                            .items_center()
                            .bg(rgba(0x141723bb))
                            .border_color(rgba(0xe5cda4c7))
                            .hover(|s| s.bg(rgb(0x303349)))
                            .child(text("Learn More", (16. * s).max(13.), 0xfff5e2))
                            .on_click(move |_, _, cx| cx.open_url(url)),
                    )
                    .child(div().flex().items_center().children(
                        slides.into_iter().enumerate().map(|(i, slide)| {
                            p.control(("slide", i))
                                .size(px(20.))
                                .flex()
                                .items_center()
                                .justify_center()
                                .hover(|s| s.bg(rgba(0xffffff33)))
                                .child(
                                    p.dot(if i == active { 0xffffff } else { 0x878990 })
                                        .size(px(9.))
                                        .border_1()
                                        .border_color(translucent(p.scene(), 0.35)),
                                )
                                .tooltip(character::hint(
                                    self.cfg.theme,
                                    slide.map_or("Custom artwork", artwork::title),
                                    vec![],
                                ))
                                .on_click(cx.listener(move |s, _, _, cx| s.select_slide(slide, cx)))
                        }),
                    )),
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
                    palette
                        .toggle("Rotate every 30 seconds", self.cfg.rotate_artwork)
                        .on_click(cx.listener(|s, _, _, cx| {
                            s.set_cfg(|c| c.rotate_artwork = !c.rotate_artwork, cx)
                        })),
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
    use super::{Frame, HEADER, LAUNCH_HEIGHT, Layout, PAD, Palette, news_height};
    use crate::zoom::{DEFAULT, SMALLEST};
    use ffxiv_native_launcher::core::Theme;

    fn frame(width: f32, height: f32) -> Frame {
        frame_at(width, height, 1.)
    }

    fn frame_at(width: f32, height: f32, zoom: f32) -> Frame {
        let room = gpui::size(width, height).map(|edge| edge / zoom);
        Frame::new(room, zoom, Palette::for_theme(Theme::Dark))
    }

    #[test]
    fn home_matches_both_mockups_at_their_own_size() {
        let full = frame(1280., 800.);
        assert!(full.wide && full.scale == 1. && full.title == 1.);
        assert_eq!((full.art, full.fade), (720., 400.));
        assert_eq!((full.news_rows, full.tile_height), (4, 100.));

        let half = frame(960., 1080.);
        assert!(!half.wide && half.scale == 1. && half.title == 1.);
        assert_eq!((half.art, half.fade), (780., 486.));
        assert_eq!((half.news_rows, half.tile_height), (4, 128.));
    }

    #[test]
    fn home_fits_every_size_between_the_mockups_and_beyond() {
        for size in SMALLEST..=DEFAULT {
            for width in (960..=2560).step_by(20) {
                for height in (640..=1440).step_by(20) {
                    let f = frame_at(width as f32, height as f32, f32::from(size) / 100.);
                    let news = news_height(f.news_rows);
                    let tile = f.tile_height / f.scale;
                    // Everything between the header and the bottom margin.
                    let body = f.height / f.scale - HEADER - PAD;
                    let used = if f.wide {
                        assert!((2. * tile + 14. - news - 6.).abs() < 0.01);
                        news.max(2. * tile + 14.) + 231. * f.title / f.scale + 16.
                    } else {
                        16. + LAUNCH_HEIGHT + 31. + news + 16. + tile
                    };
                    assert!(
                        used <= body + 0.5,
                        "{width} × {height} at {size}%: {used} > {body}"
                    );
                    assert!(f.news_rows >= 2 && tile >= 80.);
                    assert!(f.art < f.height && f.fade < f.art);
                }
            }
        }
    }

    #[test]
    fn artwork_fades_out_before_its_picture_ends_on_the_other_pages() {
        for theme in [Theme::Dark, Theme::Light] {
            let p = Palette::for_theme(theme);
            for size in SMALLEST..=DEFAULT {
                let zoom = f32::from(size) / 100.;
                for width in (760..=3840).step_by(40) {
                    for height in (470..=2160).step_by(30) {
                        let room = gpui::size(width as f32, height as f32).map(|edge| edge / zoom);
                        let gap = Layout::new(room, zoom).gap;
                        let f = Frame::new(room, zoom, p);
                        let (fade, end) = f.page_fade(gap, p);
                        assert!(
                            fade < end && end > HEADER * f.scale && end <= f.art,
                            "{width} × {height} at {size}%: {fade} to {end} of {}",
                            f.art
                        );
                    }
                }
            }
        }
    }
}
