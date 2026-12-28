//! Size-limited local artwork decoding. The caller owns the RGBA pixels.
use std::{io::BufReader, path::Path};

const MAX_ARTWORK_BYTES: u64 = 64 * 1024 * 1024;
const MAX_ARTWORK_EDGE: u32 = 8192;
const MAX_TEXTURE_EDGE: u32 = 4096;

pub fn load_custom(path: &Path) -> Result<image::RgbaImage, String> {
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
    Ok(image.into_rgba8())
}
