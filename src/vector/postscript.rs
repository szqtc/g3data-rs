//! Render the first PostScript page with stet's embedded fonts and resources.
use std::{path::Path, time::Duration};

pub fn render(source: &Path, dpi: f32) -> Result<image::RgbaImage, String> {
    let data = std::fs::read(source).map_err(|e| format!("could not read the file: {e}"))?;
    render_bytes(&data, dpi)
}

fn render_bytes(data: &[u8], dpi: f32) -> Result<image::RgbaImage, String> {
    if !dpi.is_finite() || dpi <= 0.0 {
        return Err("invalid PostScript resolution".into());
    }
    // PostScript is executable. Each document gets a fresh interpreter with
    // no host file access, a deadline and a separate PostScript VM budget.
    stet::deny_host_access();
    let mut ps = stet::Interpreter::builder()
        .safer()
        .suppress_output()
        // stet 0.13 exposes EPS execution failures via last_error only
        // in this mode. Never accept the partial page as a valid plot.
        .keep_partial_pages()
        .build();
    let ctx = ps.context();
    ctx.page_filter = Some([1].into());
    ctx.max_local_vm = 128 * 1024 * 1024;
    ctx.set_timeout(Some(Duration::from_secs(5)));

    // Inspect the page before allocating a raster, even for an EPS whose
    // bounding box is supplied by the document itself.
    let pages = ps
        .render_to_display_list(data, dpi.into())
        .map_err(|e| format!("PostScript interpretation failed: {e}"))?;
    if let Some(error) = ps.last_error() {
        return Err(format!("incomplete PostScript page: {error}"));
    }
    let page = pages
        .into_iter()
        .next()
        .ok_or("no PostScript page was produced")?;
    let (w, h) = (page.width, page.height);
    if w == 0 || h == 0 || w.max(h) > 16_000 || u64::from(w) * u64::from(h) > 64_000_000 {
        return Err(format!("unsupported PostScript page dimensions: {w}x{h}"));
    }
    let icc = stet::build_icc_cache_for_list(&page.display_list, None, false);
    let pixels = stet::render_to_rgba(&page.display_list, w, h, page.dpi, Some(&icc), false);
    image::RgbaImage::from_raw(w, h, pixels).ok_or_else(|| "invalid PostScript pixel buffer".into())
}

#[cfg(test)]
mod tests {

    #[test]
    fn matplotlib_eps_uses_the_offset_box_and_draws_colored_data() {
        let data = include_bytes!("../../tests/fixtures/example_figure.eps");
        let image = super::render_bytes(data, 150.).unwrap();
        assert_eq!(image.dimensions(), (1050, 600));
        let red = image.get_pixel(205, 201).0;
        assert!(red[0] > 180 && red[1] < 90 && red[2] < 90, "{red:?}");
        assert_eq!(image.get_pixel(0, 0).0, [255; 4]);
    }

    #[test]
    fn ps_uses_only_the_first_page() {
        let data = b"%!PS\n1 0 0 setrgbcolor clippath fill showpage\n0 0 1 setrgbcolor clippath fill showpage";
        let image = super::render_bytes(data, 72.).unwrap();
        assert_eq!(image.get_pixel(10, 10).0, [255, 0, 0, 255]);
    }

    #[test]
    fn errors_and_empty_jobs_allow_fallback() {
        assert!(super::render_bytes(b"%!PS\ninvalidOperator", 150.).is_err());
        assert!(super::render_bytes(b"%!PS\n", 150.).is_err());
        let partial = b"%!PS-Adobe-3.0 EPSF-3.0\n%%BoundingBox: 0 0 72 72\n0 0 10 10 rectfill invalidOperator";
        assert!(super::render_bytes(partial, 72.).is_err());
    }
}
