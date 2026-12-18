//! Offscreen snapshot harness.
//!
//! Renders the real windows through GPUI's headless platform and its offscreen
//! renderer (Metal on macOS, WGPU on Linux), then writes each frame to a PNG. It exists so the interface can be
//! inspected without a visible screen (CI, a headless session, or a terminal
//! that runs on a different macOS Space than the window).
//!
//! Run it with a destination directory:
//!
//! ```text
//! G3DATA_SNAPSHOT_DIR=/tmp/g3data-shots cargo test --test snapshot
//! ```
//!
//! Without `G3DATA_SNAPSHOT_DIR` it does nothing, so a plain `cargo test` stays
//! fast and never needs a GPU.
//!
//! This target runs with `harness = false` so the application is created on the
//! process's main thread; the macOS backend refuses to start anywhere else.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui_kit::test::{TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{
    point, px, size, AnyWindowHandle, AppContext as _, Bounds, HeadlessAppContext, Modifiers,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PlatformInput, Point, WindowBounds,
    WindowOptions,
};

use g3data_rs::model::LoadOptions;
use g3data_rs::window_view::G3dataView;
use g3data_rs::InitialImage;

fn main() {
    let Some(dir) = snapshot_dir() else {
        println!("snapshot: G3DATA_SNAPSHOT_DIR is not set, nothing to do");
        return;
    };
    // The Windows offscreen renderer paints the layout but no glyphs: GPUI's
    // Windows text system rasterises through DirectWrite, which the WGPU
    // headless renderer does not upload (macOS Metal and Linux WGPU draw text
    // normally). The assertions below still exercise layout, actions and the
    // window tree there; only the pictures are text-free, so say so instead of
    // letting a blank-looking PNG pass for a rendering regression.
    if cfg!(target_os = "windows") {
        println!(
            "snapshot: on Windows the offscreen renderer draws no text (layout-only \
             images); check the visible window for glyphs"
        );
    }
    let mut cx = context();
    let empty = open_graph_window(&mut cx, None, 940., 790.);
    render(&mut cx, empty, &dir, "graph-empty");

    if let Some(image) = sample_image() {
        let mut cx = context();
        let window = open_graph_window(&mut cx, Some(InitialImage::Path(image)), 940., 790.);
        // The first frame measures the viewport and schedules the fit, so draw
        // twice to show the image at its final zoom.
        render(&mut cx, window, &dir, "graph-image");
        render(&mut cx, window, &dir, "graph-image-2");
    } else {
        println!("snapshot: skipped the image window, no tests/fixtures/example_figure.png");
    }

    menus_and_dialogs(&dir);
    keyboard_shortcuts(&dir);
    zoom_buttons_are_the_same_size();
    arrow_keys_nudge(&dir);
    example_formats(&dir);
    values_window(&dir);
    resize_stability(&dir);
}

/// The `-` and `+` buttons under "View zoom" must be the same size.
///
/// Both are separate `Button`s; without an explicit width each one takes its
/// width from its label, and a hyphen is roughly half as wide as a plus in
/// every proportional UI font, so the pair looked lopsided.
fn zoom_buttons_are_the_same_size() {
    // The buttons are disabled (and therefore absent from the accessibility
    // tree) until an image is loaded, so open one.
    let Some(image) = sample_image() else {
        println!("skipped: no tests/fixtures/example_figure.png next to the crate");
        return;
    };
    let mut cx = context();
    let window = open_graph_window(&mut cx, Some(InitialImage::Path(image)), 940., 790.);
    // Lay the window out without capturing a frame: the buttons only exist in
    // the accessibility tree once they are enabled and drawn.
    cx.advance_clock(std::time::Duration::from_millis(300));
    cx.update_window(window, |_, window, cx| window.render_frame(cx))
        .expect("the window is open");

    let (minus, plus) = cx
        .update_window(window, |_, window, _| {
            // `Fit` sits in the same row and is unique, so it anchors the row
            // for the two one-character labels.
            let row_y = window.find_by_label("Fit").bounds().origin.y;
            let in_row = |label: &str| {
                window
                    .find_all_by_label(label)
                    .into_iter()
                    .map(|element| element.bounds())
                    .find(|bounds| (bounds.origin.y - row_y).abs() < px(1.0))
            };
            (in_row("-"), in_row("+"))
        })
        .expect("the window is open");

    let minus = minus.expect("a '-' button in the View zoom row");
    let plus = plus.expect("a '+' button in the View zoom row");
    assert_eq!(
        minus.size.width, plus.size.width,
        "the '-' button is {} wide but '+' is {}",
        minus.size.width, plus.size.width
    );
    assert_eq!(minus.size.height, plus.size.height);
    println!(
        "zoom: the - and + buttons are both {:.0}x{:.0}",
        f32::from(minus.size.width),
        f32::from(minus.size.height)
    );
}

/// Resize the window repeatedly and check that the fixed chrome does not move:
/// a panel pinned to the window's top-left corner must stay there on every
/// frame, and a settled frame must not move again without a resize.
fn resize_stability(dir: &Path) {
    let Some(image) = sample_image() else {
        println!("skipped: no tests/fixtures/example_figure.png next to the crate");
        return;
    };
    let mut cx = context();
    let window = open_graph_window(&mut cx, Some(InitialImage::Path(image)), 940., 790.);
    render(&mut cx, window, dir, "resize-0-940");
    render(&mut cx, window, dir, "resize-0-fit");
    let anchor = |cx: &mut HeadlessAppContext| {
        cx.update_window(window, |_, window, _| {
            let file = window.find_by_label("File").bounds();
            let axis = window
                .find_by_label("Set point X1 on X axis  (Alt+1)")
                .bounds();
            (file.origin, axis.origin)
        })
        .expect("the window is open")
    };

    let before = anchor(&mut cx);
    for (step, (width, height)) in [(860., 720.), (760., 660.), (700., 620.), (880., 700.)]
        .into_iter()
        .enumerate()
    {
        cx.update_window(window, |_, window, _| {
            window.resize(size(px(width), px(height)));
        })
        .expect("the window is open");
        render(
            &mut cx,
            window,
            dir,
            &format!("resize-{}-{width:.0}", step + 1),
        );
        let first = anchor(&mut cx);
        // A second frame without any resize must be identical: a layout that
        // changes here is the "jump then snap back" the user sees.
        cx.update_window(window, |_, window, cx| window.render_frame(cx))
            .expect("the window is open");
        let second = anchor(&mut cx);
        assert_eq!(
            first, second,
            "the layout moved between two frames at {width}x{height} without a resize"
        );
        assert_eq!(
            first, before,
            "resizing to {width}x{height} moved the fixed chrome"
        );
    }
    println!("resize: fixed chrome stayed put through four resizes");
}

/// A bound key must reach the view's action handler. Pasting with an empty
/// clipboard is the cheapest observable one: it must raise the "no image"
/// alert.
///
/// The headless platform talks to the *real* system clipboard, so a developer
/// who has just copied an image (or a previous run that exercised `Ctrl+Shift+V`
/// on Windows and left one behind) makes the paste succeed instead of raising
/// the alert. That is not a regression in the binding, so the scenario reports
/// the situation and steps aside rather than failing on someone's clipboard.
fn keyboard_shortcuts(dir: &Path) {
    let mut cx = context();
    let clipboard_has_image = cx.update(|cx| {
        cx.read_from_clipboard().is_some_and(|item| {
            item.entries()
                .iter()
                .any(|entry| matches!(entry, gpui_kit::ClipboardEntry::Image(_)))
        })
    });
    if clipboard_has_image {
        println!("keys: skipped, the system clipboard already holds an image");
        return;
    }

    let window = open_graph_window(&mut cx, None, 940., 790.);
    render(&mut cx, window, dir, "keys-0-start");

    cx.update_window(window, |_, window, cx| {
        // Cmd is the platform modifier on macOS; the other ports bind Ctrl
        // only, so pressing the same shortcut there means control + shift.
        let keystroke = gpui_kit::Keystroke {
            modifiers: gpui_kit::Modifiers {
                platform: cfg!(target_os = "macos"),
                control: !cfg!(target_os = "macos"),
                shift: true,
                ..Default::default()
            },
            key: "v".to_string(),
            key_char: None,
        };
        window.dispatch_keystroke(keystroke, cx);
    })
    .expect("the window is open");
    render(&mut cx, window, dir, "keys-1-paste");

    let dialog = cx
        .update_window(window, |_, window, cx| {
            gpui_kit::component::WindowExt::has_active_dialog(window, cx)
        })
        .expect("the window is open");
    assert!(
        dialog,
        "the paste shortcut must reach the view's action handler"
    );
    println!("keys: the paste shortcut reached the action handler");
}

/// Arrow keys move the placement crosshair one image pixel at a time.
///
/// After a nudge the crosshair is drawn and a click lands on it instead of on
/// the pointer; moving the mouse hands control back to the pointer. The
/// crosshair crosses the grey band below the image, where nothing else is
/// drawn, so a dark pixel in that row is proof that it exists.
fn arrow_keys_nudge(dir: &Path) {
    let Some(image) = sample_image() else {
        println!("skipped: no tests/fixtures/example_figure.png next to the crate");
        return;
    };
    let mut cx = context();
    let window = open_graph_window(&mut cx, Some(InitialImage::Path(image)), 940., 790.);
    render(&mut cx, window, dir, "nudge-0-start");
    render(&mut cx, window, dir, "nudge-0-fit");

    move_pointer(&mut cx, window, point(px(600.), px(400.)));
    let before = dark_columns_in_row(&mut cx, window, 700.);
    render(&mut cx, window, dir, "nudge-1-pointer");

    press_key(&mut cx, window, "left");
    press_key(&mut cx, window, "left");
    let nudged = dark_columns_in_row(&mut cx, window, 700.);
    render(&mut cx, window, dir, "nudge-2-crosshair");

    assert!(
        before.is_empty(),
        "no crosshair is drawn before the arrow keys are used: {before:?}"
    );
    assert!(
        !nudged.is_empty(),
        "the arrow keys must draw the placement crosshair"
    );

    // Moving the mouse gives control back to the pointer and removes it.
    move_pointer(&mut cx, window, point(px(600.), px(400.)));
    let after_move = dark_columns_in_row(&mut cx, window, 700.);
    assert!(
        after_move.is_empty(),
        "moving the mouse must hide the crosshair again: {after_move:?}"
    );

    // With the pointer outside the image there is nothing to nudge, so the keys
    // must not start a crosshair (and must not hide the pointer).
    move_pointer(&mut cx, window, point(px(120.), px(300.)));
    press_key(&mut cx, window, "left");
    let off_image = dark_columns_in_row(&mut cx, window, 700.);
    assert!(
        off_image.is_empty(),
        "no crosshair when the pointer is outside the image: {off_image:?}"
    );

    // Space and Enter drop a point where the crosshair is, without a click.
    // The only accessible evidence is the marker itself: the read-only count
    // field is plain text and does not appear in the accessibility tree, while
    // every data point draws a pure-red 6x6 outline that the sample image does
    // not contain.
    let before_points = marker_pixels(&mut cx, window);
    move_pointer(&mut cx, window, point(px(600.), px(400.)));
    press_key(&mut cx, window, "left");
    press_key(&mut cx, window, "space");
    let after_space = marker_pixels(&mut cx, window);
    assert!(
        after_space > before_points,
        "Space must place a point at the crosshair ({before_points} -> {after_space} red pixels)"
    );

    // Separate the second point so the two markers cannot overlap, then place
    // it with Enter.
    for _ in 0..10 {
        press_key(&mut cx, window, "right");
    }
    press_key(&mut cx, window, "enter");
    let after_enter = marker_pixels(&mut cx, window);
    assert!(
        after_enter > after_space,
        "Enter must place a second point at the crosshair ({after_space} -> {after_enter} red pixels)"
    );
    render(&mut cx, window, dir, "nudge-3-placed");

    println!("nudge: the arrow keys drew the crosshair and the pointer took it back");
}

/// Move the pointer over the window without pressing anything.
fn move_pointer(cx: &mut HeadlessAppContext, window: AnyWindowHandle, at: Point<gpui_kit::Pixels>) {
    cx.update_window(window, |_, window, cx| {
        window.dispatch_event(
            PlatformInput::MouseMove(MouseMoveEvent {
                position: at,
                pressed_button: None,
                modifiers: Modifiers::default(),
            }),
            cx,
        );
    })
    .expect("the window is open");
}

/// Press one key with no modifiers.
fn press_key(cx: &mut HeadlessAppContext, window: AnyWindowHandle, key: &str) {
    cx.update_window(window, |_, window, cx| {
        window.dispatch_keystroke(
            gpui_kit::Keystroke {
                modifiers: Modifiers::default(),
                key: key.to_string(),
                key_char: None,
            },
            cx,
        );
    })
    .expect("the window is open");
}

/// Columns of one logical row that are darker than the viewport grey.
///
/// The headless renderer draws at the window's scale factor, so the logical
/// row and the column range of the image viewport are converted through it.
fn dark_columns_in_row(cx: &mut HeadlessAppContext, window: AnyWindowHandle, y: f32) -> Vec<u32> {
    cx.advance_clock(std::time::Duration::from_millis(300));
    cx.update_window(window, |_, window, cx| window.render_frame(cx))
        .expect("the window is open");
    let image = cx
        .capture_screenshot(window)
        .expect("offscreen rendering must be available");
    let scale = cx
        .update_window(window, |_, window, _| window.scale_factor())
        .expect("the window is open");
    let row = (y * scale) as u32;
    // Inside the image viewport: right of the left panel, left of the
    // scrollbar, and below the image itself.
    let first = (260.0 * scale) as u32;
    let last = (900.0 * scale) as u32;
    (first..last)
        .filter(|x| {
            let pixel = image.get_pixel(*x, row).0;
            pixel[0] < 100 && pixel[1] < 100 && pixel[2] < 100
        })
        .collect()
}

/// Pure-red pixels inside the image viewport: one data-point marker draws a
/// few dozen of them, and the sample image contains none.
fn marker_pixels(cx: &mut HeadlessAppContext, window: AnyWindowHandle) -> usize {
    cx.advance_clock(std::time::Duration::from_millis(300));
    cx.update_window(window, |_, window, cx| window.render_frame(cx))
        .expect("the window is open");
    let image = cx
        .capture_screenshot(window)
        .expect("offscreen rendering must be available");
    let scale = cx
        .update_window(window, |_, window, _| window.scale_factor())
        .expect("the window is open");
    let first = (260.0 * scale) as u32;
    let last = (900.0 * scale) as u32;
    let mut count = 0;
    for y in 0..image.height() {
        for x in first..last {
            let pixel = image.get_pixel(x, y).0;
            if pixel[0] == 255 && pixel[1] == 0 && pixel[2] == 0 {
                count += 1;
            }
        }
    }
    count
}

/// Every advertised input format must open from a file. The fixtures are the
/// matplotlib figure generated by `make_example_figure.py`; the vector ones
/// exercise the built-in renderers (hayro, resvg and stet).
fn example_formats(dir: &Path) {
    for format in ["png", "jpg", "pdf", "svg", "eps"] {
        let path = fixture(&format!("example_figure.{format}")).expect("the fixture must exist");
        let mut cx = context();
        let window = open_graph_window(&mut cx, Some(InitialImage::Path(path)), 940., 790.);
        // The first frame lays out the viewport and schedules the fit; the
        // second shows the settled image (and any deferred error dialog).
        render(&mut cx, window, dir, &format!("format-{format}"));
        render(&mut cx, window, dir, &format!("format-{format}-2"));
        let dialog = cx
            .update_window(window, |_, window, cx| {
                gpui_kit::component::WindowExt::has_active_dialog(window, cx)
            })
            .expect("the window is open");
        assert!(
            !dialog,
            "{format} must load without raising an error dialog"
        );
        println!("formats: {format} loaded");
    }
}

/// Place the four reference points and drop three data points, then open the
/// Values window. This exercises the reference-point buttons, the image picker,
/// the values window, and closing it with its graph window.
fn values_window(dir: &Path) {
    let Some(image) = sample_image() else {
        println!("skipped: no tests/fixtures/example_figure.png next to the crate");
        return;
    };
    // Preset the four axis values (what `--x0/--x1/--y0/--y1` do) so this
    // scenario only has to place the four reference points.
    let options = LoadOptions {
        control_point_coords: [Some(0.0), Some(10.0), Some(0.0), Some(1.0)],
        ..Default::default()
    };
    let mut cx = context();
    let window = open_graph_window_with(
        &mut cx,
        Some(InitialImage::Path(image)),
        options,
        940.,
        790.,
    );
    // Let the first frame measure the viewport and the second apply the fit;
    // a click before that would be mapped through the wrong zoom.
    render(&mut cx, window, dir, "values-0-start");
    render(&mut cx, window, dir, "values-0-fit");

    // The fixture is 700×400 and fits the 940×790 window at 1:1, anchored at
    // the viewport's top-left corner (image space starts around (224, 186)), so
    // every click below must stay inside that rectangle to be mapped onto the
    // image; a click outside it is silently ignored.
    // The two X-axis points share a row and the two Y-axis points share a
    // column: perpendicular axes. Placing the Y points on one row instead
    // makes the transform degenerate, and every reading comes out as
    // -nan/-inf, which is what the finite-values check below catches.
    let placements = [
        ("Set point X1 on X axis  (Alt+1)", 300., 240.),
        ("Set point X2 on X axis  (Alt+2)", 840., 240.),
        ("Set point Y1 on Y axis  (Alt+3)", 300., 520.),
        ("Set point Y2 on Y axis  (Alt+4)", 300., 300.),
    ];
    for (label, x, y) in placements {
        click_label(&mut cx, window, label);
        render(&mut cx, window, dir, "values-1-pick");
        click_at(&mut cx, window, point(px(x), px(y)));
        render(&mut cx, window, dir, "values-2-placed");
    }

    for (x, y) in [(500., 340.), (600., 420.), (700., 500.)] {
        click_at(&mut cx, window, point(px(x), px(y)));
        render(&mut cx, window, dir, "values-4-point");
    }

    let view_button = label_center_lowest(&mut cx, window, "View");
    click_at(&mut cx, window, view_button);
    render(&mut cx, window, dir, "values-5-opened");

    let windows = cx.update(|cx| cx.windows());
    let values = windows
        .iter()
        .copied()
        .find(|handle| *handle != window)
        .expect("clicking View must open the values window");
    render(&mut cx, values, dir, "values-6-window");
    println!("values: the table window opened");

    // Select the second data row and capture its marker on the graph.
    let before = cx.capture_screenshot(window).unwrap();
    click_at(&mut cx, values, point(px(100.), px(102.)));
    cx.run_until_parked();
    render(&mut cx, window, dir, "values-6-selected");
    let selected = cx.capture_screenshot(window).unwrap();
    let scale = cx
        .update_window(window, |_, w, _| w.scale_factor())
        .unwrap();
    // The second point is at (600, 420). The ring changes the area
    // around it, leaving the measured pixel and the old box corners clear.
    let changed = |dx: f32, dy: f32| {
        let x = ((600. + dx) * scale) as u32;
        let y = ((420. + dy) * scale) as u32;
        before.get_pixel(x, y) != selected.get_pixel(x, y)
    };
    assert!(changed(8., 0.) && changed(0., 8.), "missing selection ring");
    assert!(!changed(0., 0.), "selection obscured the measured pixel");
    assert!(!changed(9., 9.), "selection extends into the corners");
    let region = image::imageops::crop_imm(
        &selected,
        (440. * scale) as u32,
        (270. * scale) as u32,
        (320. * scale) as u32,
        (300. * scale) as u32,
    );
    region
        .to_image()
        .save(dir.join("selection-detail.png"))
        .unwrap();

    // The two columns split whatever width the table is given, so narrowing the
    // window must pull the second column's header left and widening it must push
    // it right — the width is the window's, not a fixed 200 px.
    let y_header_x = |cx: &mut HeadlessAppContext, width: f32| {
        cx.update_window(values, |_, window, cx| {
            window.resize(size(px(width), px(560.)));
            // The headless platform does not push the new size by itself; a real
            // window gets this from the platform's resize callback.
            window.bounds_changed(cx);
        })
        .expect("the values window is open");
        // The first frame measures the table and stores its width, the second
        // one sizes the columns from it.
        render(cx, values, dir, &format!("values-7-width-{width:.0}-a"));
        render(cx, values, dir, &format!("values-7-width-{width:.0}"));
        cx.update_window(values, |_, window, _| {
            window.find_by_label("y").bounds().origin.x
        })
        .expect("the values window is open")
    };
    let narrow = y_header_x(&mut cx, 420.);
    let wide = y_header_x(&mut cx, 860.);
    assert!(
        wide > narrow + px(150.),
        "the columns must follow the window width: the y header sat at {narrow:?} in a 420 px \
         window and at {wide:?} in an 860 px one"
    );
    println!("values: the columns follow the window width ({narrow:?} -> {wide:?})");

    // The values window belongs to the graph window: closing the latter must
    // take it down, which exercises `close_orphaned`'s Root -> view lookup.
    cx.update_window(window, |_, window, _| window.remove_window())
        .expect("the graph window is open");
    cx.run_until_parked();
    let remaining = cx.update(|cx| cx.windows().len());
    assert_eq!(
        remaining, 0,
        "closing the graph window must close its values window too"
    );
    println!("values: closing the graph window closed the table window");
}

/// The bottom-most element with `label`, used where the menubar and a panel
/// share a label such as "View".
fn label_center_lowest(
    cx: &mut HeadlessAppContext,
    window: AnyWindowHandle,
    label: &str,
) -> Point<gpui_kit::Pixels> {
    cx.update_window(window, |_, window, _| {
        let mut matches = window.find_all_by_label(label);
        matches.sort_by(|a, b| {
            b.bounds()
                .origin
                .y
                .partial_cmp(&a.bounds().origin.y)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let bounds = matches
            .first()
            .unwrap_or_else(|| panic!("no element labelled {label:?}"))
            .bounds();
        bounds.origin + point(bounds.size.width / 2., bounds.size.height / 2.)
    })
    .expect("the window is open")
}

/// Click through the menubar and the About dialog, which exercises the action
/// dispatch path the menu items use.
fn menus_and_dialogs(dir: &Path) {
    let mut cx = context();
    let window = open_graph_window(&mut cx, None, 940., 790.);
    render(&mut cx, window, dir, "menu-0-start");

    click_label(&mut cx, window, "File");
    render(&mut cx, window, dir, "menu-1-file");
    render(&mut cx, window, dir, "menu-1-file-2");

    click_label(&mut cx, window, "View");
    render(&mut cx, window, dir, "menu-1-view");

    click_label(&mut cx, window, "Help");
    render(&mut cx, window, dir, "menu-1-open");

    let about = label_center(&mut cx, window, "About");
    click_at(&mut cx, window, about);
    // Draw twice: the dialog's entrance animation starts at zero opacity.
    render(&mut cx, window, dir, "menu-2-about");
    render(&mut cx, window, dir, "menu-2-about-2");

    let open = cx
        .update_window(window, |_, window, cx| {
            gpui_kit::component::WindowExt::has_active_dialog(window, cx)
        })
        .expect("the window is open");
    assert!(open, "clicking Help > About must open the About dialog");
    println!("menu: Help > About opened the dialog");
}

fn label_center(
    cx: &mut HeadlessAppContext,
    window: AnyWindowHandle,
    label: &str,
) -> Point<gpui_kit::Pixels> {
    cx.update_window(window, |_, window, _| {
        let bounds = window.find_by_label(label).bounds();
        bounds.origin + point(bounds.size.width / 2., bounds.size.height / 2.)
    })
    .unwrap_or_else(|_| panic!("no element labelled {label:?}"))
}

fn click_label(cx: &mut HeadlessAppContext, window: AnyWindowHandle, label: &str) {
    let at = label_center(cx, window, label);
    click_at(cx, window, at);
}

fn click_at(cx: &mut HeadlessAppContext, window: AnyWindowHandle, at: Point<gpui_kit::Pixels>) {
    let modifiers = Modifiers::default();
    cx.update_window(window, |_, window, cx| {
        window.dispatch_event(
            PlatformInput::MouseDown(MouseDownEvent {
                button: MouseButton::Left,
                position: at,
                modifiers,
                click_count: 1,
                first_mouse: false,
            }),
            cx,
        );
        window.dispatch_event(
            PlatformInput::MouseUp(MouseUpEvent {
                button: MouseButton::Left,
                position: at,
                modifiers,
                click_count: 1,
            }),
            cx,
        );
    })
    .expect("the window is open");
}

/// Where snapshots go, or `None` when the run did not ask for any.
fn snapshot_dir() -> Option<PathBuf> {
    let dir = PathBuf::from(std::env::var_os("G3DATA_SNAPSHOT_DIR")?);
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir)
}

/// A headless application with the component library, its assets and the
/// offscreen renderer initialized.
fn context() -> HeadlessAppContext {
    let mut cx = HeadlessAppContext::with_platform(
        gpui_kit::platform::current_platform(true).text_system(),
        Arc::new(gpui_kit::assets::Assets),
        headless_renderer,
    );
    cx.update(g3data_rs::init);
    cx
}

/// The offscreen renderer, on the platforms that have one.
///
/// `gpui_kit::platform::current_headless_renderer()` answers this for macOS
/// (Metal) and Linux (WGPU); on Windows the default engine returns
/// `Ok(None)` and the harness used to panic with "no HeadlessRenderer
/// configured". The same WGPU renderer is a normal crate there (see
/// `Cargo.toml`), so the default engine gets it directly. `gpui-fast` instead
/// exposes its native Direct3D 11 renderer through the platform function, so
/// that engine must not be given the default engine's WGPU renderer.
fn headless_renderer() -> anyhow::Result<Option<Box<dyn gpui_kit::PlatformHeadlessRenderer>>> {
    #[cfg(all(target_os = "windows", not(feature = "gpui-fast")))]
    {
        gpui_wgpu::WgpuHeadlessRenderer::new()
            .map(|renderer| Some(Box::new(renderer) as Box<dyn gpui_kit::PlatformHeadlessRenderer>))
    }
    #[cfg(any(not(target_os = "windows"), feature = "gpui-fast"))]
    {
        gpui_kit::platform::current_headless_renderer()
    }
}

fn open_graph_window(
    cx: &mut HeadlessAppContext,
    initial: Option<InitialImage>,
    width: f32,
    height: f32,
) -> AnyWindowHandle {
    open_graph_window_with(cx, initial, LoadOptions::default(), width, height)
}

fn open_graph_window_with(
    cx: &mut HeadlessAppContext,
    initial: Option<InitialImage>,
    options: LoadOptions,
    width: f32,
    height: f32,
) -> AnyWindowHandle {
    let pending = cx.update(|cx| {
        gpui_kit::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                    Default::default(),
                    size(px(width), px(height)),
                ))),
                focus: false,
                show: false,
                ..Default::default()
            },
            cx,
            move |window, cx| cx.new(|cx| G3dataView::new(window, cx, options, initial)),
        )
    });
    let handle = cx
        .foreground_executor()
        .block_test(pending)
        .expect("the headless platform must open a window")
        .0;
    cx.run_until_parked();
    handle
}

fn render(cx: &mut HeadlessAppContext, handle: AnyWindowHandle, dir: &Path, name: &str) {
    // Let entrance and menu animations settle so the frame shows the resting
    // state rather than the first millisecond of a fade.
    cx.advance_clock(std::time::Duration::from_millis(300));
    cx.update_window(handle, |_, window, cx| window.render_frame(cx))
        .expect("the window must still be open");
    let image = cx
        .capture_screenshot(handle)
        .expect("offscreen rendering must be available");
    let path = dir.join(format!("{name}.png"));
    image.save(&path).expect("the snapshot must be writable");
    println!("snapshot: {}", path.display());
}

/// A file from the `tests/fixtures/` fixture set, if it is present.
fn fixture(name: &str) -> Option<PathBuf> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name);
    path.is_file().then_some(path)
}

/// The sample figure shipped with the repository, if there is one.
fn sample_image() -> Option<PathBuf> {
    fixture("example_figure.png")
}
