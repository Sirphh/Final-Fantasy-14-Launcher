//! The interface size setting. GPUI has no zoom of its own, so every length goes
//! through [`px`] and pages lay out in the room that is left at that size.

use std::cell::Cell;

use gpui::{Pixels, Size, Window};

/// The sizes on offer, in percent.
pub const SIZES: [(u16, &str); 4] = [(100, "100%"), (90, "90%"), (80, "80%"), (70, "70%")];

thread_local! {
    static ZOOM: Cell<f32> = const { Cell::new(1.) };
}

/// The current interface size, 1 at 100%.
pub fn zoom() -> f32 {
    ZOOM.get()
}

/// Use the saved size for this frame and return the window's room at that size.
pub fn apply(percent: u16, window: &mut Window) -> Size<f32> {
    let zoom = f32::from(percent.clamp(SIZES[3].0, SIZES[0].0)) / 100.;
    ZOOM.set(zoom);
    // GPUI's own spacing helpers follow the rem size.
    window.set_rem_size(gpui::px(16. * zoom));
    room(window)
}

/// The window's size in interface pixels.
pub fn room(window: &Window) -> Size<f32> {
    window.viewport_size().map(|edge| f32::from(edge) / zoom())
}

/// Build part of the interface at another size.
pub fn at<T>(zoom: f32, build: impl FnOnce() -> T) -> T {
    let previous = ZOOM.replace(zoom);
    let built = build();
    ZOOM.set(previous);
    built
}

/// A length at the current interface size. Lines stay at least a pixel thick.
pub fn px(length: f32) -> Pixels {
    let thinnest = length.abs().min(1.);
    gpui::px((length.abs() * zoom()).max(thinnest).copysign(length))
}

#[cfg(test)]
mod tests {
    use super::{at, px};

    #[test]
    fn lengths_follow_the_interface_size_and_lines_stay_visible() {
        for length in [-26., 0., 0.5, 1., 2.5, 300.] {
            assert_eq!(px(length), gpui::px(length));
        }
        at(0.7, || {
            assert_eq!(px(300.), gpui::px(300. * 0.7));
            assert_eq!(px(-26.), gpui::px(-26. * 0.7));
            assert_eq!((px(1.), px(-1.)), (gpui::px(1.), gpui::px(-1.)));
            assert_eq!(px(0.), gpui::px(0.));
        });
        assert_eq!(px(300.), gpui::px(300.));
    }
}
