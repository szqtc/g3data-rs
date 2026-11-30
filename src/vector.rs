//! Vector documents (PDF, PostScript/EPS, SVG) rasterised for digitizing.
//!
//! GPUI draws bitmaps, so a vector page has to be turned into pixels before the
//! control points can be placed. PDF and SVG are rendered in-process (`hayro`
//! and `resvg`), so a stock Windows install needs no external tools. A document
//! the built-in renderer rejects falls back to the first installed converter:
//!
//! * PDF: `pdftocairo` / `pdftoppm` (poppler), `mutool` (MuPDF), `gs`
//!   (Ghostscript), and on macOS the built-in `sips` as a last resort.
//! * PostScript / EPS: `gs`, then ImageMagick (`magick`). There is no pure-Rust
//!   PostScript interpreter, so these formats always need one of them.
//! * SVG: `rsvg-convert`, ImageMagick, then Inkscape.
//!
//! Only the first page is rendered: g3data digitizes one graph at a time, and
//! the original never handled multi-page documents either.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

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
/// PDF and SVG are rendered in-process and therefore always available; EPS/PS
/// needs an external interpreter (Ghostscript or ImageMagick), which a stock
/// Windows machine does not have. The answer is cached: the empty page asks for
/// it on every frame, and probing a dozen directories per frame is wasteful.
pub fn can_render_postscript() -> bool {
    static AVAILABLE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *AVAILABLE.get_or_init(|| {
        let path = converter_path();
        PS_CONVERTERS
            .iter()
            .any(|converter| find_program(converter.program, path.as_os_str()).is_some())
    })
}

fn extension(path: &Path) -> Option<String> {
    path.extension()
        .map(|ext| ext.to_string_lossy().to_ascii_lowercase())
        .filter(|ext| !ext.is_empty())
}

/// A PNG produced from a vector document. The temporary file is removed as
/// soon as the caller is done with it.
pub struct Raster {
    path: PathBuf,
}

impl Raster {
    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for Raster {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

struct Converter {
    program: &'static str,
    /// `{in}`, `{out}`, `{stem}`, `{dpi}` and `{svg_width}` are replaced with
    /// the real values.
    args: &'static [&'static str],
}

/// Install prefixes that a GUI app launched from Finder (or a Linux desktop
/// file) does not inherit in its `PATH`. Ghostscript installed by Homebrew
/// lives here, so without it the app would look past `gs` and silently settle
/// for the 72 dpi `sips` fallback. These are Unix paths; on Windows they simply
/// never resolve and are skipped by `find_program`.
const EXTRA_PATHS: &[&str] = &[
    "/opt/homebrew/bin",              // Homebrew on Apple Silicon
    "/usr/local/bin",                 // Homebrew on Intel Macs, manual installs
    "/opt/local/bin",                 // MacPorts
    "/home/linuxbrew/.linuxbrew/bin", // Linuxbrew
];

/// `EXTRA_PATHS` plus the directories Windows installers use.
///
/// Ghostscript installs into a versioned directory (`C:\Program Files\gs\
/// gs10.05.1\bin`) and ImageMagick into another one (`ImageMagick-7.1.1-Q16`),
/// so neither can be listed as a constant. Both are looked up at runtime; a
/// user who put them on `PATH` is covered either way.
fn extra_paths() -> Vec<PathBuf> {
    EXTRA_PATHS
        .iter()
        .map(PathBuf::from)
        .chain(windows_install_dirs())
        .collect()
}

/// Directories a Windows installer would create; empty everywhere else.
#[cfg(not(target_os = "windows"))]
fn windows_install_dirs() -> Vec<PathBuf> {
    Vec::new()
}

#[cfg(target_os = "windows")]
fn windows_install_dirs() -> Vec<PathBuf> {
    let mut found = Vec::new();
    let Some(program_files) = std::env::var_os("ProgramFiles") else {
        return found;
    };
    let program_files = PathBuf::from(program_files);

    // Ghostscript, one directory per release.
    if let Ok(entries) = std::fs::read_dir(program_files.join("gs")) {
        for entry in entries.flatten() {
            let bin = entry.path().join("bin");
            if bin.is_dir() {
                found.push(bin);
            }
        }
    }

    // ImageMagick ships `magick.exe` in its own `ImageMagick-<version>` folder.
    if let Ok(entries) = std::fs::read_dir(&program_files) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            if name.starts_with("imagemagick") && entry.path().is_dir() {
                found.push(entry.path());
            }
        }
    }

    found
}

/// The `PATH` used to look up converters, plus the prefixes above.
fn converter_path() -> OsString {
    let base = std::env::var_os("PATH").unwrap_or_default();
    extend_path(base.as_os_str())
}

/// Append the extra install prefixes to `base` using the platform's PATH
/// separator (`:` on Unix, `;` on Windows).
///
/// The result is both split here by `find_program` and exported to converter
/// subprocesses, so it has to be a real PATH. Hard-coding `:` glues the extras
/// onto the last entry on Windows and hands the child an unusable PATH;
/// `split_paths` / `join_paths` are platform-aware and quote entries that need
/// it. If an entry cannot be represented, keep the original PATH intact rather
/// than losing the user's installed converters.
fn extend_path(base: &OsStr) -> OsString {
    let mut dirs: Vec<PathBuf> = std::env::split_paths(base).collect();
    dirs.extend(extra_paths());
    std::env::join_paths(dirs).unwrap_or_else(|_| base.to_os_string())
}

/// Resolve a converter to an absolute path ourselves.
///
/// `Command::new("gs")` resolves the name against the *parent* process's
/// `PATH`, so setting `PATH` on the child command alone would not make a
/// Homebrew installation visible to a Finder-launched app.
///
/// The converter table spells programs the Unix way, so on Windows `gs` also
/// has to be looked up as `gs.exe`; without that every converter looks missing.
fn find_program(name: &str, path: &OsStr) -> Option<PathBuf> {
    for dir in std::env::split_paths(path) {
        for candidate in candidate_names(&dir, name) {
            if is_executable(&candidate) {
                return Some(candidate);
            }
        }
    }
    None
}

fn candidate_names(dir: &Path, name: &str) -> Vec<PathBuf> {
    candidate_names_for(dir, name, cfg!(windows))
}

/// Candidate file names for one converter in one directory.
///
/// Split from `candidate_names` so the Windows naming rules can be tested on
/// every host: Ghostscript for Windows installs `gswin64c.exe` /
/// `gswin32c.exe`, not `gs.exe`, so looking only for `gs.exe` silently loses
/// EPS support on a stock Windows install.
fn candidate_names_for(dir: &Path, name: &str, windows: bool) -> Vec<PathBuf> {
    let plain = dir.join(name);
    if !windows || Path::new(name).extension().is_some() {
        return vec![plain];
    }

    let mut names = vec![plain, dir.join(format!("{name}.exe"))];
    if name == "gs" {
        for alternative in ["gswin64c", "gswin32c"] {
            names.push(dir.join(format!("{alternative}.exe")));
        }
    }
    names
}

#[cfg(unix)]
fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path)
        .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn is_executable(path: &Path) -> bool {
    path.is_file()
}

const PDF_CONVERTERS: &[Converter] = &[
    Converter {
        program: "pdftocairo",
        args: &[
            "-png", "-singlefile", "-r", "{dpi}", "-f", "1", "-l", "1", "{in}", "{stem}",
        ],
    },
    Converter {
        program: "pdftoppm",
        args: &[
            "-png", "-singlefile", "-r", "{dpi}", "-f", "1", "-l", "1", "{in}", "{stem}",
        ],
    },
    Converter {
        program: "mutool",
        args: &["draw", "-q", "-r", "{dpi}", "-o", "{out}", "{in}", "1"],
    },
    Converter {
        program: "gs",
        args: &[
            "-q",
            "-dSAFER",
            "-dBATCH",
            "-dNOPAUSE",
            "-sDEVICE=png16m",
            "-r{dpi}",
            "-dFirstPage=1",
            "-dLastPage=1",
            "-sOutputFile={out}",
            "{in}",
        ],
    },
    // macOS ships sips, but it renders PDF at the page's own 72 dpi.
    Converter {
        program: "sips",
        args: &["-s", "format", "png", "{in}", "--out", "{out}"],
    },
];

const PS_CONVERTERS: &[Converter] = &[
    Converter {
        program: "gs",
        args: &[
            "-q",
            "-dSAFER",
            "-dBATCH",
            "-dNOPAUSE",
            "-sDEVICE=png16m",
            "-r{dpi}",
            "-dEPSCrop",
            "-dFirstPage=1",
            "-dLastPage=1",
            "-sOutputFile={out}",
            "{in}",
        ],
    },
    Converter {
        program: "magick",
        args: &["-density", "{dpi}", "{in}", "-background", "white", "-flatten", "{out}"],
    },
    Converter {
        program: "convert",
        args: &["-density", "{dpi}", "{in}", "-background", "white", "-flatten", "{out}"],
    },
    Converter {
        program: "sips",
        args: &["-s", "format", "png", "{in}", "--out", "{out}"],
    },
];

const SVG_CONVERTERS: &[Converter] = &[
    Converter {
        program: "rsvg-convert",
        args: &["-w", "{svg_width}", "-o", "{out}", "{in}"],
    },
    Converter {
        program: "magick",
        args: &["-density", "{dpi}", "-background", "white", "{in}", "-flatten", "{out}"],
    },
    Converter {
        program: "convert",
        args: &["-density", "{dpi}", "-background", "white", "{in}", "-flatten", "{out}"],
    },
    Converter {
        program: "inkscape",
        args: &["--export-type=png", "--export-filename={out}", "{in}"],
    },
];

/// Rasterise the first page of `source` into a temporary PNG at `dpi`.
pub fn rasterize(source: &Path, dpi: f32) -> Result<Raster, String> {
    let ext = extension(source).unwrap_or_default();
    let (converters, hint) = match ext.as_str() {
        "pdf" => (
            PDF_CONVERTERS,
            "install poppler (pdftocairo), MuPDF (mutool) or Ghostscript (gs)",
        ),
        "ps" | "eps" => (
            PS_CONVERTERS,
            "install Ghostscript (gs) or ImageMagick",
        ),
        "svg" => (
            SVG_CONVERTERS,
            "install librsvg (rsvg-convert), ImageMagick or Inkscape",
        ),
        _ => {
            return Err(format!(
                "Error loading file '{}': not a supported vector format",
                source.display()
            ));
        }
    };

    let out = temp_path();

    // In-process renderers first. They need nothing installed, and their output
    // tracks `dpi` the same way the external tools do, so a zoom re-render asks
    // for a sharper page either way. A failure here is not fatal: an external
    // converter may still handle a document the built-in one chokes on.
    let mut builtin_error: Option<String> = None;
    let builtin = if builtin_preferred() {
        match ext.as_str() {
            "pdf" => Some(render_pdf(source, dpi, &out)),
            "svg" => Some(render_svg(source, dpi, &out)),
            _ => None,
        }
    } else {
        None
    };
    match builtin {
        Some(Ok(())) => return Ok(Raster { path: out }),
        Some(Err(error)) => builtin_error = Some(error),
        None => {}
    }

    let stem = out.with_extension("");
    let path = converter_path();
    let mut ran_any = false;

    for converter in converters {
        // `sips` is a 72 dpi last resort. It must not mask an installed
        // converter that failed, which would hand back a blurry page with no
        // explanation; in that case the error below is more useful.
        if converter.program == "sips" && ran_any {
            continue;
        }

        let program = find_program(converter.program, path.as_os_str())
            .map(PathBuf::into_os_string)
            .unwrap_or_else(|| OsString::from(converter.program));
        let mut command = Command::new(&program);
        // Also pass the extended PATH on: some converters delegate to others.
        command.env("PATH", &path);
        for arg in converter.args {
            command.arg(resolve_arg(arg, source, &out, &stem, dpi));
        }

        let status = command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();

        // `Err` means the program is not installed; `Ok` means it ran but the
        // document could not be turned into an image.
        let usable = match &status {
            Ok(status) => {
                ran_any = true;
                status.success() && std::fs::metadata(&out).is_ok_and(|meta| meta.len() > 0)
            }
            Err(_) => false,
        };

        if usable {
            return Ok(Raster { path: out });
        }
        // A converter that produced nothing must not leave a stub behind.
        let _ = std::fs::remove_file(&out);
    }

    let name = ext.to_ascii_uppercase();
    let mut message = if ran_any {
        format!(
            "Error loading file '{}': this {} document could not be rendered. The file may be damaged, or contain features the installed converter does not support.",
            source.display(),
            name
        )
    } else {
        format!(
            "Error loading file '{}': no converter for {} documents was found. To open it, {}.",
            source.display(),
            name,
            hint
        )
    };
    if let Some(error) = builtin_error {
        message.push_str(&format!("\nThe built-in renderer reported: {error}"));
    }
    Err(message)
}

/// Whether the in-process renderers should be tried before the external ones.
///
/// `G3DATA_VECTOR=external` skips them, which is how the macOS baseline was
/// produced (poppler / `rsvg-convert`) and makes it possible to compare the two
/// renderers on the same document without rebuilding.
fn builtin_preferred() -> bool {
    !matches!(std::env::var("G3DATA_VECTOR").as_deref(), Ok("external"))
}

/// Rasterise an SVG in-process with `resvg`/`usvg`.
///
/// The width comes from the requested density exactly like the
/// `rsvg-convert -w {svg_width}` call it replaced, so zooming in still produces
/// more pixels instead of stretching the first bitmap.
fn render_svg(source: &Path, dpi: f32, out: &Path) -> Result<(), String> {
    let data = std::fs::read(source).map_err(|error| format!("could not read the file: {error}"))?;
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
    pixmap
        .save_png(out)
        .map_err(|error| format!("the rendered page could not be written: {error}"))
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
    static SYSTEM_FONTS: std::sync::OnceLock<std::sync::Arc<resvg::usvg::fontdb::Database>> =
        std::sync::OnceLock::new();

    let fontdb = SYSTEM_FONTS.get_or_init(|| {
        let mut fontdb = resvg::usvg::fontdb::Database::new();
        fontdb.load_system_fonts();
        std::sync::Arc::new(fontdb)
    });

    resvg::usvg::Options {
        fontdb: fontdb.clone(),
        ..Default::default()
    }
}

/// Rasterise the first page of a PDF in-process with `hayro`.
///
/// PDF user space is 72 dpi, so the requested density becomes a plain scale
/// factor. The page is painted on white: the digitized graph is a printed
/// figure, and a transparent background would only be flattened to white later.
fn render_pdf(source: &Path, dpi: f32, out: &Path) -> Result<(), String> {
    use hayro::hayro_interpret::InterpreterSettings;
    use hayro::hayro_syntax::Pdf;
    use hayro::vello_cpu::color::palette::css::WHITE;
    use hayro::{render, PixmapSettings, RenderCache, RenderSettings};

    let data = std::fs::read(source).map_err(|error| format!("could not read the file: {error}"))?;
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
    let png = pixmap
        .into_png()
        .map_err(|error| format!("the rendered page could not be encoded: {error}"))?;
    std::fs::write(out, png).map_err(|error| format!("the rendered page could not be written: {error}"))
}

/// Allocate a pixmap for a possibly fractional size, rounded to whole pixels.
fn new_pixmap(width: f32, height: f32) -> Result<resvg::tiny_skia::Pixmap, String> {
    let width = width.round().clamp(1.0, 16_000.0) as u32;
    let height = height.round().clamp(1.0, 16_000.0) as u32;
    resvg::tiny_skia::Pixmap::new(width, height)
        .ok_or_else(|| format!("the page is too large to rasterise ({width}x{height})"))
}

/// Fill in the placeholders of one converter argument.
///
/// A placeholder is not always the whole argument: Ghostscript wants the
/// resolution glued to the flag (`-r400`, a detached `-r 400` is an error) and
/// the output file glued to the switch (`-sOutputFile=/tmp/x.png`). Substituting
/// only exact matches leaves such an argument pointing at a file literally named
/// `{out}`, which the converter creates happily — so the real output never
/// appears and the next converter gets a turn.
fn resolve_arg(arg: &str, source: &Path, out: &Path, stem: &Path, dpi: f32) -> OsString {
    match arg {
        "{in}" => source.as_os_str().to_owned(),
        "{out}" => out.as_os_str().to_owned(),
        "{stem}" => stem.as_os_str().to_owned(),
        template => OsString::from(
            template
                .replace("{in}", &source.to_string_lossy())
                .replace("{out}", &out.to_string_lossy())
                .replace("{stem}", &stem.to_string_lossy())
                .replace("{dpi}", &format!("{dpi:.0}"))
                .replace("{svg_width}", &format!("{:.0}", dpi * SVG_INCHES)),
        ),
    }
}

/// A unique path in the temporary directory for one rendered page.
fn temp_path() -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let count = COUNTER.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    std::env::temp_dir().join(format!("g3data-rs-{pid}-{count}.png"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognises_vector_extensions() {
        for name in ["a.pdf", "a.PDF", "b.eps", "b.EPS", "c.ps", "d.svg", "dir/e.fig.svg"] {
            assert!(is_vector(Path::new(name)), "{name} should be a vector file");
        }
        for name in ["a.png", "a.jpg", "a", "a.pdf.png", ".pdf"] {
            assert!(!is_vector(Path::new(name)), "{name} should not be a vector file");
        }
    }

    #[test]
    fn resolution_is_substituted_inside_and_outside_arguments() {
        let source = Path::new("figure.pdf");
        let out = Path::new("/tmp/out.png");
        let stem = Path::new("/tmp/out");

        // Ghostscript rejects a detached `-r 400`, so the glued form matters.
        assert_eq!(
            resolve_arg("-r{dpi}", source, out, stem, 400.0),
            OsString::from("-r400")
        );
        assert_eq!(
            resolve_arg("-r{dpi}", source, out, stem, 1020.4),
            OsString::from("-r1020")
        );
        assert_eq!(
            resolve_arg("{dpi}", source, out, stem, 400.0),
            OsString::from("400")
        );
        assert_eq!(
            resolve_arg("-density", source, out, stem, 400.0),
            OsString::from("-density")
        );
        assert_eq!(
            resolve_arg("{in}", source, out, stem, 400.0),
            OsString::from("figure.pdf")
        );
        assert_eq!(
            resolve_arg("-sOutputFile={out}", source, out, stem, 400.0),
            OsString::from("-sOutputFile=/tmp/out.png")
        );
    }

    /// SVG has no DPI flag, so the density has to arrive as a pixel width.
    /// Without that conversion a zoom re-render would return the same bitmap.
    #[test]
    fn svg_width_tracks_the_requested_density() {
        let source = Path::new("figure.svg");
        let out = Path::new("/tmp/out.png");
        let stem = Path::new("/tmp/out");

        assert_eq!(
            resolve_arg("{svg_width}", source, out, stem, DPI),
            OsString::from("1200")
        );
        assert_eq!(
            resolve_arg("{svg_width}", source, out, stem, 300.0),
            OsString::from("2400")
        );
    }

    /// A Finder-launched app inherits almost no PATH; the prefixes have to be
    /// there or a Homebrew Ghostscript is invisible.
    #[test]
    fn converter_path_includes_the_common_install_prefixes() {
        let path = converter_path().to_string_lossy().into_owned();
        for prefix in EXTRA_PATHS {
            assert!(path.contains(prefix), "{path} is missing {prefix}");
        }
    }

    /// The string is both split here and exported to child processes, so every
    /// directory must survive a `split_paths` round trip as its own entry. A
    /// hard-coded `:` would merge the last original entry with the first extra
    /// on Windows, where the separator is `;`.
    #[test]
    fn extended_path_keeps_every_directory_separate() {
        let base = std::env::join_paths([PathBuf::from("first-dir"), PathBuf::from("second-dir")])
            .expect("plain directories join cleanly");
        let extended = extend_path(base.as_os_str());
        let entries: Vec<PathBuf> = std::env::split_paths(&extended).collect();
        assert_eq!(entries.len(), 2 + extra_paths().len());
        assert_eq!(entries[0], PathBuf::from("first-dir"));
        assert_eq!(entries[1], PathBuf::from("second-dir"));
        for prefix in EXTRA_PATHS {
            assert!(
                entries.iter().any(|entry| entry == Path::new(prefix)),
                "{prefix} is missing from {entries:?}"
            );
        }
    }

    #[test]
    fn find_program_resolves_against_the_supplied_path() {
        let dir = std::env::temp_dir().join(format!(
            "g3data-rs-path-test-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).expect("create a temporary directory");
        let tool = dir.join("gs");
        std::fs::write(&tool, b"#!/bin/sh\n").expect("create a fake converter");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&tool, std::fs::Permissions::from_mode(0o755))
                .expect("make the fake converter executable");
        }

        let path = OsString::from(&dir);
        assert_eq!(find_program("gs", path.as_os_str()), Some(tool.clone()));
        assert_eq!(find_program("mutool", path.as_os_str()), None);

        let _ = std::fs::remove_file(&tool);
        let _ = std::fs::remove_dir(&dir);
    }

    /// A placeholder that reaches a converter unresolved is silently written to
    /// a file literally called `{out}`, which makes the converter look like it
    /// succeeded while producing nothing usable.
    #[test]
    fn no_placeholder_survives_substitution() {
        let source = Path::new("figure.pdf");
        let out = Path::new("/tmp/out.png");
        let stem = Path::new("/tmp/out");

        for table in [PDF_CONVERTERS, PS_CONVERTERS, SVG_CONVERTERS] {
            for converter in table {
                for arg in converter.args {
                    let resolved = resolve_arg(arg, source, out, stem, DPI)
                        .to_string_lossy()
                        .into_owned();
                    assert!(
                        !resolved.contains('{'),
                        "{} would receive the unresolved argument {resolved}",
                        converter.program
                    );
                }
            }
        }
    }

    /// Ghostscript for Windows publishes console executables named
    /// `gswin64c.exe` / `gswin32c.exe`; a lookup that only appends `.exe` to
    /// `gs` would never find them.
    #[test]
    fn windows_ghostscript_uses_its_console_executable_names() {
        let dir = Path::new("C:/Program Files/gs/gs10.05.1/bin");
        let names = candidate_names_for(dir, "gs", true);
        for expected in ["gs", "gs.exe", "gswin64c.exe", "gswin32c.exe"] {
            assert!(
                names.contains(&dir.join(expected)),
                "{expected} is missing from {names:?}"
            );
        }

        let other = candidate_names_for(dir, "mutool", true);
        assert_eq!(other, vec![dir.join("mutool"), dir.join("mutool.exe")]);

        let unix = candidate_names_for(dir, "gs", false);
        assert_eq!(unix, vec![dir.join("gs")]);
    }

    #[test]
    fn rejects_unknown_format_with_a_clear_message() {
        let error = match rasterize(Path::new("drawing.tiff"), DPI) {
            Ok(_) => panic!("a TIFF file is not a vector document"),
            Err(error) => error,
        };
        assert!(error.contains("not a supported vector format"), "{error}");
    }

    fn rendered_size(path: &Path) -> (u32, u32) {
        let image = image::ImageReader::open(path)
            .expect("the raster is readable")
            .with_guessed_format()
            .expect("the format is sniffeable")
            .decode()
            .expect("the raster decodes");
        (image.width(), image.height())
    }

    /// The bundled example PDF has to render with nothing installed: that is
    /// the whole point of the in-process renderer.
    #[test]
    fn a_pdf_renders_without_an_external_converter() {
        let pdf = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests")
            .join("example_figure.pdf");
        let raster = rasterize(&pdf, DPI).expect("the built-in renderer handles the example PDF");
        let (width, height) = rendered_size(raster.path());
        assert!(width > 200 && height > 200, "{width}x{height} is too small");
    }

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

        let coarse = rasterize(&svg, 100.0).expect("render at 100 dpi");
        let (coarse_width, coarse_height) = rendered_size(coarse.path());
        let fine = rasterize(&svg, 400.0).expect("render at 400 dpi");
        let (fine_width, fine_height) = rendered_size(fine.path());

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

        let raster = rasterize(&svg, 96.0).expect("render the labelled SVG");
        let image = image::ImageReader::open(raster.path())
            .expect("the raster is readable")
            .with_guessed_format()
            .expect("the format is sniffeable")
            .decode()
            .expect("the raster decodes")
            .to_rgba8();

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

