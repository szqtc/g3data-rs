//! g3data-rs — grab data from scanned graphs.
//!
//! A GPUI Kit rewrite of g3data, the GTK+ tool by J. Frantz and P. Novak
//! (<https://github.com/pn2200/g3data>), keeping the interface and the digitizing
//! math while running natively on macOS and Linux. The original's error
//! estimate is kept, but only to decide how many decimals the values table
//! prints; it is still not exported as extra columns.
//!
//! Authors of this rewrite: Whale-chan, Z.-Q. Shen.
//!
//! The crate is a library plus a thin binary so that the interface can be
//! exercised offscreen by the snapshot tests in `tests/`, which need a
//! `harness = false` entry point on the platform's main thread.

// GPUI Kit is the single dependency that pins the matching GPUI family
// (`gpui` / `gpui_platform` / `gpui-base` / `gpui-component`). Aliasing it as
// `gpui` keeps the framework paths in this crate unchanged, and
// `gpui_kit::component` is the styled component library.
extern crate gpui_kit as gpui;

mod actions;
mod clipboard_image;
mod file_dialog;
pub mod image_doc;
pub mod model;
mod screenshot;
pub mod theme;
mod values_view;
mod vector;
pub mod window_view;

use std::path::PathBuf;

use clap::Parser;
use gpui::{
    prelude::*, px, size, Action, App, Bounds, KeyBinding, SharedString, TitlebarOptions,
    WindowBounds, WindowOptions,
};

use crate::image_doc::ImageDoc;
use crate::model::LoadOptions;
use crate::window_view::G3dataView;

/// What a freshly created window should show.
///
/// A file is loaded by path so that a load error can be shown inside the new
/// window; an already decoded image (a screenshot) is handed over directly.
pub enum InitialImage {
    Path(PathBuf),
    Loaded(ImageDoc),
}

#[derive(Parser, Debug)]
#[command(
    name = "g3data-rs",
    bin_name = "g3data-rs",
    about = "g3data-rs - grab graph data",
    author = "Whale-chan, Z.-Q. Shen",
    version,
    disable_help_flag = true
)]
struct Args {
    /// The maximum height of image. Larger images will be scaled to this height.
    #[arg(short = 'h', long = "height", value_name = "H")]
    height: Option<i32>,

    /// The maximum width of image. Larger images will be scaled to this width.
    #[arg(short = 'w', long = "width", value_name = "W")]
    width: Option<i32>,

    /// Scale image by scale factor.
    #[arg(short = 's', long = "scale", value_name = "S")]
    scale: Option<f64>,

    /// Use a base-10 logarithmic scale for x coordinates.
    #[arg(long = "lgx", alias = "lnx")]
    lgx: bool,

    /// Use a base-10 logarithmic scale for y coordinates.
    #[arg(long = "lgy", alias = "lny")]
    lgy: bool,

    /// Preset the x-coordinate for the lower left corner.
    #[arg(long = "x0", value_name = "x0")]
    x0: Option<f64>,

    /// Preset the x-coordinate for the upper right corner.
    #[arg(long = "x1", value_name = "x1")]
    x1: Option<f64>,

    /// Preset the y-coordinate for the lower left corner.
    #[arg(long = "y0", value_name = "y0")]
    y0: Option<f64>,

    /// Preset the y-coordinate for the upper right corner.
    #[arg(long = "y1", value_name = "y1")]
    y1: Option<f64>,

    /// Print help.
    #[arg(long = "help", action = clap::ArgAction::Help)]
    help: Option<bool>,

    /// Image files to open.
    #[arg(value_name = "FILE")]
    files: Vec<PathBuf>,
}

/// Pick the Linux display backend before GPUI initialises one.
///
/// WSLg's Weston advertises an `xdg_wm_base` older than GPUI's Wayland backend
/// asks for, and that backend panics on `UnsupportedVersion` instead of trying
/// the next one. The workaround was written for GPUI 0.2.2 and is kept because
/// WSLg has not been retested on the new `gpui-pre` stack: WSLg always ships an
/// X server alongside its Wayland socket, so under WSLg we drop
/// `WAYLAND_DISPLAY` and let GPUI start on X11. A real Wayland desktop
/// (GNOME, KDE, Sway, …) is left untouched.
///
/// `G3DATA_DISPLAY=wayland` keeps Wayland, `G3DATA_DISPLAY=x11` forces X11
/// everywhere.
#[cfg(target_os = "linux")]
fn select_display_backend() {
    fn set(name: &str) -> bool {
        std::env::var_os(name).is_some_and(|value| !value.is_empty())
    }

    let forced = std::env::var("G3DATA_DISPLAY").ok();
    let force_wayland = matches!(forced.as_deref(), Some("wayland"));
    let force_x11 = matches!(forced.as_deref(), Some("x11"));

    // Without a Wayland socket or without an X server there is nothing to
    // choose between.
    if force_wayland || !set("WAYLAND_DISPLAY") || !set("DISPLAY") {
        return;
    }

    let wslg = std::path::Path::new("/mnt/wslg").exists()
        || std::env::var_os("WSL_INTEROP").is_some()
        || std::env::var_os("WSL_DISTRO_NAME").is_some();

    if force_x11 || wslg {
        std::env::remove_var("WAYLAND_DISPLAY");
    }
}

/// Whether a `DBUS_SESSION_BUS_ADDRESS` value carries no address.
///
/// zbus treats a present-but-empty value as an address to parse instead of as
/// "unset", so it fails with `address error: invalid address` and the XDG
/// portal file dialogs (File ▸ Open / Save As) never start. A shell or session
/// helper exporting an empty variable is common enough to handle here; the
/// variable is then removed so zbus falls back to `$XDG_RUNTIME_DIR/bus`.
#[cfg(any(target_os = "linux", test))]
fn dbus_session_address_is_blank(value: &std::ffi::OsStr) -> bool {
    value.to_string_lossy().trim().is_empty()
}

#[cfg(target_os = "linux")]
fn repair_dbus_session_address() {
    if std::env::var_os("DBUS_SESSION_BUS_ADDRESS")
        .as_deref()
        .is_some_and(dbus_session_address_is_blank)
    {
        std::env::remove_var("DBUS_SESSION_BUS_ADDRESS");
    }
}

/// Start the application: parse the command line and open the windows.
pub fn run() {
    // Must run before the platform is created.
    #[cfg(target_os = "linux")]
    select_display_backend();
    #[cfg(target_os = "linux")]
    repair_dbus_session_address();

    // macOS passes a process serial number argument when the app is launched
    // from the Finder; it is not a real option.
    let args: Vec<String> = std::env::args()
        .filter(|arg| !arg.starts_with("-psn_"))
        .collect();

    let parsed = match Args::try_parse_from(&args) {
        Ok(parsed) => parsed,
        Err(error) => {
            let _ = error.print();
            std::process::exit(if error.use_stderr() { 2 } else { 0 });
        }
    };

    let options = LoadOptions {
        height: parsed.height,
        width: parsed.width,
        scale: parsed.scale,
        x_is_log: parsed.lgx,
        y_is_log: parsed.lgy,
        control_point_coords: [parsed.x0, parsed.x1, parsed.y0, parsed.y1],
    };

    let files = parsed.files.clone();

    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx: &mut App| {
            init(cx);

            if files.is_empty() {
                open_window(cx, None, options.clone());
            } else {
                for file in &files {
                    open_window_for_path(cx, file.clone(), options.clone());
                }
            }

            cx.activate(true);
        });
}

/// Initialize every layer the application needs before its first window:
/// GPUI Kit (component theme, presentation layer, input engine, assets), the
/// g3data palette on top of it, and the key bindings.
///
/// The binary calls this once from its `Application::run` callback; the
/// offscreen snapshot tests call it so they drive the same setup as a real run.
pub fn init(cx: &mut App) {
    gpui_kit::init(cx);
    theme::apply(cx);
    bind_keys(cx);

    cx.on_window_closed(|cx, _window_id| {
        // A values window belongs to the graph window it was opened from; it
        // must not outlive it.
        values_view::close_orphaned(cx);
        if cx.windows().is_empty() {
            cx.quit();
        }
    })
    .detach();
}

fn bind_keys(cx: &mut App) {
    /// A binding whose keystroke is assembled at run time (modifier × key
    /// loops below), so the compile-time `KeyBinding::new` cannot be used.
    fn bind(cx: &App, keystrokes: &str, action: impl Action) -> KeyBinding {
        KeyBinding::load(keystrokes, Box::new(action), None, false, None, cx).unwrap_or_else(
            |error| {
                panic!("the built-in key binding {keystrokes:?} is not a valid keystroke: {error}")
            },
        )
    }

    let mut bindings = vec![
        KeyBinding::new("f11", actions::ToggleFullScreen, None),
        // Arrow keys nudge the placement crosshair while the pointer is over
        // the image. They are scoped to the graph window rather than to the
        // viewport because the viewport does not always hold focus (a menubar
        // button or the window root can), while the axis-value entries bind the
        // arrows themselves with the deeper `Input` context, so the caret still
        // moves there. Shift+arrow has no binding and keeps scrolling the view.
        KeyBinding::new(
            "left",
            actions::NudgeLeft,
            Some(window_view::WINDOW_KEY_CONTEXT),
        ),
        KeyBinding::new(
            "right",
            actions::NudgeRight,
            Some(window_view::WINDOW_KEY_CONTEXT),
        ),
        KeyBinding::new(
            "up",
            actions::NudgeUp,
            Some(window_view::WINDOW_KEY_CONTEXT),
        ),
        KeyBinding::new(
            "down",
            actions::NudgeDown,
            Some(window_view::WINDOW_KEY_CONTEXT),
        ),
        // Space / Enter drop a point where the crosshair is, so a point can be
        // placed without touching the mouse. Only an active nudge sequence
        // consumes them (see `G3dataView::place_point`).
        KeyBinding::new(
            "space",
            actions::PlacePoint,
            Some(window_view::WINDOW_KEY_CONTEXT),
        ),
        KeyBinding::new(
            "enter",
            actions::PlacePoint,
            Some(window_view::WINDOW_KEY_CONTEXT),
        ),
        KeyBinding::new("alt-1", actions::SetControlPoint1, None),
        KeyBinding::new("alt-2", actions::SetControlPoint2, None),
        KeyBinding::new("alt-3", actions::SetControlPoint3, None),
        KeyBinding::new("alt-4", actions::SetControlPoint4, None),
        KeyBinding::new("ctrl-q", actions::Quit, None),
    ];
    if cfg!(target_os = "macos") {
        bindings.push(KeyBinding::new("cmd-q", actions::Quit, None));
    }

    // `cmd` is GPUI's platform-command modifier: Command on macOS, the
    // Windows/Super key everywhere else. Binding it off macOS would claim
    // system-level shortcuts (Win+Q, Win+O, Win+Shift+S) and, because the menu
    // renders the last binding for an action, would label File ▸ Open as
    // "Win+O" instead of "Ctrl+O". macOS keeps Ctrl as a compatibility
    // accelerator and takes Cmd for the menu hints.
    let modifiers: &[&str] = if cfg!(target_os = "macos") {
        &["ctrl", "cmd"]
    } else {
        &["ctrl"]
    };

    // Zoom keys: `=` is the unshifted "+" key, so bind both spellings.
    for modifier in modifiers {
        for key in ["=", "+", "shift-=", "shift-+"] {
            bindings.push(bind(cx, &format!("{modifier}-{key}"), actions::ZoomIn));
        }
        for key in ["-", "_", "shift--", "shift-_"] {
            bindings.push(bind(cx, &format!("{modifier}-{key}"), actions::ZoomOut));
        }
        bindings.push(bind(cx, &format!("{modifier}-0"), actions::ZoomToFit));
    }

    // The original used Ctrl on every platform; on macOS the platform modifier
    // (Cmd) is the expected accelerator, so both are accepted there.
    for modifier in modifiers {
        bindings.push(bind(cx, &format!("{modifier}-o"), actions::Open));
        bindings.push(bind(cx, &format!("{modifier}-shift-s"), actions::SaveAs));
        bindings.push(bind(cx, &format!("{modifier}-w"), actions::CloseWindow));
        // Plain ⌘/Ctrl+V belongs to the numeric entry fields, so the image
        // actions use the shifted spelling instead.
        bindings.push(bind(
            cx,
            &format!("{modifier}-shift-v"),
            actions::PasteImage,
        ));
        // Windows cannot capture the screen, so do not claim a shortcut that
        // could only report an error — and that would otherwise sit on top of
        // Win+Shift+C.
        if screenshot::is_supported() {
            bindings.push(bind(
                cx,
                &format!("{modifier}-shift-c"),
                actions::CaptureScreen,
            ));
        }
    }

    cx.bind_keys(bindings);
    cx.on_action(|_: &actions::Quit, cx| cx.quit());
}

/// Open a window, optionally loading `path` into it.
pub fn open_window(cx: &mut App, initial: Option<InitialImage>, options: LoadOptions) {
    let bounds = Bounds::centered(None, size(px(940.), px(790.)), cx);

    // `gpui_kit::open_window` wraps the view in GPUI Base's `Root`, which owns
    // the per-window presentation layer (dialogs, notifications, menus), so the
    // component library's overlays work in this window.
    gpui_kit::open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions {
                title: Some(SharedString::from("g3data-rs")),
                ..Default::default()
            }),
            app_id: Some("g3data-rs".to_string()),
            window_min_size: Some(size(px(620.), px(420.))),
            ..Default::default()
        },
        cx,
        move |window, cx| cx.new(|cx| G3dataView::new(window, cx, options, initial)),
    )
    .expect("failed to open a g3data window");
}

/// Open `path` in a new window; used when an image is opened from the menu.
pub fn open_window_for_path(cx: &mut App, path: PathBuf, options: LoadOptions) {
    open_window(cx, Some(InitialImage::Path(path)), options);
}

/// Open an already decoded image (a screenshot) in a new window.
pub fn open_window_for_doc(cx: &mut App, doc: ImageDoc, options: LoadOptions) {
    open_window(cx, Some(InitialImage::Loaded(doc)), options);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_blank_dbus_session_address_is_treated_as_unset() {
        use std::ffi::OsStr;

        assert!(dbus_session_address_is_blank(OsStr::new("")));
        assert!(dbus_session_address_is_blank(OsStr::new(" \t\n")));
        assert!(!dbus_session_address_is_blank(OsStr::new(
            "unix:path=/run/user/1000/bus"
        )));
    }

    #[test]
    fn log_axis_options_use_base_ten_names_and_keep_the_old_aliases() {
        let fresh =
            Args::try_parse_from(["g3data-rs", "--lgx", "--lgy"]).expect("the base-10 names parse");
        assert!(fresh.lgx && fresh.lgy);

        let legacy = Args::try_parse_from(["g3data-rs", "--lnx", "--lny"])
            .expect("the original names remain hidden aliases");
        assert!(legacy.lgx && legacy.lgy);

        let plain = Args::try_parse_from(["g3data-rs"]).expect("no options parse");
        assert!(!plain.lgx && !plain.lgy);
    }
}
