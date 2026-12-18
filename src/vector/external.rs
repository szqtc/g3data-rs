//! Discover and run external converters when a built-in renderer cannot handle a page.
use super::SVG_INCHES;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

pub(super) fn can_render_postscript() -> bool {
    static AVAILABLE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *AVAILABLE.get_or_init(|| {
        let path = converter_path();
        PS_CONVERTERS
            .iter()
            .any(|converter| find_program(converter.program, path.as_os_str()).is_some())
    })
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
    let system_dirs = windows_system_directories();
    for dir in std::env::split_paths(path) {
        for candidate in candidate_names(&dir, name) {
            // A converter must not be satisfied by a Windows utility that merely
            // shares its name; see `in_directories`.
            if in_directories(&candidate, &system_dirs) {
                continue;
            }
            if is_executable(&candidate) {
                return Some(candidate);
            }
        }
    }
    None
}

/// The directories holding Windows' own executables, empty on other platforms.
fn windows_system_directories() -> Vec<PathBuf> {
    let Some(root) = std::env::var_os("SystemRoot") else {
        return Vec::new();
    };
    let root = PathBuf::from(root);
    vec![root.clone(), root.join("System32"), root.join("SysWOW64")]
}

/// Whether `candidate` sits directly in one of `directories`.
///
/// Windows ships a `convert.exe` — the FAT-to-NTFS conversion utility — in
/// `%SystemRoot%\System32`, and that directory is on `PATH` for every process.
/// The ImageMagick 6 fallback in the converter tables is also called `convert`,
/// so without this guard an EPS/PS file is handed to the disk utility: it exits
/// with "invalid parameter", `ran_any` becomes true, and the reader is told
/// "this EPS document could not be rendered. The file may be damaged…" instead
/// of "no converter was found, install Ghostscript".
///
/// Only the three Windows directories are excluded: an ImageMagick installed in
/// its own folder (the normal case, found through `extra_paths()`), a portable
/// copy, or a custom prefix is still picked up.
///
/// The comparison ignores case because Windows paths do; a `PATH` written with
/// `c:\windows\system32` must match `C:\Windows\System32`.
fn in_directories(candidate: &Path, directories: &[PathBuf]) -> bool {
    if directories.is_empty() {
        return false;
    }
    let Some(parent) = candidate.parent() else {
        return false;
    };
    let parent = parent.to_string_lossy();
    directories
        .iter()
        .any(|directory| parent.eq_ignore_ascii_case(&directory.to_string_lossy()))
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
            "-png",
            "-singlefile",
            "-r",
            "{dpi}",
            "-f",
            "1",
            "-l",
            "1",
            "{in}",
            "{stem}",
        ],
    },
    Converter {
        program: "pdftoppm",
        args: &[
            "-png",
            "-singlefile",
            "-r",
            "{dpi}",
            "-f",
            "1",
            "-l",
            "1",
            "{in}",
            "{stem}",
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
        args: &[
            "-density",
            "{dpi}",
            "{in}",
            "-background",
            "white",
            "-flatten",
            "{out}",
        ],
    },
    Converter {
        program: "convert",
        args: &[
            "-density",
            "{dpi}",
            "{in}",
            "-background",
            "white",
            "-flatten",
            "{out}",
        ],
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
        args: &[
            "-density",
            "{dpi}",
            "-background",
            "white",
            "{in}",
            "-flatten",
            "{out}",
        ],
    },
    Converter {
        program: "convert",
        args: &[
            "-density",
            "{dpi}",
            "-background",
            "white",
            "{in}",
            "-flatten",
            "{out}",
        ],
    },
    Converter {
        program: "inkscape",
        args: &["--export-type=png", "--export-filename={out}", "{in}"],
    },
];

pub(super) fn render(
    source: &Path,
    ext: &str,
    dpi: f32,
    builtin_error: Option<&str>,
) -> Result<image::DynamicImage, String> {
    let (converters, hint) = match ext {
        "pdf" => (
            PDF_CONVERTERS,
            "install poppler (pdftocairo), MuPDF (mutool) or Ghostscript (gs)",
        ),
        "ps" | "eps" => (PS_CONVERTERS, "install Ghostscript (gs) or ImageMagick"),
        "svg" => (
            SVG_CONVERTERS,
            "install librsvg (rsvg-convert), ImageMagick or Inkscape",
        ),
        _ => return Err(super::unsupported(source)),
    };

    // Only the external converters get a temporary file: they are separate
    // programs that need a path to write to.
    let out = temp_path();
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

        // Do not fall back to `Command::new(name)` when the lookup failed: the
        // OS would resolve the bare name against `PATH` again, and on Windows
        // that is how `convert` reached `%SystemRoot%\System32\convert.exe` (the
        // FAT-to-NTFS utility). It ran, exited non-zero, and turned "no
        // converter is installed" into "this document could not be rendered".
        let Some(program) = find_program(converter.program, path.as_os_str()) else {
            continue;
        };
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
            // External tools still produce a temporary file. Close it before
            // removing it on Windows, including when decoding fails.
            let page = image::open(&out);
            let _ = std::fs::remove_file(&out);
            return page.map_err(|error| {
                format!(
                    "Error loading file '{}': the rendered page could not be read: {error}",
                    source.display()
                )
            });
        }
        // A converter that produced nothing must not leave a stub behind.
        let _ = std::fs::remove_file(&out);
    }

    let name = ext.to_ascii_uppercase();
    let mut message = failure_message(&name, source, ran_any, builtin_error, hint);
    // A stock Windows machine has neither poppler nor Ghostscript, and no distro
    // package manager to name them with; point at the one command that works.
    if cfg!(windows) && !converter_installed() {
        message.push_str(
            "\nOn Windows the quickest fix is Ghostscript, which handles both PDF and \
             EPS: winget install ArtifexSoftware.GhostScript",
        );
    }
    Err(message)
}

/// Whether any converter at all is installed for the vector formats.
///
/// Used only to decide whether to append the Windows install hint: telling
/// someone who already has Ghostscript to install it would be noise.
fn converter_installed() -> bool {
    const PROGRAMS: &[&str] = &[
        "pdftocairo",
        "pdftoppm",
        "mutool",
        "gs",
        "magick",
        "convert",
        "rsvg-convert",
        "inkscape",
    ];
    let path = converter_path();
    PROGRAMS
        .iter()
        .any(|program| find_program(program, path.as_os_str()).is_some())
}

/// The message for a vector document that produced no raster.
///
/// The built-in renderer's reason comes first whenever there is one. Reporting
/// only "no converter for PDF documents was found" sends the reader looking for
/// a converter when the actual answer is "this PDF uses a feature the built-in
/// renderer does not implement" — which is what a Windows machine without
/// poppler/Ghostscript always hits, because there the built-in renderer is the
/// only one that exists.
fn failure_message(
    name: &str,
    source: &Path,
    ran_any: bool,
    builtin_error: Option<&str>,
    hint: &str,
) -> String {
    let head = format!("Error loading file '{}': ", source.display());
    let tail = match (builtin_error, ran_any) {
        (Some(error), false) => format!(
            "the built-in {name} renderer could not handle this document ({error}), and no \
             external converter for {name} documents was found. To open it, {hint}."
        ),
        (Some(error), true) => format!(
            "the built-in {name} renderer could not handle this document ({error}), and the \
             installed converters could not render it either. The file may be damaged, or use \
             features they do not support."
        ),
        (None, false) => {
            format!("no converter for {name} documents was found. To open it, {hint}.")
        }
        (None, true) => format!(
            "this {name} document could not be rendered. The file may be damaged, or contain \
             features the installed converter does not support."
        ),
    };
    format!("{head}{tail}")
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

    use crate::vector::{postscript, rasterize, DPI};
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
        let dir = std::env::temp_dir().join(format!("g3data-rs-path-test-{}", std::process::id()));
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

    /// Windows ships `convert.exe` — the FAT-to-NTFS utility — in `System32`,
    /// which is on every `PATH`, while the ImageMagick 6 fallback in the
    /// converter tables has the same name. Handing an EPS file to the disk
    /// utility produces "this document could not be rendered" and hides the real
    /// reason (no Ghostscript installed).
    #[test]
    fn a_windows_system_utility_is_not_taken_for_a_converter() {
        let dirs = [
            PathBuf::from("C:/Windows"),
            PathBuf::from("C:/Windows/System32"),
            PathBuf::from("C:/Windows/SysWOW64"),
        ];
        // `PATH` may spell the directory in any case; Windows paths compare
        // case-insensitively.
        assert!(in_directories(
            Path::new("C:/Windows/System32/convert.exe"),
            &dirs
        ));
        assert!(in_directories(
            Path::new("c:/windows/system32/convert.exe"),
            &dirs
        ));
        assert!(in_directories(Path::new("C:/Windows/convert.exe"), &dirs));

        // A real ImageMagick, wherever it is installed, still gets through.
        assert!(!in_directories(
            Path::new("C:/Program Files/ImageMagick-7.1.1-Q16/convert.exe"),
            &dirs
        ));
        assert!(!in_directories(
            Path::new("C:/Tools/gs/bin/gswin64c.exe"),
            &dirs
        ));
        // No configured directories (every non-Windows host) rejects nothing.
        assert!(!in_directories(Path::new("/usr/bin/gs"), &[]));
    }

    /// On a real Windows host the disk utility must not be resolvable as the
    /// ImageMagick fallback, no matter what `PATH` the process inherited.
    #[cfg(windows)]
    #[test]
    fn the_windows_disk_utility_is_never_used_as_imagemagick() {
        let path = converter_path();
        if let Some(found) = find_program("convert", path.as_os_str()) {
            let text = found.to_string_lossy().to_ascii_lowercase();
            assert!(
                !text.contains("\\windows\\system32") && !text.contains("\\windows\\syswow64"),
                "the Windows disk utility was resolved as a converter: {found:?}"
            );
        }
    }

    /// A PDF the built-in renderer rejects has to say so: on Windows without
    /// poppler/Ghostscript it is the only renderer, so "no converter found"
    /// alone sends the reader looking in the wrong place.
    #[test]
    fn a_rejected_pdf_explains_the_built_in_renderer_first() {
        let message = failure_message(
            "PDF",
            Path::new("figure.pdf"),
            false,
            Some("the PDF could not be parsed: bad xref"),
            "install Ghostscript (gs)",
        );
        assert!(
            message.contains("built-in PDF renderer could not handle this document"),
            "{message}"
        );
        assert!(message.contains("bad xref"), "{message}");
        assert!(message.contains("install Ghostscript"), "{message}");
        assert!(!message.contains("may be damaged"), "{message}");
    }

    #[test]
    fn a_document_no_converter_ran_on_still_asks_for_one() {
        let message = failure_message(
            "EPS",
            Path::new("figure.eps"),
            false,
            None,
            "install Ghostscript (gs)",
        );
        assert!(
            message.contains("no converter for EPS documents was found"),
            "{message}"
        );
        assert!(message.contains("install Ghostscript"), "{message}");
    }

    #[test]
    fn a_failed_external_converter_keeps_the_damaged_file_wording() {
        let message = failure_message(
            "EPS",
            Path::new("figure.eps"),
            true,
            None,
            "install Ghostscript (gs)",
        );
        assert!(message.contains("could not be rendered"), "{message}");
        assert!(message.contains("may be damaged"), "{message}");
    }

    #[test]
    fn ghostscript_handles_a_job_rejected_by_stet() {
        if find_program("gs", &converter_path()).is_none() {
            return;
        }
        // Request a Ghostscript-specific job so reaching the external backend
        // is observable even on a machine where both renderers are installed.
        let path = std::env::temp_dir().join(format!("fallback-{}.eps", std::process::id()));
        std::fs::write(
            &path,
            b"%!PS-Adobe-3.0 EPSF-3.0\n%%BoundingBox: 0 0 72 36\n\
              currentpagedevice /OutputDevice get /png16m ne { unsupportedJob } if\n\
              1 0 0 setrgbcolor 0 0 72 36 rectfill showpage\n",
        )
        .unwrap();
        let rejected = postscript::render(&path, 72.).is_err();
        let page = rasterize(&path, 72.);
        std::fs::remove_file(path).unwrap();
        assert!(rejected);
        let image = page.unwrap().into_rgba8();
        assert_eq!(image.dimensions(), (72, 36));
        assert_eq!(image.get_pixel(10, 10).0, [255, 0, 0, 255]);
    }
}
