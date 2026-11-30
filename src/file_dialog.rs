//! File dialogs when the XDG portal cannot show one.
//!
//! GPUI's Linux file picker goes through `org.freedesktop.portal.FileChooser`.
//! When the portal service or its backend is unavailable, the request can hang
//! without ever returning: a remote/X-forwarded session often starts
//! `xdg-desktop-portal-gtk` without a usable `DISPLAY`, so the backend exits
//! and the portal keeps waiting. The UI then looks dead after File ▸ Open.
//!
//! Sessions without a desktop marker (`XDG_CURRENT_DESKTOP`) use the helper
//! dialog up front; on desktop sessions the portal is tried first and
//! [`PORTAL_TIMEOUT`] covers a request that never answers. The helpers are
//! ordinary subprocesses and inherit the window's environment, so they work in
//! the same sessions where the portal backend cannot start.

/// How long to wait for the XDG portal before using a subprocess dialog.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub const PORTAL_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);

#[cfg(target_os = "linux")]
mod linux {
    use std::path::{Path, PathBuf};
    use std::process::{Command, Output};

    enum ToolError {
        Missing,
        Failed(String),
    }

    /// Whether `program` exists in PATH with the executable bit set.
    pub fn tool_available(program: &str) -> bool {
        use std::os::unix::fs::PermissionsExt;

        let Some(path) = std::env::var_os("PATH") else {
            return false;
        };
        std::env::split_paths(&path)
            .chain([PathBuf::from("/usr/bin"), PathBuf::from("/usr/local/bin")])
            .map(|dir| dir.join(program))
            .any(|candidate| {
                std::fs::metadata(candidate)
                    .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
            })
    }

    fn run(program: &str, args: &[String]) -> Result<Output, ToolError> {
        match Command::new(program).args(args).output() {
            Ok(output) => Ok(output),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Err(ToolError::Missing),
            Err(error) => Err(ToolError::Failed(format!(
                "could not start {program}: {error}"
            ))),
        }
    }

    fn interpret(program: &str, output: Output) -> Result<Option<String>, String> {
        if output.status.success() {
            let text = String::from_utf8_lossy(&output.stdout)
                .trim_end_matches(['\n', '\r'])
                .to_string();
            return Ok((!text.is_empty()).then_some(text));
        }
        if output.status.code() == Some(1) {
            // Both zenity and kdialog use 1 for "the user cancelled".
            return Ok(None);
        }
        let stderr = String::from_utf8_lossy(&output.stderr);
        Err(format!("{program} failed: {}", stderr.trim()))
    }

    fn try_tool(program: &str, args: &[String]) -> Result<Option<Option<String>>, String> {
        match run(program, args) {
            Ok(output) => interpret(program, output).map(Some),
            Err(ToolError::Missing) => Ok(None),
            Err(ToolError::Failed(error)) => Err(error),
        }
    }

    /// Open one or more files. `Ok(None)` means the user cancelled.
    pub fn open_paths(title: &str, multiple: bool) -> Result<Option<Vec<PathBuf>>, String> {
        let zenity_args = {
            let mut args = vec![
                "--file-selection".to_string(),
                format!("--title={title}"),
                "--separator=|".to_string(),
            ];
            if multiple {
                args.push("--multiple".to_string());
            }
            args
        };

        let (raw, separator) = match try_tool("zenity", &zenity_args)? {
            Some(result) => (result, '|'),
            None => {
                let start = std::env::var_os("HOME")
                    .map(PathBuf::from)
                    .filter(|path| path.is_dir())
                    .unwrap_or_else(|| PathBuf::from("."));
                let mut args = vec![
                    "--title".to_string(),
                    title.to_string(),
                    "--getopenfilename".to_string(),
                    start.display().to_string(),
                ];
                if multiple {
                    args.push("--multiple".to_string());
                    args.push("--separate-output".to_string());
                }
                match try_tool("kdialog", &args)? {
                    Some(result) => (result, '\n'),
                    None => {
                        return Err("No file dialog is available: neither zenity nor \
                                    kdialog is installed. Install one, or pass the \
                                    file on the command line."
                            .to_string());
                    }
                }
            }
        };

        let Some(raw) = raw else {
            return Ok(None);
        };
        let paths: Vec<PathBuf> = raw
            .split(separator)
            .map(str::trim)
            .filter(|part| !part.is_empty())
            .map(PathBuf::from)
            .collect();
        Ok((!paths.is_empty()).then_some(paths))
    }

    /// Pick a save path. `Ok(None)` means the user cancelled.
    pub fn save_path(
        title: &str,
        directory: &Path,
        suggested_name: Option<&str>,
    ) -> Result<Option<PathBuf>, String> {
        let mut initial = directory.to_path_buf();
        if let Some(name) = suggested_name {
            initial.push(name);
        }

        let zenity_args = vec![
            "--file-selection".to_string(),
            "--save".to_string(),
            "--confirm-overwrite".to_string(),
            format!("--title={title}"),
            format!("--filename={}", initial.display()),
        ];
        let raw = match try_tool("zenity", &zenity_args)? {
            Some(result) => result,
            None => {
                let args = vec![
                    "--title".to_string(),
                    title.to_string(),
                    "--getsavefilename".to_string(),
                    initial.display().to_string(),
                ];
                match try_tool("kdialog", &args)? {
                    Some(result) => result,
                    None => {
                        return Err("No save dialog is available: neither zenity nor \
                                    kdialog is installed. Install one, or set the path \
                                    from the command line."
                            .to_string());
                    }
                }
            }
        };
        Ok(raw.filter(|path| !path.is_empty()).map(PathBuf::from))
    }
}

/// Whether to use zenity/kdialog instead of the XDG portal up front.
///
/// A session without `XDG_CURRENT_DESKTOP` (SSH/X-forwarded terminal, bare X
/// server) often has no portal backend that can reach the display; the portal
/// request then blocks the executor and the timeout cannot even run. If a
/// helper dialog exists there, skip the portal entirely.
///
/// `G3DATA_FILE_DIALOG=fallback` forces the helpers and
/// `G3DATA_FILE_DIALOG=portal` forces the XDG portal.
#[cfg(target_os = "linux")]
pub fn prefer_fallback() -> bool {
    if let Ok(forced) = std::env::var("G3DATA_FILE_DIALOG") {
        match forced.as_str() {
            "portal" => return false,
            "fallback" | "zenity" | "kdialog" => return true,
            _ => {}
        }
    }

    let desktop_session =
        std::env::var_os("XDG_CURRENT_DESKTOP").is_some_and(|desktop| !desktop.is_empty());
    !desktop_session && (linux::tool_available("zenity") || linux::tool_available("kdialog"))
}

/// How long the platform dialog may take before the helper subprocess takes
/// over.
///
/// Only the Linux portal can leave a request unanswered forever. The native
/// macOS and Windows panels resolve when the user answers them, however long
/// that takes, so timing them out would show "the native file dialog did not
/// respond" while the panel is still open.
pub fn portal_timeout() -> Option<std::time::Duration> {
    #[cfg(target_os = "linux")]
    {
        Some(PORTAL_TIMEOUT)
    }
    #[cfg(not(target_os = "linux"))]
    {
        None
    }
}

/// Open one or more files. `Ok(None)` means the user cancelled.
#[cfg(target_os = "linux")]
pub fn open_paths(title: &str, multiple: bool) -> Result<Option<Vec<std::path::PathBuf>>, String> {
    linux::open_paths(title, multiple)
}

/// Pick a save path. `Ok(None)` means the user cancelled.
#[cfg(target_os = "linux")]
pub fn save_path(
    title: &str,
    directory: &std::path::Path,
    suggested_name: Option<&str>,
) -> Result<Option<std::path::PathBuf>, String> {
    linux::save_path(title, directory, suggested_name)
}

#[cfg(not(target_os = "linux"))]
pub fn prefer_fallback() -> bool {
    false
}

#[cfg(not(target_os = "linux"))]
pub fn open_paths(
    _title: &str,
    _multiple: bool,
) -> Result<Option<Vec<std::path::PathBuf>>, String> {
    Err("The native file dialog did not respond. Try again.".to_string())
}

#[cfg(not(target_os = "linux"))]
pub fn save_path(
    _title: &str,
    _directory: &std::path::Path,
    _suggested_name: Option<&str>,
) -> Result<Option<std::path::PathBuf>, String> {
    Err("The native save dialog did not respond. Try again.".to_string())
}
