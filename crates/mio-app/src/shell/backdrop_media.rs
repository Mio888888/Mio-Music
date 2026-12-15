//! Pictures for the window background: a user's file or the cover of the song, decoded off the
//! interface thread into an image no bigger than a large display needs.
use gpui_kit::RenderImage;
use image::{DynamicImage, ImageReader, Limits};
use std::{io::Cursor, path::Path, sync::Arc};

/// Longest side kept of a picture; it is drawn to cover the window, so more is wasted memory.
const MAX_SIDE: u32 = 2560;
/// Larger files are not read.
const MAX_BYTES: u64 = 64 * 1024 * 1024;

fn decode(reader: ImageReader<impl std::io::BufRead + std::io::Seek>) -> Option<Arc<RenderImage>> {
    let mut reader = reader.with_guessed_format().ok()?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(16384);
    limits.max_image_height = Some(16384);
    limits.max_alloc = Some(1024 * 1024 * 1024);
    reader.limits(limits);
    Some(render(reader.decode().ok()?))
}

/// The picture of a file. An animated GIF shows its first frame.
pub(super) fn still(path: &Path) -> Option<Arc<RenderImage>> {
    if std::fs::metadata(path).ok()?.len() > MAX_BYTES {
        return None;
    }
    decode(ImageReader::open(path).ok()?)
}

/// The picture of an encoded cover.
pub(super) fn cover(bytes: &[u8]) -> Option<Arc<RenderImage>> {
    decode(ImageReader::new(Cursor::new(bytes)))
}

fn render(image: DynamicImage) -> Arc<RenderImage> {
    let image = if image.width().max(image.height()) > MAX_SIDE {
        image.resize(MAX_SIDE, MAX_SIDE, image::imageops::FilterType::Triangle)
    } else {
        image
    };
    let mut pixels = image.to_rgba8();
    // BGRA, as GPUI's render images expect.
    for pixel in pixels.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    Arc::new(RenderImage::new(vec![image::Frame::new(pixels)]))
}

/// A decoded video frame as a render image.
pub(super) fn frame(frame: super::backdrop_video::Frame) -> Option<Arc<RenderImage>> {
    let pixels = image::RgbaImage::from_raw(frame.width, frame.height, frame.bgra)?;
    Some(Arc::new(RenderImage::new(vec![image::Frame::new(pixels)])))
}
