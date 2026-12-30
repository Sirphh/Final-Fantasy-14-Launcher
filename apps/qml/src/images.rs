//! QML sees opaque handles, never unvalidated image paths or arbitrary URLs.
use std::{
    collections::HashMap,
    sync::{
        Arc, LazyLock, Mutex, Weak,
        atomic::{AtomicU64, Ordering},
    },
};

use cxx_qt_lib::QImage;
use image::RgbaImage;

static NEXT: AtomicU64 = AtomicU64::new(1);
static STORE: LazyLock<Mutex<HashMap<u64, Weak<Entry>>>> = LazyLock::new(Default::default);

struct Entry {
    id: u64,
    pixels: RgbaImage,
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

pub(crate) fn put(pixels: RgbaImage) -> Image {
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let entry = Arc::new(Entry { id, pixels });
    STORE.lock().unwrap().insert(id, Arc::downgrade(&entry));
    Image(entry)
}

// Qt calls this on its image loader thread. Release the registry lock before
// copying or dropping the last reference. Qt takes ownership of the copy.
pub(super) fn pixels(id: u64) -> QImage {
    let entry = STORE.lock().unwrap().get(&id).and_then(Weak::upgrade);
    entry
        .map(|e| QImage::from(e.pixels.clone()))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
