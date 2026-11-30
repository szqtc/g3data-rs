//! One-shot, region-select screen capture through the desktop's own UI.
//!
//! Only the *trigger* is platform-specific. Whatever the tool produces is
//! turned into image bytes and handed to `image_doc::from_bytes`, so the rest
//! of the program never needs to know whether an image came from a file, the
//! clipboard, or a screenshot. No screen-recording API, no overlay of our own,
//! and no new dependencies.

use std::path::PathBuf;

// `Path` is only used by the macOS launcher path and by the Linux/test helpers,
// so importing it unconditionally leaves an unused-import warning on Windows.
#[cfg(any(target_os = "macos", target_os = "linux", test))]
use std::path::Path;

/// What a capture run produced.
///
/// Each platform constructs only some of these variants: macOS uses the
/// clipboard, Linux uses bytes or a temporary file.
#[allow(dead_code)]
#[derive(Debug)]
pub enum Capture {
    /// The desktop tool put an image on the clipboard; read it from there.
    Clipboard,
    /// Raw image bytes, e.g. `flameshot gui -r` writing PNG to stdout.
    Bytes(Vec<u8>),
    /// A temporary PNG owned by the caller, which must delete it after use.
    File(PathBuf),
    /// The selection UI was dismissed.
    Cancelled,
}

/// Whether `capture()` can do anything on this platform.
///
/// Windows only has the fallback that explains how to take a screenshot by
/// hand, so the menu entry is greyed out and the shortcut is not bound there.
/// Linux is always reported as supported: the tools are optional and the error
/// message lists what to install, which is more useful than a dead menu entry
/// that cannot explain itself.
pub fn is_supported() -> bool {
    cfg!(any(target_os = "macos", target_os = "linux"))
}

#[cfg(target_os = "macos")]
pub fn capture() -> Result<Capture, String> {
    use std::process::Command;

    // A GUI .app is launched with a minimal PATH, so prefer the absolute path.
    let program = if Path::new("/usr/sbin/screencapture").is_file() {
        "/usr/sbin/screencapture"
    } else {
        "screencapture"
    };

    // -i interactive, -s selection only (window mode would include a title bar
    // and shadow), -c to the clipboard, -x without the shutter sound.
    let output = Command::new(program)
        .args(["-i", "-s", "-c", "-x"])
        .output()
        .map_err(|error| format!("Could not start screencapture: {error}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        // Esc (and most other ordinary cancellations) exits non-zero. Only a
        // message that actually mentions permissions is worth interrupting the
        // user for; everything else is a quiet "nothing was captured".
        let permission_issue = [
            "permission",
            "Screen Recording",
            "not authorized",
            "denied",
            "not allowed",
        ]
        .iter()
        .any(|needle| stderr.contains(needle));
        if !permission_issue {
            return Ok(Capture::Cancelled);
        }
        return Err(format!(
            "Screen capture failed: {stderr}\n\n\
             Check Screen Recording permission for g3data-rs in \
             System Settings > Privacy & Security."
        ));
    }
    Ok(Capture::Clipboard)
}

#[cfg(target_os = "linux")]
pub fn capture() -> Result<Capture, String> {
    use std::process::Command;

    // The Screenshot portal (`org.freedesktop.portal.Screenshot`) returns its
    // `uri` through a Request::Response signal, which would drag a D-Bus
    // client and an async runtime into this program. The desktop's own
    // screenshot tools are front ends for that same portal, so probing them
    // reaches the same UI with a plain subprocess and an exit status.
    //
    // Every tool writes to a file we name, or to stdout, so success is
    // unambiguous and the clipboard is left alone.
    enum Kind {
        ToFile(fn(&str) -> Vec<String>),
        Raw(&'static [&'static str]),
        GrimSlurp,
    }
    struct Tool {
        name: &'static str,
        kind: Kind,
    }
    let tools = vec![
        Tool {
            name: "gnome-screenshot",
            kind: Kind::ToFile(|file| vec!["-a".into(), "-f".into(), file.into()]),
        },
        Tool {
            name: "spectacle",
            kind: Kind::ToFile(|file| {
                vec!["-r".into(), "-b".into(), "-n".into(), "-o".into(), file.into()]
            }),
        },
        Tool {
            name: "flameshot",
            // -r sends raw PNG to stdout, -s accepts as soon as a region is
            // selected instead of waiting for the annotation toolbar.
            kind: Kind::Raw(&["gui", "-r", "-s"]),
        },
        Tool {
            name: "grim",
            kind: Kind::GrimSlurp,
        },
        Tool {
            name: "scrot",
            kind: Kind::ToFile(|file| vec!["-s".into(), file.into()]),
        },
        Tool {
            name: "maim",
            kind: Kind::ToFile(|file| vec!["-s".into(), file.into()]),
        },
    ];

    let file = temp_png_path();
    let file_arg = file.to_string_lossy().into_owned();
    let _ = std::fs::remove_file(&file);
    let mut last_error: Option<String> = None;

    for tool in &tools {
        let program = match find_program(tool.name) {
            Some(program) => program,
            None => continue,
        };

        // `grim` needs a region geometry from `slurp` first. Running the two
        // separately avoids a shell and its quoting rules.
        let output = match &tool.kind {
            Kind::GrimSlurp => {
                let (Some(slurp), Some(grim)) = (find_program("slurp"), find_program("grim"))
                else {
                    continue;
                };
                let selection = Command::new(slurp).output();
                let selection = match selection {
                    Ok(selection) => selection,
                    Err(_) => continue,
                };
                let geometry = String::from_utf8_lossy(&selection.stdout).trim().to_string();
                if !selection.status.success() || geometry.is_empty() {
                    return Ok(Capture::Cancelled);
                }
                match Command::new(grim)
                    .args(["-g", &geometry, &file_arg])
                    .output()
                {
                    Ok(output) => output,
                    Err(_) => continue,
                }
            }
            Kind::ToFile(args) => match Command::new(&program).args(args(&file_arg)).output() {
                Ok(output) => output,
                Err(_) => continue,
            },
            Kind::Raw(args) => match Command::new(&program).args(*args).output() {
                Ok(output) => output,
                Err(_) => continue,
            },
        };

        let raw = matches!(tool.kind, Kind::Raw(_));
        match interpret(tool.name, Run::from_output(output), raw, &file) {
            Ok(result) => return Ok(result),
            // Older/newer releases of a tool may not accept the flags above.
            // That is not the user's cancellation: try the next installed tool.
            Err(message) if is_incompatible_flag_error(&message) => {
                last_error = Some(message);
                continue;
            }
            Err(message) => return Err(message),
        }
    }

    let _ = std::fs::remove_file(&file);
    Err(last_error.unwrap_or_else(|| {
        "No supported screenshot tool was found. Install one of \
         gnome-screenshot, spectacle, flameshot, grim + slurp, scrot or maim; \
         or take a screenshot with your desktop shortcut and use \
         File > Paste Image."
            .to_string()
    }))
}

/// Whether a tool rejected our command-line flags rather than the capture
/// itself. Such a tool is unusable, but another installed one may work.
#[cfg(any(target_os = "linux", test))]
fn is_incompatible_flag_error(message: &str) -> bool {
    [
        "unrecognized option",
        "unknown option",
        "invalid option",
        "no such option",
        "unexpected argument",
    ]
    .iter()
    .any(|needle| message.to_ascii_lowercase().contains(needle))
}

/// What a converter process reported, reduced to the parts the classifier
/// looks at.
///
/// Keeping it a plain value instead of a `std::process::Output` is what lets
/// these tests run on every host: building a real `ExitStatus` needs a shell,
/// and Windows has no `sh`.
#[cfg(any(target_os = "linux", test))]
struct Run {
    success: bool,
    stdout: Vec<u8>,
    stderr: String,
}

#[cfg(any(target_os = "linux", test))]
impl Run {
    /// Only the Linux capture path builds a `Run` from a real process; the
    /// tests construct it field by field, so this is unused on other hosts.
    #[allow(dead_code)]
    fn from_output(output: std::process::Output) -> Self {
        Self {
            success: output.status.success(),
            stdout: output.stdout,
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        }
    }
}

/// Turn a tool's exit status into a capture result. A tool that could not be
/// started is handled by the caller, which moves on to the next one.
#[cfg(any(target_os = "linux", test))]
fn interpret(name: &str, run: Run, raw: bool, file: &Path) -> Result<Capture, String> {
    if !run.success {
        let stderr = run.stderr.trim();
        // A dismissed selection usually exits non-zero with no explanation.
        return if stderr.is_empty() {
            Ok(Capture::Cancelled)
        } else {
            Err(format!("{name} failed: {stderr}"))
        };
    }
    if raw {
        return if run.stdout.is_empty() {
            Ok(Capture::Cancelled)
        } else {
            Ok(Capture::Bytes(run.stdout))
        };
    }
    let exists = std::fs::metadata(file)
        .map(|meta| meta.is_file() && meta.len() > 0)
        .unwrap_or(false);
    Ok(if exists {
        Capture::File(file.to_path_buf())
    } else {
        Capture::Cancelled
    })
}

#[cfg(any(target_os = "linux", test))]
fn temp_png_path() -> PathBuf {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!(
        "g3data-capture-{}-{stamp}.png",
        std::process::id()
    ))
}

/// Resolve a helper against PATH plus the directories commonly missing from a
/// GUI application's environment (Homebrew, user installs, snaps).
#[cfg(target_os = "linux")]
fn find_program(name: &str) -> Option<PathBuf> {
    use std::os::unix::fs::PermissionsExt;

    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|path| std::env::split_paths(&path).collect())
        .unwrap_or_default();
    dirs.extend(
        [
            "/usr/bin",
            "/usr/local/bin",
            "/opt/homebrew/bin",
            "/snap/bin",
        ]
        .iter()
        .map(PathBuf::from),
    );
    if let Some(home) = std::env::var_os("HOME") {
        let home = PathBuf::from(home);
        dirs.push(home.join(".local").join("bin"));
        dirs.push(home.join("bin"));
    }

    dirs.iter().map(|dir| dir.join(name)).find(|candidate| {
        std::fs::metadata(candidate)
            .map(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
            .unwrap_or(false)
    })
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
pub fn capture() -> Result<Capture, String> {
    Err(
        "Screen capture is not supported on this platform. Take a screenshot \
         with the system shortcut, save it as a PNG, and use File > Open... \
         (or File > Paste Image)."
            .to_string(),
    )
}

/// The Linux result-classification logic is platform-independent, so it is
/// exercised on every host even though the tools themselves are Linux-only.
#[cfg(test)]
mod tests {
    use super::*;

    fn output(code: i32, stdout: Vec<u8>, stderr: &str) -> Run {
        Run {
            success: code == 0,
            stdout,
            stderr: stderr.to_string(),
        }
    }

    #[test]
    fn a_quiet_failure_is_a_cancellation() {
        let result = interpret("tool", output(1, vec![], ""), false, Path::new("/missing"))
            .expect("not an error");
        assert!(matches!(result, Capture::Cancelled));
    }

    #[test]
    fn a_loud_failure_is_reported() {
        let error = interpret(
            "spectacle",
            output(1, vec![], "permission denied"),
            false,
            Path::new("/missing"),
        )
        .expect_err("should report the failure");
        assert!(error.contains("spectacle") && error.contains("permission denied"));
    }

    #[test]
    fn raw_stdout_becomes_image_bytes() {
        let result = interpret("flameshot", output(0, vec![1, 2, 3], ""), true, Path::new("/missing"))
            .expect("decode stdout");
        match result {
            Capture::Bytes(bytes) => assert_eq!(bytes, vec![1, 2, 3]),
            _ => panic!("expected raw bytes"),
        }
    }

    #[test]
    fn a_written_file_is_returned_and_an_absent_one_is_a_cancellation() {
        let path = temp_png_path();
        std::fs::write(&path, b"png").expect("write temp png");
        let result = interpret("scrot", output(0, vec![], ""), false, &path).expect("file result");
        match result {
            Capture::File(found) => assert_eq!(found, path),
            _ => panic!("expected a file"),
        }
        std::fs::remove_file(&path).expect("clean up temp png");

        let cancelled = interpret("scrot", output(0, vec![], ""), false, &path)
            .expect("missing file is not an error");
        assert!(matches!(cancelled, Capture::Cancelled));
    }

    #[test]
    fn incompatible_flag_errors_are_recognised() {
        assert!(is_incompatible_flag_error(
            "gnome-screenshot failed: unrecognized option '-a'"
        ));
        assert!(is_incompatible_flag_error("scrot failed: Unknown option"));
        assert!(!is_incompatible_flag_error(
            "spectacle failed: permission denied"
        ));
    }
}
