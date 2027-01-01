use std::{
    cell::Cell,
    collections::HashMap,
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};

use aethergate_core::{
    Artwork, LauncherConfig,
    artwork::{self, Accent, Details, Scrim},
};
use gpui::{prelude::*, *};

use crate::{
    lodestone::Feature,
    theme::{Palette, mix, translucent},
    zoom::{px, room},
};

const ROTATION_INTERVAL: Duration = Duration::from_secs(30);
const FADE_DURATION: Duration = Duration::from_millis(700);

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
        release(self.0, cx);
    }

    fn width(&self) -> f32 {
        self.size().0
    }

    /// The width and height of the picture itself.
    pub fn size(&self) -> (f32, f32) {
        let size = self.0[0].size(0);
        (size.width.0 as f32, size.height.0 as f32)
    }
}

/// Free the textures of pictures that nothing shows any more. GPUI crashes if a texture
/// goes while a frame still uses it or its pixels wait to be uploaded. So draw a frame
/// without the pictures first, and keep those that something else refers to.
pub fn release(pictures: impl IntoIterator<Item = Arc<RenderImage>>, cx: &mut App) {
    let pictures: Vec<_> = pictures.into_iter().collect();
    if pictures.is_empty() {
        return;
    }
    // GPUI hides a window from the app while one of its handlers runs.
    cx.defer(move |cx| {
        for window in cx.windows() {
            let pictures = pictures.clone();
            let _ = window.update(cx, |_, window, _| {
                window.refresh();
                window.on_next_frame(|window, _| {
                    window.on_next_frame(|window, _| {
                        for picture in pictures {
                            if Arc::strong_count(&picture) == 1 {
                                let _ = window.drop_image(picture);
                            }
                        }
                    });
                });
            });
        }
    });
}

fn halve(image: &Arc<RenderImage>) -> Option<Arc<RenderImage>> {
    let size = image.size(0).map(|edge| edge.0 as u32);
    let bytes = image
        .as_bytes(0)
        .filter(|_| size.width > 64 && size.height > 1)?;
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

/// How wide the pictures stay that ship with the launcher. Only the windows of screens
/// beyond 4K show them larger.
const COMMON_WIDTH: f32 = 1280.;

impl Asset for Bundled {
    /// The picture, and whether it needs its full size.
    type Source = (Self, bool);
    type Output = Option<Picture>;

    fn load(
        (picture, full): Self::Source,
        _: &mut App,
    ) -> impl Future<Output = Self::Output> + Send + 'static {
        blocking::unblock(move || {
            let mut picture = picture.decode()?;
            if !full {
                let copies = &picture.0;
                let large = |copy: &&Arc<RenderImage>| copy.size(0).width.0 as f32 >= COMMON_WIDTH;
                let kept = copies.iter().take_while(large).count().max(1) - 1;
                picture.0.drain(..kept);
            }
            Some(picture)
        })
    }
}

impl Bundled {
    fn decode(self) -> Option<Picture> {
        let bytes: &[u8] = match self {
            Self::GameLogo => include_bytes!("../../../assets/artwork/ffxiv-online.png"),
            Self::Crystal => include_bytes!("../../../assets/crystal.png"),
            Self::DawntrailLogo => include_bytes!("../../../assets/artwork/dawntrail.png"),
            Self::Crossroads => include_bytes!("../../../assets/artwork/dawntrail.jpg"),
            Self::Pictomancer => Artwork::Pictomancer.jpeg(),
        };
        let pixels = image::load_from_memory(bytes).ok()?.into_rgba8();
        Some(Picture::new(render_image(pixels)))
    }

    /// Forget the picture until it is drawn again.
    pub fn release(self, cx: &mut App) {
        for full in [false, true] {
            let (picture, _) = cx.fetch_asset::<Self>(&(self, full));
            cx.remove_asset::<Self>(&(self, full));
            // One that was never drawn isn't decoded either.
            if let Some(Some(picture)) = picture.peek() {
                picture.clone().release(cx);
            }
        }
    }

    /// The picture in a box of the given size.
    pub fn image(self, width: f32, height: f32) -> Img {
        let shown = px(width);
        img(move |window: &mut Window, cx: &mut App| {
            let picture = window.use_asset::<Self>(&(self, false), cx)??;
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

pub fn events(features: &[Feature<Arc<RenderImage>>]) -> Vec<Event> {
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
                let picture = match &self {
                    Self::Bundled(art) => window.use_asset::<Bundled>(&(*art, false), cx).flatten(),
                    Self::Event(art) => Some(art.clone()),
                };
                let Some(mut picture) = picture else { return };
                let framed = cover(bounds, picture.0[0].size(0), point(0.5, 0.2));
                let width = f32::from(framed.size.width) * window.scale_factor();
                if let Self::Bundled(art) = self
                    && width > picture.width()
                    && let Some(full) = window.use_asset::<Bundled>(&(art, true), cx).flatten()
                {
                    picture = full;
                }
                let image = picture.at(width);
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

fn decode(artwork: Artwork) -> image::ImageResult<Arc<RenderImage>> {
    let pixels = image::load_from_memory(artwork.jpeg())?.into_rgba8();
    Ok(render_image(pixels))
}

pub fn render_image(mut pixels: image::RgbaImage) -> Arc<RenderImage> {
    for pixel in pixels.pixels_mut() {
        pixel.0.swap(0, 2); // GPUI uploads BGRA textures.
    }
    Arc::new(RenderImage::new([image::Frame::new(pixels)]))
}

/// The player's own picture.
pub struct Custom {
    image: Arc<RenderImage>,
    accent: Accent,
}

impl From<artwork::Custom> for Custom {
    fn from(custom: artwork::Custom) -> Self {
        Self {
            image: render_image(custom.pixels),
            accent: custom.accent,
        }
    }
}

fn load_custom(path: &Path) -> Result<Custom, String> {
    artwork::load_custom(path).map(Custom::from)
}

#[derive(Default)]
pub struct Backdrop {
    cache: HashMap<Artwork, Arc<RenderImage>>,
    /// The last one asked for. Until the first is decoded, it gives Home its title.
    requested: Artwork,
    current: Option<Artwork>,
    transition: Option<(Artwork, Instant)>,
    /// Whether anything has drawn the current wallpaper. If not, the next can wait.
    seen: Cell<bool>,
    load: Option<Task<()>>,
    rotation: Option<Task<()>>,
    rotate: bool,
    custom_path: Option<PathBuf>,
    custom: Option<Custom>,
    custom_error: Option<String>,
    browsing: bool,
    custom_load: Option<Task<()>>,
}

impl Backdrop {
    pub fn configure(
        &mut self,
        cfg: &LauncherConfig,
        imported: Option<Custom>,
        cx: &mut Context<Self>,
    ) {
        self.browsing = false;
        self.rotate = cfg.rotate_artwork && cfg.custom_artwork.is_none();
        if self.custom_path != cfg.custom_artwork || imported.is_some() {
            self.custom_load.take();
            release(self.custom.take().map(|custom| custom.image), cx);
            self.custom_path.clone_from(&cfg.custom_artwork);
            self.custom_error = None;
            self.custom = imported;
            if self.custom.is_none()
                && let Some(path) = self.custom_path.clone()
            {
                let decode = cx.background_spawn(async move { load_custom(&path) });
                self.custom_load = Some(cx.spawn(async move |view, cx| {
                    let result = decode.await;
                    let _ = view.update(cx, |backdrop, cx| {
                        match result {
                            Ok(custom) => backdrop.custom = Some(custom),
                            Err(err) => backdrop.custom_error = Some(err),
                        }
                        cx.notify();
                    });
                }));
            }
        }
        if self.custom.is_some() {
            self.load.take();
            self.rotation.take();
        } else {
            self.show(cfg.artwork.unwrap_or_default(), cx);
        }
        cx.notify();
    }

    pub fn custom_error(&self) -> Option<&str> {
        self.custom_error.as_deref()
    }

    pub fn expansion_image(&self) -> Option<Arc<RenderImage>> {
        self.seen.set(true);
        self.cache.get(&self.current?).cloned()
    }

    /// The bundled picture on screen, if it isn't the player's own.
    pub fn selected(&self) -> Option<Artwork> {
        self.shown_custom()
            .is_none()
            .then(|| self.current.unwrap_or(self.requested))
    }

    pub fn has_custom(&self) -> bool {
        self.custom.is_some()
    }

    fn shown_custom(&self) -> Option<&Custom> {
        self.custom.as_ref().filter(|_| !self.browsing)
    }

    /// The picture that gives way to the current one, and how far that has come.
    fn fading(&self) -> Option<(Artwork, f32)> {
        let (old, start) = self.transition?;
        let progress = start.elapsed().as_secs_f32() / FADE_DURATION.as_secs_f32();
        (progress < 1.).then_some((old, progress * progress * (3. - 2. * progress)))
    }

    /// Something that belongs to the bundled picture. It changes over along with it.
    fn blended<T>(&self, of: fn(&Details) -> T, blend: impl Fn(T, T, f32) -> T) -> T {
        let new = of(self.current.unwrap_or(self.requested).details());
        match self.fading() {
            Some((old, progress)) => blend(of(old.details()), new, progress),
            None => new,
        }
    }

    /// The accent of the picture on screen.
    pub fn accent(&self) -> Accent {
        match self.shown_custom() {
            Some(custom) => custom.accent,
            None => self.blended(
                |details| details.accent,
                |old, new, progress| Accent {
                    dark: mix(old.dark, new.dark, progress),
                    light: mix(old.light, new.light, progress),
                },
            ),
        }
    }

    /// The darkening behind Home's tabs.
    pub fn scrim(&self) -> Scrim {
        match self.shown_custom() {
            Some(_) => Scrim::STANDARD,
            None => self.blended(
                |details| details.scrim,
                |old, new, progress| {
                    let blend = |old: f32, new: f32| old + (new - old) * progress;
                    Scrim {
                        top: blend(old.top, new.top),
                        middle: blend(old.middle, new.middle),
                        end: blend(old.end, new.end),
                    }
                },
            ),
        }
    }

    // Manual navigation is session-local. A saved custom image remains the
    // first slide and still suppresses automatic rotation.
    pub fn select(&mut self, slide: Option<Artwork>, cx: &mut Context<Self>) {
        self.browsing = slide.is_some();
        if let Some(artwork) = slide {
            self.show(artwork, cx);
        } else {
            self.load.take();
        }
        cx.notify();
    }

    fn show(&mut self, artwork: Artwork, cx: &mut Context<Self>) {
        self.load.take();
        self.rotation.take();
        self.requested = artwork;
        if self.cache.contains_key(&artwork) {
            self.display(artwork, cx);
        } else {
            let decode = cx.background_spawn(async move { decode(artwork) });
            self.load = Some(cx.spawn(async move |view, cx| {
                let result = decode.await;
                let _ = view.update(cx, |backdrop, cx| match result {
                    Ok(image) => {
                        backdrop.cache.insert(artwork, image);
                        backdrop.display(artwork, cx);
                    }
                    Err(error) => {
                        eprintln!("Could not decode {}: {error}", artwork.details().file);
                        backdrop.schedule_rotation(artwork, cx);
                    }
                });
            }));
        }
    }

    /// Keep only the wallpapers in view. Most take 8 MB, and as much again as a texture.
    fn tidy(&mut self, cx: &mut Context<Self>) {
        let shown = [self.current, self.transition.map(|(old, _)| old)];
        let old = self.cache.extract_if(|id, _| !shown.contains(&Some(*id)));
        release(old.map(|(_, image)| image), cx);
    }

    fn display(&mut self, artwork: Artwork, cx: &mut Context<Self>) {
        if self.current != Some(artwork) {
            self.transition = self
                .current
                .replace(artwork)
                .map(|old| (old, Instant::now()));
            self.seen.set(false);
            self.tidy(cx);
            cx.notify();
        }
        self.schedule_rotation(artwork, cx);
    }

    fn schedule_rotation(&mut self, artwork: Artwork, cx: &mut Context<Self>) {
        if !self.rotate {
            return;
        }
        let timer = cx.background_executor().timer(ROTATION_INTERVAL);
        self.rotation = Some(cx.spawn(async move |view, cx| {
            timer.await;
            let _ = view.update(cx, |backdrop, cx| {
                if backdrop.seen.get() {
                    backdrop.show(artwork.next(), cx);
                } else {
                    backdrop.schedule_rotation(artwork, cx);
                }
            });
        }));
    }
}

impl Render for Backdrop {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let scene = cx.global::<Palette>().scene();
        self.seen.set(true);
        let wide = crate::ui::is_wide(room(window));
        let layer = |image: &Arc<RenderImage>, opacity, artwork: Option<Artwork>| {
            let image = image.clone();
            let portrait = artwork.is_none() && image.size(0).height >= image.size(0).width;
            // A tall picture can't span a wide window. Put it right of the title
            // and blend it into the scene.
            let share = if portrait && wide { 0.55 } else { 1. };
            let focus = match artwork.map(Artwork::details) {
                Some(details) if wide => point(details.focus.0, details.focus.1),
                Some(details) => point(details.narrow_x, details.focus.1),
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
        let fading = self.fading();
        if self.transition.is_some() {
            // The last of these draws the window once more with the final accent.
            window.request_animation_frame();
            if fading.is_none() {
                self.transition = None;
                self.tidy(cx);
            }
        }
        let scenes = div().size_full().overflow_hidden();
        if let Some(custom) = self.shown_custom() {
            return scenes.child(layer(&custom.image, 1., None));
        }
        let picture = |artwork| Some((self.cache.get(&artwork)?, artwork));
        let previous = fading.and_then(|(old, _)| picture(old));
        let opacity = fading.map_or(1., |(_, progress)| progress);
        let current = self.current.and_then(picture);
        scenes
            .children(previous.map(|(image, old)| layer(image, 1., Some(old))))
            .children(current.map(|(image, artwork)| layer(image, opacity, Some(artwork))))
    }
}

#[cfg(test)]
mod tests {
    use super::{Picture, load_custom, render_image};

    #[test]
    fn every_smaller_copy_has_an_area() {
        for (width, height, copies) in [(720, 1, 1), (720, 3, 2), (720, 90, 5), (64, 64, 1)] {
            let picture = Picture::new(render_image(image::RgbaImage::new(width, height)));
            assert_eq!(picture.0.len(), copies, "{width}x{height}");
            assert!(picture.0.iter().all(|copy| copy.size(0).height.0 > 0));
        }
    }

    #[test]
    fn custom_artwork_decodes_supported_files_and_rejects_invalid_ones() {
        let dir = tempfile::tempdir().unwrap();
        let pixels = image::RgbImage::from_pixel(32, 24, image::Rgb([48, 155, 218]));
        for ext in ["png", "jpg"] {
            let path = dir.path().join(format!("artwork.{ext}"));
            pixels.save(&path).unwrap();
            let custom = load_custom(&path).unwrap();
            assert_eq!(custom.image.size(0), gpui::size(32.into(), 24.into()));
            assert_eq!(custom.accent.dark, 0x6eb8ed);
        }

        let path = dir.path().join("broken.png");
        std::fs::write(&path, b"\x89PNG\r\n\x1a\n").unwrap();
        assert!(load_custom(&path).is_err());
        assert!(load_custom(&dir.path().join("missing.jpg")).is_err());
    }
}
