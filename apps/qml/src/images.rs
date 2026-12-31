//! QML sees opaque handles, never unvalidated image paths or arbitrary URLs. Qt shows the
//! pixels that these keep, without a copy of its own.
use std::{
    collections::HashMap,
    sync::{
        Arc, LazyLock, Mutex, Weak,
        atomic::{AtomicU64, Ordering},
    },
};

use crate::bridge::ffi;
use cxx_qt_lib::QImage;
use image::RgbaImage;

static NEXT: AtomicU64 = AtomicU64::new(1);
static STORE: LazyLock<Mutex<HashMap<u64, Weak<Entry>>>> = LazyLock::new(Default::default);

struct Entry {
    id: u64,
    pixels: QImage,
}

impl Drop for Entry {
    fn drop(&mut self) {
        STORE.lock().unwrap().remove(&self.id);
    }
}

#[derive(Clone)]
pub(crate) struct Image(Arc<Entry>);

impl Image {
    pub(crate) fn url(&self) -> String {
        format!("image://artwork/{}", self.0.id)
    }
}

/// Keep a decoded picture in the format that Qt draws. Call this on a worker.
pub(crate) fn put(pixels: RgbaImage) -> Image {
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let pixels = ffi::drawable(pixels.into());
    let entry = Arc::new(Entry { id, pixels });
    STORE.lock().unwrap().insert(id, Arc::downgrade(&entry));
    Image(entry)
}

// Qt calls this on its image loader thread too. Release the registry lock before
// dropping the last reference.
pub(super) fn pixels(id: u64) -> QImage {
    let entry = STORE.lock().unwrap().get(&id).and_then(Weak::upgrade);
    // The binding's own clone copies every pixel.
    entry.map(|e| ffi::share(&e.pixels)).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use cxx_qt_lib::QImageFormat;
    use image::Rgba;

    #[test]
    fn image_lifetime_follows_the_last_view_handle() {
        let image = put(RgbaImage::new(17, 3));
        let id = image.0.id;
        let second = image.clone();
        drop(image);
        assert_eq!(pixels(id).width(), 17);
        drop(second);
        assert!(pixels(id).is_null());
    }

    #[test]
    fn colors_survive_the_change_of_format() {
        let colors = [[10, 200, 30, 255], [200, 100, 0, 128], [9, 9, 9, 0]];
        let image = put(RgbaImage::from_fn(3, 1, |x, _| Rgba(colors[x as usize])));
        let shown = pixels(image.0.id);
        assert_eq!(shown.format(), QImageFormat::Format_ARGB32_Premultiplied);
        let color = |x| {
            let color = shown.pixel_color(x, 0);
            [color.red(), color.green(), color.blue(), color.alpha()]
        };
        assert_eq!(color(0), [10, 200, 30, 255]);
        let faint = color(1);
        assert!(faint[3] == 128 && faint[0].abs_diff(200) < 3 && faint[1].abs_diff(100) < 3);
        assert_eq!(color(2)[3], 0);
    }
}
