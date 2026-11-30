//! Embed the application icon and version information into the executable.
//!
//! A Rust binary gets neither by default: Explorer and the taskbar show the
//! generic Rust icon, and the Properties page has no version tab. Both are
//! generated here because the version strings come from the package metadata.
//!
//! The application *manifest* is deliberately not added: `gpui-pre` enables its
//! `windows-manifest` feature by default and links `gpui.lib`, which already
//! carries a manifest — asInvoker, Common-Controls 6, `PerMonitorV2` DPI
//! awareness and the Windows 10 `supportedOS` entry. A second manifest with the
//! same resource id is a link error (`CVTRES: fatal error CVT1100: duplicate
//! resource ... type MANIFEST, name 1`), so the executable keeps gpui's.
//!
//! Everything is gated on the *target* platform (`CARGO_CFG_TARGET_OS`), so a
//! macOS or Linux build compiles this script to nothing. A Windows build without
//! an SDK picks up no resource but still links: `manifest_optional` treats a
//! missing resource compiler as "not attempted" rather than as a build error.

fn main() {
    println!("cargo:rerun-if-changed=assets/g3data.ico");
    println!("cargo:rerun-if-changed=build.rs");

    #[cfg(windows)]
    embed_windows_resources();
}

#[cfg(windows)]
fn embed_windows_resources() {
    use std::path::PathBuf;

    // `cfg!(windows)` inside a build script describes the *host*, which is wrong
    // when cross-compiling; Cargo hands the target to the script in this variable.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let manifest_dir = PathBuf::from(
        std::env::var_os("CARGO_MANIFEST_DIR").expect("Cargo sets CARGO_MANIFEST_DIR"),
    );
    let out_dir = PathBuf::from(std::env::var_os("OUT_DIR").expect("Cargo sets OUT_DIR"));

    let icon = manifest_dir.join("assets").join("g3data.ico");
    let rc_path = out_dir.join("g3data.rc");

    // rc.exe runs with the crate root as its working directory, which would make
    // a relative ICON path depend on where the compiler was invoked from. Writing
    // the script with an absolute name (forward slashes, which the Windows tools
    // accept) keeps it independent of that.
    let rc = format!(
        r#"1 ICON "{icon}"

1 VERSIONINFO
FILEVERSION {file_version}
PRODUCTVERSION {file_version}
FILEFLAGSMASK 0x3fL
FILEFLAGS 0x0L
FILEOS 0x40004L
FILETYPE 0x1L
FILESUBTYPE 0x0L
BEGIN
    BLOCK "StringFileInfo"
    BEGIN
        BLOCK "040904b0"
        BEGIN
            VALUE "CompanyName", "Whale-chan, Z.-Q. Shen"
            VALUE "FileDescription", "g3data-rs - grab graph data"
            VALUE "FileVersion", "{version}"
            VALUE "InternalName", "g3data-rs"
            VALUE "LegalCopyright", "GPL-2.0-or-later"
            VALUE "OriginalFilename", "g3data-rs.exe"
            VALUE "ProductName", "g3data-rs"
            VALUE "ProductVersion", "{version}"
        END
    END
    BLOCK "VarFileInfo"
    BEGIN
        VALUE "Translation", 0x409, 1200
    END
END
"#,
        icon = slash(&icon),
        file_version = windows_version(),
        version = env!("CARGO_PKG_VERSION"),
    );

    std::fs::write(&rc_path, rc).expect("the generated resource script is writable");

    match embed_resource::compile(&rc_path, embed_resource::NONE).manifest_optional() {
        Ok(()) => {}
        Err(embed_resource::CompilationResult::Failed(reason)) => {
            println!(
                "cargo:warning=the Windows icon/version resource could not be embedded: {reason}"
            );
        }
        Err(_) => {}
    }
}

/// `1.2.3` → `1,2,3,0`, the comma-separated form the version resource wants.
#[cfg(windows)]
fn windows_version() -> String {
    let mut parts: Vec<u32> = env!("CARGO_PKG_VERSION")
        .split(['.', '-', '+'])
        .take(4)
        .map(|part| part.parse::<u32>().unwrap_or(0))
        .collect();
    parts.resize(4, 0);
    parts
        .iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(",")
}

#[cfg(windows)]
fn slash(path: &std::path::Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}
