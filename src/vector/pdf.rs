//! First-page PDF rendering with hayro.
use super::rgba_page;
use std::path::Path;

/// Rasterise the first page of a PDF in-process with `hayro`.
///
/// PDF user space is 72 dpi, so the requested density becomes a plain scale
/// factor. The page is painted on white: the digitized graph is a printed
/// figure, and a transparent background would only be flattened to white later.
pub(super) fn render(source: &Path, dpi: f32) -> Result<image::DynamicImage, String> {
    use hayro::hayro_interpret::InterpreterSettings;
    use hayro::hayro_syntax::Pdf;
    use hayro::vello_cpu::color::palette::css::WHITE;
    use hayro::{render, PixmapSettings, RenderCache, RenderSettings};

    let data =
        std::fs::read(source).map_err(|error| format!("could not read the file: {error}"))?;
    let pdf = Pdf::new(data).map_err(|error| format!("the PDF could not be parsed: {error:?}"))?;
    let page = pdf
        .pages()
        .first()
        .ok_or_else(|| "the PDF has no pages".to_string())?;

    // A huge poster at 10x would overflow the renderer's u16 dimensions.
    let (page_width, page_height) = page.render_dimensions();
    let limit = 16_000.0;
    let scale = (dpi / 72.0)
        .min(limit / page_width.max(1.0))
        .min(limit / page_height.max(1.0));

    let pixmap = render(
        page,
        &RenderCache::new(),
        &InterpreterSettings::default(),
        &RenderSettings::default(),
        &PixmapSettings {
            x_scale: scale,
            y_scale: scale,
            bg_color: WHITE,
        },
    );
    rgba_page(
        pixmap.width().into(),
        pixmap.height().into(),
        pixmap.take_rgba8(hayro::vello_cpu::peniko::ImageAlphaType::Alpha),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The bundled PDF must render in memory without external tools.
    #[test]
    fn a_pdf_renders_without_an_external_converter() {
        let pdf = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join("example_figure.pdf");
        let raster = render(&pdf, crate::vector::DPI)
            .expect("the built-in renderer handles the example PDF");
        let (width, height) = (raster.width(), raster.height());
        assert!(width > 200 && height > 200, "{width}x{height} is too small");
    }
}
