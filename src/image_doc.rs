//! Loading images and handing them to the renderer.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui::RenderImage;

use crate::model::LoadOptions;
use crate::vector;

/// An image that is being digitized.
pub struct ImageDoc {
    /// Source file, if there is one. A screenshot pasted from the clipboard
    /// lives only in memory, so it has no path to re-render from or to derive
    /// the default Save As directory from.
    pub path: Option<PathBuf>,
    /// File name shown in the title bar.
    pub name: String,
    /// Size of the (possibly rescaled) image, in image pixels.
    pub width: u32,
    pub height: u32,
    /// For a rasterised vector page: the resolution it was rendered at, which
    /// can be raised later without the source losing any detail.
    pub dpi: Option<f32>,
    pub render: Arc<RenderImage>,
}

/// Decode an image from disk, applying the `--width` / `--height` / `--scale`
/// options the same way `g3data_image_insert()` did.
///
/// PDF, PostScript/EPS and SVG files are first rasterised by [`vector`] — in
/// process with external converters as a fallback. Built-in renderers hand over their pixel buffers directly.
/// For those formats, `--scale` asks for that many times more pixels from the
/// renderer instead of stretching the bitmap afterwards, which is what keeps a
/// zoomed-in page sharp.
pub fn load(path: &Path, options: &LoadOptions) -> Result<ImageDoc, String> {
    let file_name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string());

    // `--width` / `--height` describe the final bitmap, so they keep the
    // ordinary resampling path; a plain scale factor only asks for detail.
    let vector_scale = if options.width.is_none() && options.height.is_none() {
        options
            .scale
            .filter(|scale| scale.is_finite() && *scale > 0.0)
            .unwrap_or(1.0) as f32
    } else {
        1.0
    };
    let dpi = (vector::is_vector(path)).then_some(vector::DPI * vector_scale);
    let decoded = if let Some(dpi) = dpi {
        vector::rasterize(path, dpi)?
    } else {
        image::ImageReader::open(path)
            .and_then(|reader| reader.with_guessed_format())
            .map_err(|error| format!("Error loading file '{}': {error}", path.display()))?
            .decode()
            .map_err(|error| format!("Error loading file '{}': {error}", path.display()))?
    };
    Ok(prepare(
        decoded,
        file_name,
        options,
        dpi,
        Some(path.to_path_buf()),
        vector_scale,
    ))
}

/// Decode an image that never touched the filesystem: a clipboard image or a
/// screenshot captured by a platform tool.
///
/// Screenshots are plain bitmaps, so `dpi` stays `None` (zooming in must not
/// try to re-render them) and there is no `path`. Everything downstream works
/// in image pixels and is unaware of the distinction.
pub fn from_bytes(
    bytes: &[u8],
    name: impl Into<String>,
    options: &LoadOptions,
) -> Result<ImageDoc, String> {
    let name = name.into();
    let decoded = image::load_from_memory(bytes)
        .map_err(|error| format!("Error decoding '{name}': {error}"))?;
    Ok(prepare(decoded, name, options, None, None, 1.0))
}

/// Shared pixel pipeline for files, clipboard images and rendered pages.
fn prepare(
    decoded: image::DynamicImage,
    name: String,
    options: &LoadOptions,
    dpi: Option<f32>,
    path: Option<PathBuf>,
    vector_scale: f32,
) -> ImageDoc {
    let has_alpha = decoded.color().has_alpha();
    let mut rgba = decoded.into_rgba8();
    let (mut width, mut height) = rgba.dimensions();

    // A graph scanned or exported with a transparent background would
    // otherwise show the grey viewport through it, which makes thin black
    // curves nearly invisible. Composite onto white first, before resealing the
    // image, so that the resampler never mixes in transparent pixels.
    if has_alpha {
        flatten_onto_white(&mut rgba);
    }

    // A vector page was already rendered at the requested size, so only an
    // explicit pixel size still needs resampling here.
    let resample = if vector_scale != 1.0 {
        None
    } else {
        options.resolve_scale(width, height)
    };

    if let Some(scale) = resample {
        if scale.is_finite() && scale > 0.0 && (scale - 1.0).abs() > f64::EPSILON {
            let scaled_width = ((width as f64 * scale).round() as u32).max(1);
            let scaled_height = ((height as f64 * scale).round() as u32).max(1);
            rgba = image::imageops::resize(
                &rgba,
                scaled_width,
                scaled_height,
                image::imageops::FilterType::Triangle,
            );
            width = scaled_width;
            height = scaled_height;
        }
    }

    // `RenderImage` takes BGRA — gpui's `assets.rs` documents it as "A cached
    // and processed image, in BGRA format", and both the Metal and the Blade
    // backends upload it to a BGRA8 texture. The `image` crate hands back RGBA,
    // so without this swap a red curve is drawn blue (and blue red), which is
    // easy to mistake for a rendering problem rather than a channel order one.
    for pixel in rgba.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }

    let render = Arc::new(RenderImage::new(vec![image::Frame::new(rgba)]));

    ImageDoc {
        path,
        name,
        width,
        height,
        dpi,
        render,
    }
}

/// Alpha-composite an RGBA image over an opaque white background.
///
/// Straight alpha is assumed, as produced by the `image` crate; the result is
/// fully opaque, which is what the digitizing canvas wants.
fn flatten_onto_white(image: &mut image::RgbaImage) {
    for pixel in image.pixels_mut() {
        let alpha = pixel[3] as u32;
        if alpha == 255 {
            continue;
        }
        if alpha == 0 {
            *pixel = image::Rgba([255, 255, 255, 255]);
            continue;
        }
        // Round-half-up division by 255: (c·a + 255·(255−a)) / 255.
        let blend = |channel: u8| -> u8 {
            let over = channel as u32 * alpha + 255 * (255 - alpha);
            ((over + 127) / 255) as u8
        };
        *pixel = image::Rgba([blend(pixel[0]), blend(pixel[1]), blend(pixel[2]), 255]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::ImageEncoder;

    #[test]
    fn svg_composites_translucent_color_once_before_bgra_conversion() {
        let path = std::env::temp_dir().join(format!("g3data-alpha-{}.svg", std::process::id()));
        std::fs::write(
            &path,
            br#"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="1">
                <rect width="2" height="1" fill="red" fill-opacity="0.5"/>
            </svg>"#,
        )
        .unwrap();
        let result = load(&path, &LoadOptions::default());
        std::fs::remove_file(path).unwrap();
        let doc = result.unwrap();
        let pixels = doc.render.as_bytes(0).unwrap();
        let center = (doc.height as usize / 2) * doc.width as usize * 4;
        let red = &pixels[center + 4..center + 8];
        assert!((127..=128).contains(&red[0]));
        assert_eq!(red, &[red[0], red[0], 255, 255]);
        assert_eq!(&pixels[center - 4..center], &[255; 4]);
    }

    #[test]
    fn flatten_replaces_transparent_pixels_with_white() {
        let mut image = image::RgbaImage::from_pixel(2, 1, image::Rgba([0, 0, 0, 0]));
        image.put_pixel(1, 0, image::Rgba([0, 0, 0, 128]));
        flatten_onto_white(&mut image);

        assert_eq!(image.get_pixel(0, 0).0, [255, 255, 255, 255]);
        // Half-transparent black over white is mid-grey, and now opaque.
        let blended = image.get_pixel(1, 0).0;
        assert_eq!(blended[3], 255);
        assert_eq!(blended[0], 127);
    }

    #[test]
    fn flatten_leaves_opaque_pixels_alone() {
        let mut image = image::RgbaImage::from_pixel(1, 1, image::Rgba([12, 34, 56, 255]));
        flatten_onto_white(&mut image);
        assert_eq!(image.get_pixel(0, 0).0, [12, 34, 56, 255]);
    }

    /// Encode a tiny RGBA PNG in memory the way a screenshot would arrive.
    fn png_bytes() -> Vec<u8> {
        let image = image::RgbaImage::from_pixel(3, 2, image::Rgba([10, 20, 30, 255]));
        let mut bytes = Vec::new();
        image::codecs::png::PngEncoder::new(&mut bytes)
            .write_image(
                image.as_raw(),
                image.width(),
                image.height(),
                image::ExtendedColorType::Rgba8,
            )
            .expect("encode test png");
        bytes
    }

    #[test]
    fn from_bytes_loads_a_memory_image_without_a_path() {
        let doc = from_bytes(&png_bytes(), "Screenshot", &LoadOptions::default())
            .expect("decode png from memory");
        assert_eq!((doc.width, doc.height), (3, 2));
        assert_eq!(doc.name, "Screenshot");
        assert_eq!(doc.path, None);
        assert_eq!(doc.dpi, None);
    }

    #[test]
    fn from_bytes_applies_the_scale_options() {
        let options = LoadOptions {
            width: Some(6),
            ..Default::default()
        };
        let doc = from_bytes(&png_bytes(), "Screenshot", &options).expect("decode and rescale");
        assert_eq!((doc.width, doc.height), (6, 4));
    }

    #[test]
    fn from_bytes_rejects_data_that_is_not_an_image() {
        let error = match from_bytes(b"not an image", "Screenshot", &LoadOptions::default()) {
            Ok(_) => panic!("garbage must be rejected"),
            Err(error) => error,
        };
        assert!(
            error.contains("Screenshot"),
            "error mentions the source: {error}"
        );
    }

    /// The renderer is handed BGRA, so a red source pixel must reach it as
    /// `00 00 ff` rather than `ff 00 00`; getting this wrong paints every
    /// image with red and blue swapped.
    #[test]
    fn pixels_reach_the_renderer_in_bgra_order() {
        let mut image = image::RgbaImage::from_pixel(2, 1, image::Rgba([255, 0, 0, 255]));
        image.put_pixel(1, 0, image::Rgba([0, 0, 255, 255]));
        let mut bytes = Vec::new();
        image::codecs::png::PngEncoder::new(&mut bytes)
            .write_image(
                image.as_raw(),
                image.width(),
                image.height(),
                image::ExtendedColorType::Rgba8,
            )
            .expect("encode test png");

        let doc = from_bytes(&bytes, "Colours", &LoadOptions::default()).expect("decode png");
        let pixels = doc.render.as_bytes(0).expect("one frame");
        assert_eq!(
            &pixels[0..4],
            [0, 0, 255, 255],
            "red became {:#?}",
            &pixels[0..4]
        );
        assert_eq!(
            &pixels[4..8],
            [255, 0, 0, 255],
            "blue became {:#?}",
            &pixels[4..8]
        );
    }
}
