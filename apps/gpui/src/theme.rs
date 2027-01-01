use aethergate_core::{Theme, artwork::Accent};
use gpui::{Global, Rgba, rgb, rgba};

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

pub const THEMES: [Theme; 3] = [Theme::Dark, Theme::Light, Theme::OledBlack];

/// The neutral colors of a theme, and the accent of the picture on screen.
#[derive(Clone, Copy)]
pub struct Palette {
    pub name: &'static str,
    pub canvas: u32,
    pub surface: u32,
    pub raised: u32,
    pub hover: u32,
    pub ink: u32,
    pub muted: u32,
    pub rule: u32,
    /// The News panel and its lines, as `0xRRGGBBAA`.
    panel: u32,
    panel_line: u32,
    pub online: u32,
    pub caution: u32,
    pub alert: u32,
    pub alert_fill: u32,
    /// Fills Play, and colors links, focus rings and the edges of selected controls.
    pub accent: u32,
    /// The fill of Play under the pointer.
    pub accent_hover: u32,
    /// Labels on the accent.
    pub accent_ink: u32,
    /// The fill of selected controls.
    pub selected: u32,
    /// The accent on the artwork. Only Light needs another one there.
    art_accent: u32,
}

/// The view that draws the window sets the palette for the ones it contains.
impl Global for Palette {}

impl Palette {
    /// A theme by itself. Its accent is still missing.
    pub fn neutral(theme: Theme) -> Self {
        match theme {
            Theme::Dark => DARK,
            Theme::Light => LIGHT,
            Theme::OledBlack => OLED_BLACK,
        }
    }

    /// A theme next to a picture with the given accent.
    pub fn new(theme: Theme, accent: Accent) -> Self {
        let mut palette = Self::neutral(theme);
        palette.art_accent = accent.dark;
        if palette.is_light() {
            palette.accent = accent.light;
            palette.accent_hover = mix(accent.light, 0x000000, 0.12);
        } else {
            palette.accent = accent.dark;
            palette.accent_hover = mix(accent.dark, 0xffffff, 0.16);
        }
        palette.selected = mix(palette.surface, palette.accent, 0.18);
        palette
    }

    /// The same colors for controls on the artwork, which stays dark in Light.
    pub fn on_art(&self) -> Self {
        Self {
            accent: self.art_accent,
            ..*self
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

    pub fn panel(&self) -> Rgba {
        rgba(self.panel)
    }

    pub fn panel_line(&self) -> Rgba {
        rgba(self.panel_line)
    }
}

pub const DARK: Palette = Palette {
    name: "Dark",
    canvas: 0x111113,
    surface: 0x18181b,
    raised: 0x232327,
    hover: 0x2c2c31,
    ink: 0xf4f4f5,
    muted: 0xbcbcc2,
    rule: 0x323234,
    panel: 0x111113e0,
    panel_line: 0xffffff24,
    online: 0x91d6b9,
    caution: 0xe8bc84,
    alert: 0xffbaa7,
    alert_fill: 0x3c232a,
    accent_ink: 0x141416,
    // `Palette::new` fills these in.
    accent: 0,
    accent_hover: 0,
    selected: 0,
    art_accent: 0,
};

const LIGHT: Palette = Palette {
    name: "Light",
    canvas: Accent::LIGHT_CANVAS,
    surface: 0xf9f8f3,
    raised: 0xecece7,
    hover: 0xe3ebef,
    ink: 0x152639,
    muted: 0x4c5d70,
    rule: 0xa9afb1,
    panel: 0xf6f5f0eb,
    panel_line: 0xa9afb1ba,
    online: 0x27684d,
    caution: 0x86543b,
    alert: 0x852f27,
    alert_fill: 0xf7e4e0,
    accent_ink: 0xffffff,
    ..DARK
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
    panel: 0x000000eb,
    panel_line: 0x414147ba,
    alert_fill: 0x29181d,
    ..DARK
};
