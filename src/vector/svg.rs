//! SVG rendering and system font selection.
use super::{rgba_page, SVG_INCHES};
use std::path::Path;

/// Rasterise an SVG in-process with `resvg`/`usvg`.
///
/// The width comes from the requested density exactly like the
/// `rsvg-convert -w {svg_width}` call it replaced, so zooming in still produces
/// more pixels instead of stretching the first bitmap.
pub(super) fn render(source: &Path, dpi: f32) -> Result<image::DynamicImage, String> {
    let data =
        std::fs::read(source).map_err(|error| format!("could not read the file: {error}"))?;
    let tree = resvg::usvg::Tree::from_data(&data, &svg_options())
        .map_err(|error| format!("the SVG could not be parsed: {error}"))?;

    let size = tree.size();
    if !(size.width() > 0.0 && size.height() > 0.0) {
        return Err("the SVG has no drawing area".to_string());
    }

    let width = (dpi * SVG_INCHES).max(1.0);
    let scale = width / size.width();
    let height = size.height() * scale;

    let mut pixmap = new_pixmap(width, height)?;
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    // tiny-skia stores premultiplied colors. Use the same conversion as
    // its PNG encoder, consuming the original allocation instead of a clone.
    rgba_page(pixmap.width(), pixmap.height(), pixmap.take_demultiplied())
}

/// Parsing options for SVG, with the machine's fonts made available.
///
/// `usvg::Options::default()` carries an **empty** font database: the
/// `system-fonts` feature only compiles the loader into `fontdb`, it does not
/// call it (the `usvg` command line tool does that itself, see its `main.rs`).
/// Text is laid out against that database, so a `<text>` element parsed without
/// it loses every glyph and the labels of a plot silently disappear.
///
/// Scanning the system font directories takes a few hundred milliseconds, which
/// is far too slow to repeat for every zoom re-render, so the database is built
/// once and shared through the `Arc` the options hold.
fn svg_options() -> resvg::usvg::Options<'static> {
    /// The database plus the family `Options::font_family` defaults to.
    type Fonts = (std::sync::Arc<resvg::usvg::fontdb::Database>, String);

    static SYSTEM_FONTS: std::sync::OnceLock<Fonts> = std::sync::OnceLock::new();

    let (fontdb, default_family) = SYSTEM_FONTS.get_or_init(|| {
        let mut fontdb = resvg::usvg::fontdb::Database::new();
        fontdb.load_system_fonts();
        let default_family = bind_generic_families(&mut fontdb);
        (std::sync::Arc::new(fontdb), default_family)
    });

    resvg::usvg::Options {
        // Text without its own `font-family` used to ask for Times New Roman,
        // which is not installed on a stock Linux box or a minimal container.
        font_family: default_family.clone(),
        fontdb: fontdb.clone(),
        ..Default::default()
    }
}

/// Families tried, in order, for each CSS generic font family.
///
/// The lists start with the fonts a desktop system actually ships (Segoe UI on
/// Windows, Helvetica/Arial on macOS, DejaVu on Linux) and end with the wider
/// families the same platforms fall back to.
const SANS_SERIF_PREFERENCES: &[&str] = &[
    "Segoe UI",
    "Helvetica Neue",
    "Helvetica",
    "Arial",
    "DejaVu Sans",
    "Liberation Sans",
    "Noto Sans",
    "Ubuntu",
    "Cantarell",
    "Nimbus Sans",
];

const SERIF_PREFERENCES: &[&str] = &[
    "Times New Roman",
    "Times",
    "Georgia",
    "DejaVu Serif",
    "Liberation Serif",
    "Noto Serif",
    "Nimbus Roman",
];

const MONOSPACE_PREFERENCES: &[&str] = &[
    "Consolas",
    "Menlo",
    "Monaco",
    "Cascadia Mono",
    "DejaVu Sans Mono",
    "Liberation Mono",
    "Courier New",
    "Noto Sans Mono",
];

/// Point the CSS generic families at fonts this machine really has.
///
/// `fontdb` resolves `sans-serif`, `serif` and `monospace` through three
/// configurable names whose defaults are the literal strings "sans-serif" and
/// friends ([`fontdb::Database::family_name`]). Nothing in the database is
/// called that, so a plot whose labels say
/// `font-family="Helvetica, Arial, sans-serif"` resolves to no font at all and
/// every glyph is dropped — which is what a minimal Ubuntu install (DejaVu only,
/// no Arial/Helvetica alias) does. fontconfig aliases are invisible here:
/// `load_system_fonts` scans directories, it does not read fontconfig rules.
///
/// Returns the family that text without any `font-family` should use.
fn bind_generic_families(fontdb: &mut resvg::usvg::fontdb::Database) -> String {
    let available: Vec<String> = fontdb
        .faces()
        .flat_map(|face| face.families.iter().map(|(name, _)| name.clone()))
        .collect();

    let first_of = |preferences: &[&str]| -> Option<String> {
        preferences
            .iter()
            .find(|preference| {
                available
                    .iter()
                    .any(|name| name.eq_ignore_ascii_case(preference))
            })
            .map(|preference| (*preference).to_string())
    };

    // Last resort: any installed family beats leaving text unrenderable.
    let any = || available.first().cloned();
    let sans_serif = first_of(SANS_SERIF_PREFERENCES).or_else(any);
    let serif = first_of(SERIF_PREFERENCES).or_else(|| sans_serif.clone());
    let monospace = first_of(MONOSPACE_PREFERENCES).or_else(|| sans_serif.clone());

    if let Some(family) = &sans_serif {
        fontdb.set_sans_serif_family(family);
    }
    if let Some(family) = &serif {
        fontdb.set_serif_family(family);
    }
    if let Some(family) = &monospace {
        fontdb.set_monospace_family(family);
    }
    serif.unwrap_or_default()
}

/// Allocate a pixmap for a possibly fractional size, rounded to whole pixels.
fn new_pixmap(width: f32, height: f32) -> Result<resvg::tiny_skia::Pixmap, String> {
    let width = width.round().clamp(1.0, 16_000.0) as u32;
    let height = height.round().clamp(1.0, 16_000.0) as u32;
    resvg::tiny_skia::Pixmap::new(width, height)
        .ok_or_else(|| format!("the page is too large to rasterise ({width}x{height})"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Zooming asks for a higher density; for a vector source that must mean
    /// more pixels rather than the same bitmap stretched.
    #[test]
    fn an_svg_renders_finer_at_a_higher_density() {
        let dir = std::env::temp_dir().join(format!("g3data-rs-svg-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("create a temporary directory");
        let svg = dir.join("plot.svg");
        std::fs::write(
            &svg,
            br#"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="50">
                  <rect width="100" height="50" fill="black"/>
                </svg>"#,
        )
        .expect("write the SVG");

        let coarse = render(&svg, 100.0).expect("render at 100 dpi");
        let (coarse_width, coarse_height) = (coarse.width(), coarse.height());
        let fine = render(&svg, 400.0).expect("render at 400 dpi");
        let (fine_width, fine_height) = (fine.width(), fine.height());

        assert!(fine_width > coarse_width, "{fine_width} <= {coarse_width}");
        assert!(fine_height > coarse_height);
        // The aspect ratio of the drawing is preserved.
        let ratio = f32::from(coarse_height as u16) / f32::from(coarse_width as u16);
        assert!((ratio - 0.5).abs() < 0.05, "aspect ratio {ratio} drifted");

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Text in an SVG has to be laid out against the machine's fonts.
    ///
    /// `usvg::Options::default()` ships an empty font database, and text parsed
    /// against it produces no glyphs at all — a plot whose tick labels are
    /// `<text>` would render as a bare frame. The `system-fonts` feature alone
    /// does not fix that; the loader has to be called.
    #[test]
    fn svg_text_is_drawn_with_system_fonts() {
        // A machine with no installed fonts cannot draw text either, and a CI
        // container may well be one. Probing with a throwaway database keeps
        // that case separate from the bug this test is about: if the system has
        // fonts but `svg_options()` still renders nothing, the database was
        // never wired up and the assertion below must fire.
        let mut probe = resvg::usvg::fontdb::Database::new();
        probe.load_system_fonts();
        if probe.is_empty() {
            return;
        }

        let dir = std::env::temp_dir().join(format!("g3data-rs-svgtext-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("create a temporary directory");
        let svg = dir.join("labels.svg");
        std::fs::write(
            &svg,
            br##"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="60">
                  <rect width="200" height="60" fill="white"/>
                  <text x="10" y="45" font-family="Helvetica, Arial, sans-serif"
                        font-size="40" fill="black">Ag</text>
                </svg>"##,
        )
        .expect("write the SVG");

        let raster = render(&svg, 96.0).expect("render the labelled SVG");
        let image = raster.into_rgba8();

        let dark = image
            .pixels()
            .filter(|pixel| {
                let [red, green, blue, alpha] = pixel.0;
                alpha > 0 && red < 96 && green < 96 && blue < 96
            })
            .count();

        assert!(dark > 200, "the text drew no glyphs ({dark} dark pixels)");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
