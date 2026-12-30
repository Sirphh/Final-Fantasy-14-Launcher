use ffxiv_native_launcher::core::{ExpansionArtwork, Theme};
use gpui::{Rgba, rgb};

pub fn translucent(color: u32, alpha: f32) -> Rgba {
    Rgba {
        a: alpha,
        ..rgb(color)
    }
}

/// Blend two opaque colors. `amount` is the share taken by `over`.
pub fn mix(under: u32, over: u32, amount: f32) -> u32 {
    [16, 8, 0].into_iter().fold(0, |color, shift| {
        let channel = |c: u32| ((c >> shift) & 0xff) as f32;
        let blended = channel(under) + (channel(over) - channel(under)) * amount;
        color | ((blended.round() as u32) << shift)
    })
}

pub const THEMES: [Theme; 8] = [
    Theme::Dark,
    Theme::Light,
    Theme::OledBlack,
    Theme::DeepBlue,
    Theme::EmeraldGreen,
    Theme::VibrantOrange,
    Theme::Amethyst,
    Theme::Crimson,
];

pub struct Palette {
    pub name: &'static str,
    pub canvas: u32,
    pub surface: u32,
    pub raised: u32,
    pub hover: u32,
    pub ink: u32,
    pub muted: u32,
    pub rule: u32,
    pub accent: u32,
    pub link: u32,
    pub focus: u32,
    pub selected: u32,
    pub primary_top: u32,
    pub primary_bottom: u32,
    pub primary_ink: u32,
    /// Home's flat Play button. Its label uses `primary_ink`.
    pub play: u32,
    pub play_edge: u32,
    pub online: u32,
    pub caution: u32,
    pub alert: u32,
    pub alert_fill: u32,
    pub artwork: ExpansionArtwork,
    pub artwork_tint: Option<u32>,
}

impl Palette {
    pub fn for_theme(theme: Theme) -> &'static Self {
        match theme {
            Theme::Dark => &DARK,
            Theme::Light => &LIGHT,
            Theme::OledBlack => &OLED_BLACK,
            Theme::DeepBlue => &DEEP_BLUE,
            Theme::EmeraldGreen => &EMERALD_GREEN,
            Theme::VibrantOrange => &VIBRANT_ORANGE,
            Theme::Amethyst => &AMETHYST,
            Theme::Crimson => &CRIMSON,
        }
    }

    pub fn is_light(&self) -> bool {
        (self.canvas >> 8) & 0xff > 0x80
    }

    /// The ground behind Home's artwork. It stays dark in the Light theme, so
    /// the tabs, logos and titles over the art keep their contrast.
    pub fn scene(&self) -> u32 {
        if self.is_light() {
            DARK.canvas
        } else {
            self.canvas
        }
    }

    /// Backing for text that sits directly on the artwork.
    pub fn plate(&self) -> Rgba {
        if self.is_light() {
            translucent(self.surface, 0.94)
        } else {
            translucent(self.canvas, 0.87)
        }
    }
}

const DARK: Palette = Palette {
    name: "Dark",
    canvas: 0x0b0f18,
    surface: 0x161b26,
    raised: 0x1e2535,
    hover: 0x293247,
    ink: 0xf3f5fb,
    muted: 0xadb5c8,
    rule: 0x303849,
    accent: 0x75c7ff,
    link: 0x98ceff,
    focus: 0xb3e6ff,
    selected: 0x213955,
    primary_top: 0x247ce9,
    primary_bottom: 0x184ba6,
    primary_ink: 0xffffff,
    play: 0x1d63c4,
    play_edge: 0x75c7ff,
    online: 0x91d6b9,
    caution: 0xe8bc84,
    alert: 0xffbaa7,
    alert_fill: 0x3c232a,
    artwork: ExpansionArtwork::Dawntrail,
    artwork_tint: None,
};

const LIGHT: Palette = Palette {
    name: "Light",
    canvas: 0xf0efe9,
    surface: 0xf9f8f3,
    raised: 0xecece7,
    hover: 0xe3ebef,
    ink: 0x152639,
    muted: 0x4c5d70,
    rule: 0xa9afb1,
    accent: 0x795a2a,
    link: 0x235b7d,
    focus: 0x1e6e9f,
    selected: 0xdceaf2,
    primary_top: 0xf3dbac,
    primary_bottom: 0xcba365,
    primary_ink: 0x241912,
    play: 0xd9b67a,
    play_edge: 0x795a2a,
    online: 0x27684d,
    caution: 0x86543b,
    alert: 0x852f27,
    alert_fill: 0xf7e4e0,
    artwork: ExpansionArtwork::Endwalker,
    artwork_tint: Some(0xe6ce9c20),
};

const OLED_BLACK: Palette = Palette {
    name: "OLED Black",
    canvas: 0x000000,
    surface: 0x000000,
    raised: 0x161616,
    hover: 0x272727,
    ink: 0xf4f4f4,
    muted: 0xb8b8be,
    rule: 0x414147,
    accent: 0xd3d5dd,
    link: 0xdddfe7,
    focus: 0xf5f7ff,
    selected: 0x24242b,
    primary_top: 0xe8eaf0,
    primary_bottom: 0xa7afbe,
    primary_ink: 0x111216,
    play: 0xc6cad4,
    play_edge: 0xf5f7ff,
    alert_fill: 0x29181d,
    artwork: ExpansionArtwork::Shadowbringers,
    artwork_tint: Some(0x0c0d165c),
    ..DARK
};

const DEEP_BLUE: Palette = Palette {
    name: "Deep Blue",
    artwork: ExpansionArtwork::Endwalker,
    canvas: 0x081424,
    surface: 0x0e2035,
    raised: 0x152f49,
    hover: 0x214566,
    ink: 0xe8f4ff,
    muted: 0xb0c9df,
    rule: 0x355675,
    accent: 0x8dc6ff,
    link: 0xa7d8ff,
    focus: 0xbfeeff,
    selected: 0x214567,
    primary_top: 0xb6e3ff,
    primary_bottom: 0x66a8ed,
    primary_ink: 0x0b2036,
    play: 0x7dbaf3,
    play_edge: 0xbfeeff,
    alert_fill: 0x332438,
    artwork_tint: Some(0x194d9d38),
    ..DARK
};

const EMERALD_GREEN: Palette = Palette {
    name: "Emerald Green",
    canvas: 0x071a16,
    surface: 0x0d251f,
    raised: 0x16352c,
    hover: 0x1f4a3b,
    ink: 0xe8f7ef,
    muted: 0xb0cebf,
    rule: 0x386052,
    accent: 0x83e4b5,
    link: 0x9becc8,
    focus: 0xc1ffe0,
    selected: 0x205040,
    primary_top: 0xa9f5ce,
    primary_bottom: 0x57c993,
    primary_ink: 0x0b251b,
    play: 0x6fd5a3,
    play_edge: 0xc1ffe0,
    alert_fill: 0x37262b,
    artwork: ExpansionArtwork::Dawntrail,
    artwork_tint: Some(0x12725748),
    ..DARK
};

const VIBRANT_ORANGE: Palette = Palette {
    name: "Vibrant Orange",
    canvas: 0x22130d,
    surface: 0x321d14,
    raised: 0x45291c,
    hover: 0x623b27,
    ink: 0xfff0e4,
    muted: 0xe0bea8,
    rule: 0x77523d,
    accent: 0xffb475,
    link: 0xffc892,
    focus: 0xffdfaf,
    selected: 0x643b25,
    primary_top: 0xffc887,
    primary_bottom: 0xff8b4d,
    primary_ink: 0x341708,
    play: 0xff9d5e,
    play_edge: 0xffdfaf,
    alert_fill: 0x47232a,
    artwork: ExpansionArtwork::Dawntrail,
    artwork_tint: Some(0xb94e183e),
    ..DARK
};

const AMETHYST: Palette = Palette {
    name: "Amethyst",
    canvas: 0x191125,
    surface: 0x271a38,
    raised: 0x36264c,
    hover: 0x4e366a,
    ink: 0xf5edff,
    muted: 0xcab9dc,
    rule: 0x65527b,
    accent: 0xd0aefa,
    link: 0xe2c7ff,
    focus: 0xf3ddff,
    selected: 0x4e3769,
    primary_top: 0xe4c9ff,
    primary_bottom: 0xb08ae8,
    primary_ink: 0x221331,
    play: 0xbb97ec,
    play_edge: 0xf3ddff,
    alert_fill: 0x432538,
    artwork: ExpansionArtwork::Shadowbringers,
    artwork_tint: Some(0x62358345),
    ..DARK
};

const CRIMSON: Palette = Palette {
    name: "Crimson",
    canvas: 0x221017,
    surface: 0x311720,
    raised: 0x46202d,
    hover: 0x623040,
    ink: 0xffedf0,
    muted: 0xe0b8c1,
    rule: 0x744853,
    accent: 0xffa7b5,
    link: 0xffbdc9,
    focus: 0xffd8e2,
    selected: 0x663142,
    primary_top: 0xffc1cb,
    primary_bottom: 0xed8199,
    primary_ink: 0x340f1d,
    play: 0xf091a6,
    play_edge: 0xffd8e2,
    alert_fill: 0x4d2423,
    artwork: ExpansionArtwork::Shadowbringers,
    artwork_tint: Some(0x98253b45),
    ..DARK
};
