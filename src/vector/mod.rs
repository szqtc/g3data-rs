//! Vector documents (PDF, PostScript/EPS, SVG) rasterised for digitizing.
//!
//! GPUI draws bitmaps, so a vector page has to be turned into pixels before the
//! control points can be placed. PDF, SVG and PostScript are rendered in-process
//! with `hayro`, `resvg` and `stet`, so a stock Windows install needs no external tools. A document
//! the built-in renderer rejects falls back to the first installed converter:
//!
//! * PDF: `pdftocairo` / `pdftoppm` (poppler), `mutool` (MuPDF), `gs`
//!   (Ghostscript), and on macOS the built-in `sips` as a last resort.
//! * PostScript / EPS: `gs`, then ImageMagick (`magick`).
//! * SVG: `rsvg-convert`, ImageMagick, then Inkscape.
//!
//! Only the first page is rendered: g3data digitizes one graph at a time, and
//! the original never handled multi-page documents either.

mod external;
mod pdf;
mod postscript;
mod svg;

use std::path::Path;

/// Vector formats handled here.
pub const EXTENSIONS: &[&str] = &["pdf", "ps", "eps", "svg"];

/// Default resolution requested from the converters.
///
/// Screen resolution rather than print resolution: the page opens in well under
/// a second and the decoded raster stays small, which leaves far more room for
/// the re-render that deep zoom depends on. An A4 page becomes 1240 × 1754
/// pixels (≈8.7 MB once decoded to RGBA).
///
/// Sharpness comes from zooming in: a vector source can be rendered again at
/// whatever density is needed, so `G3dataView::request_detail` asks for more as
/// soon as the raster is stretched past its own pixels. Rendering print quality
/// up front would just cost memory for pixels nobody has looked at yet.
pub const DPI: f32 = 150.0;

/// `rsvg-convert` takes a pixel width rather than a DPI, so the requested
/// density is turned into a width by assuming an 8-inch drawing. That keeps SVG
/// on the same footing as the page formats, including the zoom re-renders.
const SVG_INCHES: f32 = 8.0;

pub fn is_vector(path: &Path) -> bool {
    extension(path).is_some_and(|ext| EXTENSIONS.contains(&ext.as_str()))
}

/// Whether this machine can rasterise PostScript/EPS right now.
///
/// Only external-only mode needs to probe the converter search path.
pub fn can_render_postscript() -> bool {
    builtin_preferred() || external::can_render_postscript()
}

fn extension(path: &Path) -> Option<String> {
    path.extension()
        .map(|ext| ext.to_string_lossy().to_ascii_lowercase())
        .filter(|ext| !ext.is_empty())
}

/// Take ownership of the renderer's straight-alpha buffer without copying it.
fn rgba_page(width: u32, height: u32, pixels: Vec<u8>) -> Result<image::DynamicImage, String> {
    image::RgbaImage::from_raw(width, height, pixels)
        .map(image::DynamicImage::ImageRgba8)
        .ok_or_else(|| "the renderer returned an incomplete pixel buffer".to_string())
}

/// Rasterise the first page of `source` at `dpi`.
pub fn rasterize(source: &Path, dpi: f32) -> Result<image::DynamicImage, String> {
    let ext = extension(source).unwrap_or_default();
    let builtin_error = if builtin_preferred() {
        let result = match ext.as_str() {
            "pdf" => pdf::render(source, dpi),
            "svg" => svg::render(source, dpi),
            "eps" | "ps" => postscript::render(source, dpi).map(image::DynamicImage::ImageRgba8),
            _ => return Err(unsupported(source)),
        };
        match result {
            Ok(page) => return Ok(page),
            Err(error) => Some(error),
        }
    } else {
        None
    };
    external::render(source, &ext, dpi, builtin_error.as_deref())
}

fn unsupported(source: &Path) -> String {
    format!(
        "Error loading file '{}': not a supported vector format",
        source.display()
    )
}

/// Whether the in-process renderers should be tried before the external ones.
///
/// `G3DATA_VECTOR=external` skips them, which is how the macOS baseline was
/// produced (poppler / `rsvg-convert`) and makes it possible to compare the two
/// renderers on the same document without rebuilding.
fn builtin_preferred() -> bool {
    !matches!(std::env::var("G3DATA_VECTOR").as_deref(), Ok("external"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognises_vector_extensions() {
        for name in [
            "a.pdf",
            "a.PDF",
            "b.eps",
            "b.EPS",
            "c.ps",
            "d.svg",
            "dir/e.fig.svg",
        ] {
            assert!(is_vector(Path::new(name)), "{name} should be a vector file");
        }
        for name in ["a.png", "a.jpg", "a", "a.pdf.png", ".pdf"] {
            assert!(
                !is_vector(Path::new(name)),
                "{name} should not be a vector file"
            );
        }
    }

    #[test]
    fn rejects_unknown_format_with_a_clear_message() {
        let error = match rasterize(Path::new("drawing.tiff"), DPI) {
            Ok(_) => panic!("a TIFF file is not a vector document"),
            Err(error) => error,
        };
        assert!(error.contains("not a supported vector format"), "{error}");
    }

    /// In-process rendering must work even without a writable temp directory.
    #[test]
    fn the_in_process_renderers_write_no_temporary_file() {
        let pdf = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join("example_figure.pdf");
        let prefix = format!("g3data-rs-{}-", std::process::id());
        let leftovers = || {
            std::fs::read_dir(std::env::temp_dir())
                .map(|entries| {
                    entries
                        .flatten()
                        .filter(|entry| entry.file_name().to_string_lossy().starts_with(&prefix))
                        .count()
                })
                .unwrap_or(0)
        };
        let before = leftovers();
        rasterize(&pdf, DPI).expect("the example PDF renders");
        assert_eq!(
            leftovers(),
            before,
            "rasterising a PDF must not leave a g3data-rs-* file in the temp directory"
        );
    }
}
