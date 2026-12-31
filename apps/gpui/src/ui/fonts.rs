//! The fonts in use. GPUI panics if it finds neither the font it is asked for nor one from
//! its own short list, so ask only for fonts that work.
use super::*;
use std::{
    panic::{AssertUnwindSafe, catch_unwind, set_hook, take_hook},
    sync::OnceLock,
};

const SANS: &str = if cfg!(windows) {
    "Segoe UI"
} else {
    "Noto Sans"
};
const SERIF: &str = if cfg!(windows) {
    "Georgia"
} else {
    "Liberation Serif"
};

static CHOSEN: OnceLock<Fonts> = OnceLock::new();

pub(crate) struct Fonts {
    pub sans: SharedString,
    pub serif: SharedString,
    /// The mockups' typefaces for Home and the header, or the two above.
    pub home_sans: SharedString,
    pub home_serif: SharedString,
}

/// Choose from the installed fonts before the first window opens. Without any usable font
/// there is nothing to draw.
pub(crate) fn choose(cx: &App) -> bool {
    let system = cx.text_system();
    let installed = system.all_font_names();
    // GPUI has no other way to ask whether a font can be drawn. Its panic is expected here.
    let hook = take_hook();
    set_hook(Box::new(|_| {}));
    let works = |name: &str| {
        let font = font(name.to_owned());
        catch_unwind(AssertUnwindSafe(|| system.resolve_font(&font))).is_ok()
    };
    let sans = pick(SANS, &installed, works);
    let serif = sans.as_ref().map(|sans| {
        if works(SERIF) {
            SERIF.into()
        } else {
            sans.clone()
        }
    });
    set_hook(hook);
    let (Some(sans), Some(serif)) = (sans, serif) else {
        return false;
    };
    let home = |wanted: &'static str, other: &SharedString| {
        if installed.iter().any(|name| name == wanted) {
            wanted.into()
        } else {
            other.clone()
        }
    };
    let _ = CHOSEN.set(Fonts {
        home_sans: home("Roboto", &sans),
        home_serif: home("Noto Serif", &serif),
        sans,
        serif,
    });
    true
}

pub(crate) fn chosen() -> &'static Fonts {
    CHOSEN.get_or_init(|| Fonts {
        sans: SANS.into(),
        serif: SERIF.into(),
        home_sans: SANS.into(),
        home_serif: SERIF.into(),
    })
}

/// The wanted font, or the plainest one that works.
fn pick(
    wanted: &'static str,
    installed: &[String],
    works: impl Fn(&str) -> bool,
) -> Option<SharedString> {
    if works(wanted) {
        return Some(wanted.into());
    }
    let mut others: Vec<_> = installed.iter().collect();
    others.sort_by_key(|name| (!name.contains("Sans"), name.contains("Mono"), name.len()));
    let other = others.into_iter().find(|name| works(name))?;
    Some(other.clone().into())
}

#[cfg(test)]
mod tests {
    use super::pick;

    #[test]
    fn a_missing_font_is_replaced_by_the_plainest_installed_one() {
        let installed = [
            "Liberation Mono",
            "Liberation Sans Narrow",
            "Liberation Serif",
            "Noto Sans Symbols",
            "Liberation Sans",
        ]
        .map(String::from);
        let pick = |usable: &[&str]| pick("Noto Sans", &installed, |name| usable.contains(&name));
        assert_eq!(
            pick(&["Noto Sans", "Liberation Sans"]).unwrap(),
            "Noto Sans"
        );
        let liberation = ["Liberation Mono", "Liberation Sans", "Liberation Serif"];
        assert_eq!(pick(&liberation).unwrap(), "Liberation Sans");
        assert_eq!(pick(&["Liberation Mono"]).unwrap(), "Liberation Mono");
        assert_eq!(pick(&[]), None);
    }
}
