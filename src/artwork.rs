use std::{
    collections::HashMap,
    io::BufReader,
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};

use ffxiv_native_launcher::core::{ExpansionArtwork, LauncherConfig, Theme};
use gpui::{prelude::*, *};

use crate::{
    lodestone::Feature,
    theme::{Palette, translucent},
    zoom::{px, room},
};

const ROTATION_INTERVAL: Duration = Duration::from_secs(30);
const FADE_DURATION: Duration = Duration::from_millis(700);
const MAX_ARTWORK_BYTES: u64 = 64 * 1024 * 1024;
const MAX_ARTWORK_EDGE: u32 = 8192;
const MAX_TEXTURE_EDGE: u32 = 4096;

pub const EXPANSIONS: [ExpansionArtwork; 3] = [
    ExpansionArtwork::Endwalker,
    ExpansionArtwork::Shadowbringers,
    ExpansionArtwork::Dawntrail,
];

/// A picture at its own size, half of it, a quarter, and so on. GPUI samples
/// textures without mipmaps, which frays anything drawn far below its size.
#[derive(Clone)]
pub struct Picture(Vec<Arc<RenderImage>>);

impl Picture {
    pub fn new(full: Arc<RenderImage>) -> Self {
        Self(std::iter::successors(Some(full), halve).collect())
    }

    /// The smallest copy that isn't stretched at `width` device pixels.
    fn at(&self, width: f32) -> Arc<RenderImage> {
        let fits = |copy: &&Arc<RenderImage>| copy.size(0).width.0 as f32 >= width;
        let copy = self.0.iter().rev().find(fits).unwrap_or(&self.0[0]);
        copy.clone()
    }

    /// The picture in a box of the given size.
    pub fn image(&self, width: f32, height: f32) -> Img {
        let picture = self.clone();
        let shown = px(width);
        img(move |window: &mut Window, _: &mut App| {
            Some(Ok(picture.at(f32::from(shown) * window.scale_factor())))
        })
        .w(shown)
        .h(px(height))
    }

    pub fn release(self, cx: &mut App) {
        for copy in self.0 {
            cx.drop_image(copy, None);
        }
    }
}

fn halve(image: &Arc<RenderImage>) -> Option<Arc<RenderImage>> {
    let size = image.size(0).map(|edge| edge.0 as u32);
    let bytes = image.as_bytes(0).filter(|_| size.width > 64)?;
    let half = image::RgbaImage::from_fn(size.width / 2, size.height / 2, |x, y| {
        let pixels = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(dx, dy)| {
            let start = ((2 * y + dy) * size.width + 2 * x + dx) as usize * 4;
            [0, 1, 2, 3].map(|channel| u32::from(bytes[start + channel]))
        });
        // Weigh by alpha, so clear pixels don't tint the edges.
        let alpha: u32 = pixels.iter().map(|pixel| pixel[3]).sum();
        let color = |channel: usize| {
            let sum: u32 = pixels.iter().map(|pixel| pixel[channel] * pixel[3]).sum();
            (sum / alpha.max(1)) as u8
        };
        image::Rgba([color(0), color(1), color(2), (alpha / 4) as u8])
    });
    Some(Arc::new(RenderImage::new([image::Frame::new(half)])))
}

/// Pictures that ship with the launcher and appear small on Home. They decode in
/// the background when first drawn.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Bundled {
    GameLogo,
    Crystal,
    DawntrailLogo,
    Crossroads,
    Pictomancer,
}

impl Asset for Bundled {
    type Source = Self;
    type Output = Option<Picture>;

    fn load(picture: Self, _: &mut App) -> impl Future<Output = Self::Output> + Send + 'static {
        picture.decode()
    }
}

impl Bundled {
    async fn decode(self) -> Option<Picture> {
        let bytes: &[u8] = match self {
            Self::GameLogo => include_bytes!("../assets/artwork/ffxiv-online.png"),
            Self::Crystal => include_bytes!("../assets/crystal.png"),
            Self::DawntrailLogo => include_bytes!("../assets/artwork/dawntrail.png"),
            Self::Crossroads => include_bytes!("../assets/artwork/dawntrail.jpg"),
            Self::Pictomancer => include_bytes!("../assets/artwork/pictomancer.jpg"),
        };
        let pixels = image::load_from_memory(bytes).ok()?.into_rgba8();
        Some(Picture::new(render_image(pixels)))
    }

    /// The picture in a box of the given size.
    pub fn image(self, width: f32, height: f32) -> Img {
        let shown = px(width);
        img(move |window: &mut Window, cx: &mut App| {
            let picture = window.use_asset::<Self>(&self, cx)??;
            Some(Ok(picture.at(f32::from(shown) * window.scale_factor())))
        })
        .w(shown)
        .h(px(height))
    }
}

/// A seasonal event on the Lodestone.
pub struct Event {
    pub title: String,
    pub url: String,
    pub art: Picture,
}

pub fn events(features: &[Feature]) -> Vec<Event> {
    let events = features.iter().filter(|f| f.category == "EVENT");
    events
        .filter_map(|event| {
            Some(Event {
                title: event.title.clone(),
                url: event.url.clone(),
                art: Picture::new(event.art.clone()?),
            })
        })
        .collect()
}

/// What one of Home's two tiles shows.
#[derive(Clone)]
pub enum TileArt {
    Bundled(Bundled),
    Event(Picture),
}

impl TileArt {
    /// Fill the element, rounding the corners.
    pub fn cover(self, radius: Pixels) -> impl Styled + IntoElement {
        canvas(
            |_, _, _| (),
            move |bounds, _, window, cx| {
                let picture = match self {
                    Self::Bundled(art) => window.use_asset::<Bundled>(&art, cx).flatten(),
                    Self::Event(art) => Some(art),
                };
                let Some(picture) = picture else { return };
                let framed = cover(bounds, picture.0[0].size(0), point(0.5, 0.2));
                let image = picture.at(f32::from(framed.size.width) * window.scale_factor());
                paint_rounded(&image, framed, bounds, radius, window);
            },
        )
    }
}

/// A picture that fills the element from its top down, rounding the corners.
pub fn fill(image: Arc<RenderImage>, radius: Pixels) -> impl Styled + IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let framed = cover(bounds, image.size(0), point(0.5, 0.));
            paint_rounded(&image, framed, bounds, radius, window);
        },
    )
}

/// Paint the part of a picture that lies within `bounds`. GPUI clips to rectangles,
/// so go around the corners one row of pixels at a time.
fn paint_rounded(
    image: &Arc<RenderImage>,
    framed: Bounds<Pixels>,
    bounds: Bounds<Pixels>,
    radius: Pixels,
    window: &mut Window,
) {
    let row = gpui::px(1. / window.scale_factor());
    let rows = (radius / row).ceil() as usize;
    let mut paint = |inset: Pixels, top: Pixels, bottom: Pixels| {
        let mask = ContentMask {
            bounds: Bounds::from_corners(
                point(bounds.left() + inset, top),
                point(bounds.right() - inset, bottom),
            ),
        };
        window.with_content_mask(Some(mask), |window| {
            let corners = Corners::default();
            if let Err(error) = window.paint_image(framed, corners, image.clone(), 0, false) {
                eprintln!("Could not paint launcher artwork: {error}");
            }
        });
    };
    for i in 0..rows {
        let rise = 1. - (i as f32 + 0.5) / rows as f32;
        let inset = radius * (1. - (1. - rise * rise).sqrt());
        let (top, bottom) = (row * i as f32, row * (i + 1) as f32);
        paint(inset, bounds.top() + top, bounds.top() + bottom);
        paint(inset, bounds.bottom() - bottom, bounds.bottom() - top);
    }
    let edge = row * rows as f32;
    paint(px(0.), bounds.top() + edge, bounds.bottom() - edge);
}

/// Where a picture lands when it covers `bounds`. `focus` is the part to keep:
/// 0 is its left or top edge, 1 the opposite one.
fn cover(bounds: Bounds<Pixels>, size: Size<DevicePixels>, focus: Point<f32>) -> Bounds<Pixels> {
    let mut framed = ObjectFit::Cover.get_bounds(bounds, size);
    let spare = bounds.size - framed.size;
    framed.origin = bounds.origin + point(spare.width * focus.x, spare.height * focus.y);
    framed
}

pub fn title(expansion: ExpansionArtwork) -> &'static str {
    match expansion {
        ExpansionArtwork::Endwalker => "Endwalker",
        ExpansionArtwork::Shadowbringers => "Shadowbringers",
        ExpansionArtwork::Dawntrail => "Dawntrail",
    }
}

fn decode(expansion: ExpansionArtwork) -> image::ImageResult<Arc<RenderImage>> {
    // The originals include a title on the left. Keep the illustration on the
    // right as a single, undistorted viewport and display attribution in the UI.
    let (bytes, left): (&[u8], _) = match expansion {
        ExpansionArtwork::Endwalker => (include_bytes!("../assets/artwork/endwalker.jpg"), 1088),
        ExpansionArtwork::Shadowbringers => {
            (include_bytes!("../assets/artwork/shadowbringers.jpg"), 1040)
        }
        ExpansionArtwork::Dawntrail => (include_bytes!("../assets/artwork/tural.jpg"), 0),
    };
    let wallpaper = image::load_from_memory_with_format(bytes, image::ImageFormat::Jpeg)?;
    let pixels = wallpaper
        .crop_imm(left, 0, wallpaper.width() - left, wallpaper.height())
        .into_rgba8();
    Ok(render_image(pixels))
}

fn render_image(mut pixels: image::RgbaImage) -> Arc<RenderImage> {
    for pixel in pixels.pixels_mut() {
        pixel.0.swap(0, 2); // GPUI uploads BGRA textures.
    }
    Arc::new(RenderImage::new([image::Frame::new(pixels)]))
}

pub fn load_custom(path: &Path) -> Result<Arc<RenderImage>, String> {
    if !path.is_absolute() {
        return Err("Choose an image using an absolute file path.".into());
    }
    let file = crate::files::open_read(path)
        .map_err(|err| format!("Could not open the artwork: {err}"))?;
    let info = file.metadata().map_err(|err| err.to_string())?;
    if !info.is_file() || info.len() > MAX_ARTWORK_BYTES {
        return Err("Choose a PNG or JPEG file up to 64 MiB.".into());
    }
    let mut reader = image::ImageReader::new(BufReader::new(file))
        .with_guessed_format()
        .map_err(|err| err.to_string())?;
    if !matches!(
        reader.format(),
        Some(image::ImageFormat::Png | image::ImageFormat::Jpeg)
    ) {
        return Err("Choose a PNG or JPEG image.".into());
    }
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_ARTWORK_EDGE);
    limits.max_image_height = Some(MAX_ARTWORK_EDGE);
    limits.max_alloc = Some(256 * 1024 * 1024);
    reader.limits(limits);
    let mut image = reader
        .decode()
        .map_err(|err| format!("Could not decode the artwork: {err}"))?;
    if image.width().max(image.height()) > MAX_TEXTURE_EDGE {
        image = image.thumbnail(MAX_TEXTURE_EDGE, MAX_TEXTURE_EDGE);
    }
    Ok(render_image(image.into_rgba8()))
}

#[derive(Default)]
pub struct Backdrop {
    theme: Theme,
    cache: HashMap<ExpansionArtwork, Arc<RenderImage>>,
    current: Option<ExpansionArtwork>,
    transition: Option<(ExpansionArtwork, Instant)>,
    load: Option<Task<()>>,
    rotation: Option<Task<()>>,
    rotate: bool,
    custom_path: Option<PathBuf>,
    custom_image: Option<Arc<RenderImage>>,
    custom_error: Option<String>,
    browsing: bool,
    custom_load: Option<Task<()>>,
}

impl Backdrop {
    pub fn configure(
        &mut self,
        cfg: &LauncherConfig,
        imported: Option<Arc<RenderImage>>,
        cx: &mut Context<Self>,
    ) {
        self.theme = cfg.theme;
        self.browsing = false;
        self.rotate = cfg.rotate_artwork && cfg.custom_artwork.is_none();
        if self.custom_path != cfg.custom_artwork || imported.is_some() {
            self.custom_load.take();
            if let Some(previous) = self.custom_image.take() {
                cx.drop_image(previous, None);
            }
            self.custom_path.clone_from(&cfg.custom_artwork);
            self.custom_error = None;
            self.custom_image = imported;
            if self.custom_image.is_none()
                && let Some(path) = self.custom_path.clone()
            {
                let decode = cx.background_spawn(async move { load_custom(&path) });
                self.custom_load = Some(cx.spawn(async move |view, cx| {
                    let result = decode.await;
                    let _ = view.update(cx, |backdrop, cx| {
                        match result {
                            Ok(image) => backdrop.custom_image = Some(image),
                            Err(err) => backdrop.custom_error = Some(err),
                        }
                        cx.notify();
                    });
                }));
            }
        }
        if self.custom_image.is_some() {
            self.load.take();
            self.rotation.take();
        } else {
            let expansion = cfg.artwork.unwrap_or(Palette::for_theme(cfg.theme).artwork);
            self.show(expansion, cx);
        }
        cx.notify();
    }

    pub fn custom_error(&self) -> Option<&str> {
        self.custom_error.as_deref()
    }

    pub fn expansion_image(&self) -> Option<Arc<RenderImage>> {
        self.cache.get(&self.current?).cloned()
    }

    pub fn selected(&self) -> Option<ExpansionArtwork> {
        self.current
            .filter(|_| self.browsing || self.custom_image.is_none())
    }

    pub fn has_custom(&self) -> bool {
        self.custom_image.is_some()
    }

    // Manual navigation is session-local. A saved custom image remains the
    // first slide and still suppresses automatic rotation.
    pub fn select(&mut self, slide: Option<ExpansionArtwork>, cx: &mut Context<Self>) {
        self.browsing = slide.is_some();
        if let Some(expansion) = slide {
            self.show(expansion, cx);
        } else {
            self.load.take();
        }
        cx.notify();
    }

    fn show(&mut self, expansion: ExpansionArtwork, cx: &mut Context<Self>) {
        self.load.take();
        self.rotation.take();
        if self.cache.contains_key(&expansion) {
            self.display(expansion, cx);
        } else {
            let decode = cx.background_spawn(async move { decode(expansion) });
            self.load = Some(cx.spawn(async move |view, cx| {
                let result = decode.await;
                let _ = view.update(cx, |backdrop, cx| match result {
                    Ok(image) => {
                        backdrop.cache.insert(expansion, image);
                        backdrop.display(expansion, cx);
                    }
                    Err(error) => {
                        eprintln!("Could not decode {} artwork: {error}", title(expansion));
                        backdrop.schedule_rotation(expansion, cx);
                    }
                });
            }));
        }
    }

    fn display(&mut self, expansion: ExpansionArtwork, cx: &mut Context<Self>) {
        if self.current != Some(expansion) {
            self.transition = self
                .current
                .replace(expansion)
                .map(|old| (old, Instant::now()));
            cx.notify();
        }
        self.schedule_rotation(expansion, cx);
    }

    fn schedule_rotation(&mut self, expansion: ExpansionArtwork, cx: &mut Context<Self>) {
        if !self.rotate {
            return;
        }
        let next = match expansion {
            ExpansionArtwork::Endwalker => ExpansionArtwork::Shadowbringers,
            ExpansionArtwork::Shadowbringers => ExpansionArtwork::Dawntrail,
            ExpansionArtwork::Dawntrail => ExpansionArtwork::Endwalker,
        };
        let timer = cx.background_executor().timer(ROTATION_INTERVAL);
        self.rotation = Some(cx.spawn(async move |view, cx| {
            timer.await;
            let _ = view.update(cx, |backdrop, cx| backdrop.show(next, cx));
        }));
    }
}

impl Render for Backdrop {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::for_theme(self.theme);
        let scene = palette.scene();
        let wide = crate::ui::is_wide(room(window));
        let layer = |image: &Arc<RenderImage>, opacity, expansion: Option<ExpansionArtwork>| {
            let image = image.clone();
            let portrait = expansion.is_none() && image.size(0).height >= image.size(0).width;
            // Art that can't span a wide window sits right of the title and
            // blends into the scene. It fills the narrower arrangement, except
            // for a sliver of the title printed on the originals.
            let share =
                match expansion {
                    Some(ExpansionArtwork::Endwalker | ExpansionArtwork::Shadowbringers) => {
                        if wide { 0.65 } else { 1.04 }
                    }
                    None if portrait && wide => 0.55,
                    _ => 1.,
                };
            // Keep faces and the swordsman in view when a window crops the art.
            let focus = match expansion {
                Some(ExpansionArtwork::Dawntrail) => point(0.72, 0.22),
                Some(_) => point(0.5, 0.09),
                None if portrait => point(0.5, 0.15),
                None => point(0.5, 0.5),
            };
            div()
                .absolute()
                .inset_0()
                .bg(rgb(scene))
                .opacity(opacity)
                .child(
                    div()
                        .absolute()
                        .right_0()
                        .top_0()
                        .h_full()
                        .w(relative(share))
                        .overflow_hidden()
                        .child(
                            canvas(
                                |_, _, _| (),
                                move |bounds, _, window, _| {
                                    let framed = cover(bounds, image.size(0), focus);
                                    if let Err(error) = window.paint_image(
                                        framed,
                                        Corners::default(),
                                        image,
                                        0,
                                        false,
                                    ) {
                                        eprintln!("Could not paint launcher artwork: {error}");
                                    }
                                },
                            )
                            .size_full(),
                        )
                        .when(share < 1., |art| {
                            art.child(div().absolute().inset_0().bg(linear_gradient(
                                90.,
                                linear_color_stop(rgb(scene), 0.),
                                linear_color_stop(translucent(scene, 0.), 0.45),
                            )))
                        }),
                )
        };
        let mut opacity = 1.;
        let mut previous = None;
        if let Some((old, start)) = self.transition {
            let progress = start.elapsed().as_secs_f32() / FADE_DURATION.as_secs_f32();
            if progress < 1. {
                opacity = progress * progress * (3. - 2. * progress);
                previous = self.cache.get(&old).map(|image| (image, old));
                window.request_animation_frame();
            } else {
                self.transition = None;
            }
        }
        let custom = self.custom_image.as_ref().filter(|_| !self.browsing);
        let expansion = self.current.filter(|_| custom.is_none());
        let current = expansion.and_then(|id| self.cache.get(&id));
        div()
            .size_full()
            .overflow_hidden()
            .children(
                previous
                    .filter(|_| custom.is_none())
                    .map(|(image, old)| layer(image, 1., Some(old))),
            )
            .children(current.map(|image| layer(image, opacity, expansion)))
            .children(custom.map(|image| layer(image, 1., None)))
            .when_some(
                palette.artwork_tint.filter(|_| current.is_some()),
                |scene, tint| scene.child(div().absolute().inset_0().bg(rgba(tint))),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::load_custom;

    #[test]
    fn custom_artwork_decodes_supported_files_and_rejects_invalid_ones() {
        let dir = tempfile::tempdir().unwrap();
        let pixels = image::RgbImage::from_pixel(32, 24, image::Rgb([48, 155, 218]));
        for ext in ["png", "jpg"] {
            let path = dir.path().join(format!("artwork.{ext}"));
            pixels.save(&path).unwrap();
            let texture = load_custom(&path).unwrap();
            assert_eq!(texture.size(0), gpui::size(32.into(), 24.into()));
        }

        let path = dir.path().join("broken.png");
        std::fs::write(&path, b"\x89PNG\r\n\x1a\n").unwrap();
        assert!(load_custom(&path).is_err());
        assert!(load_custom(&dir.path().join("missing.jpg")).is_err());
    }
}
