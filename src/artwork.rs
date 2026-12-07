use std::{
    collections::HashMap,
    sync::Arc,
    time::{Duration, Instant},
};

use ffxiv_native_launcher::core::ExpansionArtwork;
use gpui::{prelude::*, *};

const ROTATION_INTERVAL: Duration = Duration::from_secs(30);
const FADE_DURATION: Duration = Duration::from_millis(700);

pub const EXPANSIONS: [ExpansionArtwork; 3] = [
    ExpansionArtwork::Endwalker,
    ExpansionArtwork::Shadowbringers,
    ExpansionArtwork::Dawntrail,
];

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
        ExpansionArtwork::Dawntrail => (include_bytes!("../assets/artwork/dawntrail.jpg"), 1240),
    };
    let wallpaper = image::load_from_memory_with_format(bytes, image::ImageFormat::Jpeg)?;
    let mut pixels = wallpaper
        .crop_imm(left, 0, wallpaper.width() - left, wallpaper.height())
        .into_rgba8();
    for pixel in pixels.pixels_mut() {
        pixel.0.swap(0, 2); // GPUI uploads BGRA textures.
    }
    Ok(Arc::new(RenderImage::new([image::Frame::new(pixels)])))
}

#[derive(Default)]
pub struct Backdrop {
    cache: HashMap<ExpansionArtwork, Arc<RenderImage>>,
    current: Option<ExpansionArtwork>,
    transition: Option<(ExpansionArtwork, Instant)>,
    load: Option<Task<()>>,
    rotation: Option<Task<()>>,
    rotate: bool,
}

impl Backdrop {
    pub fn configure(&mut self, expansion: ExpansionArtwork, rotate: bool, cx: &mut Context<Self>) {
        self.rotate = rotate;
        self.show(expansion, cx);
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
        let layer = |image: &Arc<RenderImage>, opacity| {
            let image = image.clone();
            div()
                .absolute()
                .inset_0()
                .size_full()
                .opacity(opacity)
                .child(
                    canvas(
                        |_, _, _| (),
                        move |bounds, _, window, _| {
                            let mut framed = ObjectFit::Cover.get_bounds(bounds, image.size(0));
                            // Favor faces near the top when a wider window crops the painting.
                            framed.origin.y =
                                bounds.origin.y + (bounds.size.height - framed.size.height) * 0.18;
                            if let Err(error) =
                                window.paint_image(framed, Corners::default(), image, 0, false)
                            {
                                eprintln!("Could not paint expansion artwork: {error}");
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
                previous = self.cache.get(&old);
                window.request_animation_frame();
            } else {
                self.transition = None;
            }
        }
        let current = self.current.and_then(|id| self.cache.get(&id));
        div()
            .size_full()
            .overflow_hidden()
            .children(previous.map(|image| layer(image, 1.)))
            .children(current.map(|image| layer(image, opacity)))
            .when_some(self.current, |scene, expansion| {
                scene
                    .child(
                        div()
                            .absolute()
                            .left_0()
                            .right_0()
                            .bottom_0()
                            .h(px(184.))
                            .bg(linear_gradient(
                                0.,
                                linear_color_stop(rgba(0x070b15ef), 0.),
                                linear_color_stop(rgba(0x070b1500), 1.),
                            )),
                    )
                    .child(
                        div()
                            .absolute()
                            .right_6()
                            .bottom_5()
                            .text_right()
                            .text_color(rgb(0xf7ead3))
                            .child(
                                div()
                                    .font_family("Liberation Serif")
                                    .text_size(px(29.))
                                    .line_height(px(32.))
                                    .child(title(expansion)),
                            )
                            .child(div().text_size(px(10.)).child("© SQUARE ENIX")),
                    )
            })
    }
}
