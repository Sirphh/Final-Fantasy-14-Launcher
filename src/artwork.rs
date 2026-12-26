use std::{
    collections::HashMap,
    fs::File,
    io::BufReader,
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};

use ffxiv_native_launcher::core::{ExpansionArtwork, LauncherConfig, Theme};
use gpui::{prelude::*, *};

use crate::theme::Palette;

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

pub struct HomeArt {
    pub header: Arc<Image>,
    pub dawntrail_logo: Arc<Image>,
    pub crossroads: Arc<Image>,
    pub pictomancer: Arc<Image>,
}

impl HomeArt {
    pub fn new() -> Self {
        let jpeg = |bytes: &[u8]| Arc::new(Image::from_bytes(ImageFormat::Jpeg, bytes.to_vec()));
        Self {
            header: jpeg(include_bytes!("../assets/artwork/crystarium.jpg")),
            dawntrail_logo: crate::embedded(include_bytes!("../assets/artwork/dawntrail.png")),
            crossroads: jpeg(include_bytes!("../assets/artwork/dawntrail.jpg")),
            pictomancer: jpeg(include_bytes!("../assets/artwork/pictomancer.jpg")),
        }
    }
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
    let file = File::options()
        .read(true)
        .custom_flags(libc::O_NONBLOCK)
        .open(path)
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
        let layer = |image: &Arc<RenderImage>, opacity, expansion: Option<ExpansionArtwork>| {
            let image = image.clone();
            let portrait = expansion.is_none() && image.size(0).height >= image.size(0).width;
            div()
                .absolute()
                .right_0()
                .top_0()
                .h_full()
                .w(relative(match expansion {
                    Some(ExpansionArtwork::Endwalker | ExpansionArtwork::Shadowbringers) => 0.65,
                    None if portrait => 0.55,
                    _ => 1.,
                }))
                .opacity(opacity)
                .child(
                    canvas(
                        |_, _, _| (),
                        move |bounds, _, window, _| {
                            let fit = if portrait {
                                ObjectFit::Contain
                            } else {
                                ObjectFit::Cover
                            };
                            let mut framed = fit.get_bounds(bounds, image.size(0));
                            // Favor faces near the top when a wider window crops the built-in art.
                            if let Some(expansion) = expansion {
                                let focus = match expansion {
                                    ExpansionArtwork::Dawntrail => 0.22,
                                    _ => 0.09,
                                };
                                framed.origin.y = bounds.origin.y
                                    + (bounds.size.height - framed.size.height) * focus;
                            }
                            if let Err(error) =
                                window.paint_image(framed, Corners::default(), image, 0, false)
                            {
                                eprintln!("Could not paint launcher artwork: {error}");
                            }
                        },
                    )
                    .size_full(),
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
