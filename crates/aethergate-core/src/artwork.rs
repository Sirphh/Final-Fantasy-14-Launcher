//! The bundled pictures, the accent color of every picture, and size-limited decoding of the
//! player's own picture. The caller owns the RGBA pixels.
use image::{
    RgbaImage,
    imageops::{self, FilterType},
};
use serde::{Deserialize, Serialize};
use std::{io::BufReader, path::Path};

const MAX_ARTWORK_BYTES: u64 = 64 * 1024 * 1024;
const MAX_ARTWORK_EDGE: u32 = 8192;
const MAX_TEXTURE_EDGE: u32 = 4096;

/// What an interface shows and how it frames a bundled picture.
#[derive(Debug)]
pub struct Details {
    /// The name in `assets/artwork`.
    pub file: &'static str,
    pub title: &'static str,
    pub subtitle: &'static str,
    pub url: &'static str,
    /// The point to keep in view when the window cuts the picture, from 0 to 1 across and down.
    pub focus: (f32, f32),
    /// Takes the place of the first number in the tall arrangement.
    pub narrow_x: f32,
    pub accent: Accent,
    pub scrim: Scrim,
    /// Show the expansion's logo instead of the title.
    pub wordmark: bool,
}

/// The darkening behind the tabs: how strong it is at the top and where it starts to fade, and
/// the share of the window's height where it ends.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Scrim {
    pub top: f32,
    pub middle: f32,
    pub end: f32,
}

impl Scrim {
    /// Dark enough for a bright sky, and for any picture of the player's own.
    pub const STANDARD: Self = Self {
        top: 0.95,
        middle: 0.78,
        end: 0.34,
    };
}

macro_rules! pictures {
    ($(
        $(#[$attribute:meta])*
        $name:ident {
            file: $file:literal,
            title: $title:literal,
            subtitle: $subtitle:literal,
            page: $page:literal,
            focus: ($x:literal, $y:literal),
            $(narrow_x: $narrow_x:literal,)?
            accent: ($dark:literal, $light:literal),
            $(scrim: $scrim:expr,)?
            $(wordmark: $wordmark:literal,)?
        }
    )*) => {
        /// A bundled picture. Settings keep the name of the variant, so a renamed one needs its
        /// old name as an alias.
        #[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
        pub enum Artwork {
            $($(#[$attribute])* $name,)*
        }

        impl Artwork {
            /// The order of the dots on Home, the rotation and the choices in Settings.
            pub const ALL: &[Self] = &[$(Self::$name),*];

            pub fn details(self) -> &'static Details {
                // An entry can leave out the fields that have a second value here.
                match self {
                    $(Self::$name => &Details {
                        file: $file,
                        title: $title,
                        subtitle: $subtitle,
                        url: concat!("https://na.finalfantasyxiv.com", $page),
                        focus: ($x, $y),
                        narrow_x: [$($narrow_x,)? $x][0],
                        accent: Accent { dark: $dark, light: $light },
                        scrim: [$($scrim,)? Scrim::STANDARD][0],
                        wordmark: [$($wordmark,)? false][0],
                    },)*
                }
            }

            /// The picture itself. Apart from the details, so that the Qt interface, which has
            /// the files as Qt resources, doesn't carry them twice.
            pub fn jpeg(self) -> &'static [u8] {
                match self {
                    $(Self::$name => include_bytes!(concat!(
                        env!("CARGO_MANIFEST_DIR"),
                        "/../../assets/artwork/",
                        $file
                    )),)*
                }
            }
        }
    };
}

// To add a picture, put the file in `assets/artwork`, add an entry here and list the file in
// `apps/qml/assets.qrc`. `accent` is for the dark themes and for Light.
pictures! {
    #[default]
    Dawntrail {
        file: "tural.jpg",
        title: "Dawntrail",
        subtitle: "Journey to Tural",
        page: "/dawntrail/",
        focus: (0.72, 0.22),
        accent: (0xe0b67b, 0x86570f),
        wordmark: true,
    }
    #[serde(alias = "Shadowbringers")]
    Crystarium {
        file: "crystarium.jpg",
        title: "The Crystarium",
        subtitle: "Shadowbringers",
        page: "/shadowbringers/",
        focus: (0.5, 0.4),
        accent: (0x7bc7e0, 0x14657a),
        scrim: Scrim { top: 0.72, middle: 0.36, end: 0.3 },
    }
    Pictomancer {
        file: "pictomancer.jpg",
        title: "Pictomancer",
        subtitle: "A new job in Dawntrail",
        page: "/jobguide/pictomancer/",
        focus: (0.5, 0.4),
        narrow_x: 0.28,
        accent: (0xe0b67b, 0x86570f),
    }
    Coerthas {
        file: "coerthas.jpg",
        title: "Coerthas",
        subtitle: "Heavensward",
        page: "/heavensward/",
        focus: (0.5, 0.3),
        accent: (0x7ab6e1, 0x2671a7),
    }
    #[serde(alias = "Endwalker")]
    OldSharlayan {
        file: "sharlayan.jpg",
        title: "Old Sharlayan",
        subtitle: "Endwalker",
        page: "/endwalker/",
        focus: (0.5, 0.45),
        accent: (0xe8c573, 0x886616),
    }
    MareLamentorum {
        file: "mare-lamentorum.jpg",
        title: "Mare Lamentorum",
        subtitle: "Endwalker",
        page: "/endwalker/",
        focus: (0.6, 0.35),
        accent: (0xa473e8, 0x8847e1),
    }
    Kugane {
        file: "kugane.jpg",
        title: "Kugane",
        subtitle: "Stormblood",
        page: "/stormblood/",
        focus: (0.59, 0.3),
        accent: (0xf0b46a, 0x9d5e10),
    }
}

impl Artwork {
    /// The one that follows in the rotation.
    pub fn next(self) -> Self {
        Self::ALL[(self as usize + 1) % Self::ALL.len()]
    }
}

/// The color of Play, links and selected controls, as `0xRRGGBB`. It follows the picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Accent {
    /// For the dark themes, and for controls on the artwork itself, which is dark in Light too.
    pub dark: u32,
    /// For the pages of Light.
    pub light: u32,
}

impl Accent {
    /// The page color of Light. The `light` accent has a contrast of at least 4.5:1 with it.
    pub const LIGHT_CANVAS: u32 = 0xf0efe9;

    /// The strongest hue of a picture at a lightness that suits labels and buttons, or a neutral
    /// color if the picture has next to no color.
    fn of(pixels: &RgbaImage) -> Self {
        let (hue, saturation, lightness) = strongest_hue(pixels)
            .map_or((240., 0.05, 0.96), |(hue, saturation)| {
                (hue, saturation.clamp(0.62, 0.85), 0.68)
            });
        Self {
            dark: hsl(hue, saturation, lightness),
            light: (0..=(lightness * 1000.) as u32)
                .rev()
                .map(|lightness| hsl(hue, saturation, f64::from(lightness) / 1000.))
                .find(|color| contrast(*color, Self::LIGHT_CANVAS) >= 4.5)
                .unwrap_or_default(),
        }
    }
}

/// The hue in degrees that covers most of the picture, weighted by how vivid it is, and the
/// average saturation of its pixels.
fn strongest_hue(pixels: &RgbaImage) -> Option<(f64, f64)> {
    const BINS: usize = 36;
    let mut weights = [0.; BINS];
    let mut saturations = [0.; BINS];
    for pixel in imageops::resize(pixels, 120, 75, FilterType::Triangle).pixels() {
        let [red, green, blue, alpha] = pixel.0.map(|channel| f64::from(channel) / 255.);
        let value = red.max(green).max(blue);
        let chroma = value - red.min(green).min(blue);
        let saturation = chroma / value;
        // The first comparison also rules out black, where the saturation is not a number.
        if value < 0.3 || saturation < 0.3 {
            continue;
        }
        let sixth = if value == red {
            (green - blue) / chroma
        } else if value == green {
            (blue - red) / chroma + 2.
        } else {
            (red - green) / chroma + 4.
        };
        let bin = (sixth.rem_euclid(6.) / 6. * BINS as f64) as usize % BINS;
        // Transparent parts of a PNG don't show, so they don't count either.
        let weight = saturation * saturation * value * alpha;
        weights[bin] += weight;
        saturations[bin] += weight * saturation;
    }
    // A hue on the edge of two bins counts for both.
    let score = |bin: usize| {
        weights[bin] + (weights[(bin + BINS - 1) % BINS] + weights[(bin + 1) % BINS]) / 2.
    };
    let best = (0..BINS)
        .filter(|bin| weights[*bin] > 0.)
        .max_by(|a, b| score(*a).total_cmp(&score(*b)))?;
    let center = (best as f64 + 0.5) * 360. / BINS as f64;
    Some((center, saturations[best] / weights[best]))
}

fn hsl(hue: f64, saturation: f64, lightness: f64) -> u32 {
    let reach = saturation * lightness.min(1. - lightness);
    [0., 8., 4.].into_iter().fold(0, |color, offset| {
        let position = (offset + hue / 30.) % 12.;
        let channel = lightness - reach * (position - 3.).min(9. - position).clamp(-1., 1.);
        color << 8 | (channel * 255.).round() as u32
    })
}

/// The contrast ratio of two colors as WCAG defines it, from 1 to 21.
fn contrast(a: u32, b: u32) -> f64 {
    let [a, b] = [a, b].map(|color| {
        let [_, red, green, blue] = color.to_be_bytes().map(|channel| {
            let channel = f64::from(channel) / 255.;
            if channel <= 0.04045 {
                channel / 12.92
            } else {
                ((channel + 0.055) / 1.055).powf(2.4)
            }
        });
        0.2126 * red + 0.7152 * green + 0.0722 * blue + 0.05
    });
    a.max(b) / a.min(b)
}

/// The player's own picture and the accent computed from it.
pub struct Custom {
    pub pixels: RgbaImage,
    pub accent: Accent,
}

/// Decode a picture and compute its accent. Both take a moment, so call this on a worker.
pub fn load_custom(path: &Path) -> Result<Custom, String> {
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
    let pixels = image.into_rgba8();
    Ok(Custom {
        accent: Accent::of(&pixels),
        pixels,
    })
}

#[cfg(test)]
mod tests {
    use super::{Accent, Artwork, contrast, hsl};
    use image::{Rgba, RgbaImage};

    /// A picture of vertical stripes. Each color comes with its share of the width.
    fn stripes(colors: &[([u8; 4], usize)]) -> RgbaImage {
        let colors: Vec<_> = colors
            .iter()
            .flat_map(|(color, share)| std::iter::repeat_n(*color, *share))
            .collect();
        RgbaImage::from_fn(240, 150, |x, _| {
            Rgba(colors[x as usize * colors.len() / 240])
        })
    }

    fn accent(colors: &[([u8; 4], usize)]) -> String {
        format!("#{:06x}", Accent::of(&stripes(colors)).dark)
    }

    /// These four bundled pictures have the accent that the rule gives them. Their saturation
    /// is an average, so the last digit depends on how the picture was decoded and resized.
    #[test]
    fn finds_the_accent_of_a_picture() {
        for artwork in [
            Artwork::Dawntrail,
            Artwork::Crystarium,
            Artwork::Pictomancer,
            Artwork::Coerthas,
        ] {
            let pixels = image::load_from_memory(artwork.jpeg())
                .unwrap()
                .into_rgba8();
            let found = Accent::of(&pixels).dark;
            let expected = artwork.details().accent.dark;
            let close = std::iter::zip(found.to_be_bytes(), expected.to_be_bytes())
                .all(|(found, expected)| found.abs_diff(expected) <= 1);
            assert!(close, "{artwork:?}: {found:06x} instead of {expected:06x}");
        }
    }

    #[test]
    fn weighs_colors_by_how_vivid_they_are() {
        // The hue is the middle of its bin, and the saturation stays from 62% to 85%.
        assert_eq!(accent(&[([200, 40, 40, 255], 1)]), "#ef776c");
        assert_eq!(accent(&[([255, 0, 0, 255], 1)]), "#f37468");
        assert_eq!(accent(&[([110, 180, 110, 255], 1)]), "#7be083");
        // A large pale area loses to a small vivid one.
        let pale = [150, 170, 220, 255];
        assert_eq!(accent(&[(pale, 3), ([250, 140, 10, 255], 1)]), "#f3b968");
        // Near black, near gray and transparent parts don't count.
        let skipped = [
            ([20, 0, 70, 255], 5),
            ([200, 200, 160, 255], 5),
            ([255, 0, 0, 0], 5),
            ([40, 200, 200, 255], 1),
        ];
        assert_eq!(accent(&skipped), "#6ce4ef");
        // Blue covers the most, but orange and amber are neighbors and cover more together.
        let (orange, amber, blue) = ([255, 120, 0, 255], [255, 140, 0, 255], [0, 90, 255, 255]);
        assert_eq!(accent(&[(orange, 4), (blue, 5)]), "#68a2f3");
        assert_eq!(accent(&[(orange, 4), (amber, 3), (blue, 5)]), "#f3a268");
        // Red has neighbors on both ends of the color circle.
        let (red, pink) = ([255, 20, 0, 255], [255, 0, 20, 255]);
        assert_eq!(accent(&[(red, 4), (pink, 3), (blue, 5)]), "#f37468");
    }

    #[test]
    fn falls_back_to_a_neutral_accent() {
        let grays = [0, 128, 255].map(|gray| ([gray, gray, gray, 255], 1));
        assert_eq!(accent(&grays), "#f4f4f5");
        assert_eq!(accent(&[([0, 90, 255, 0], 1)]), "#f4f4f5");
    }

    #[test]
    fn light_accents_stand_out_from_the_page() {
        let hues = (0..36).map(|bin| hsl(f64::from(bin) * 10. + 5., 1., 0.5));
        let computed = hues.chain([0x808080]).map(|color| {
            let [_, red, green, blue] = color.to_be_bytes();
            Accent::of(&stripes(&[([red, green, blue, 255], 1)]))
        });
        let bundled = Artwork::ALL.iter().map(|artwork| artwork.details().accent);
        for accent in computed.chain(bundled) {
            let contrast = contrast(accent.light, Accent::LIGHT_CANVAS);
            assert!(contrast >= 4.5, "{:06x} has {contrast}", accent.light);
        }
    }

    #[test]
    fn rotation_visits_every_picture() {
        let mut artwork = Artwork::ALL[0];
        for next in Artwork::ALL.iter().cycle().skip(1).take(Artwork::ALL.len()) {
            artwork = artwork.next();
            assert_eq!(artwork, *next);
        }
        assert_eq!(artwork, Artwork::ALL[0]);
    }
}
