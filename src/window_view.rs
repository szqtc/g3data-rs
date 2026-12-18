//! The window: menubar, side panels, and the image viewport.

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::rc::{Rc, Weak};

use gpui::{
    canvas, div, point, prelude::*, px, rgb, size, transparent_black, AnyWindowHandle, App, Bounds,
    ContentMask, Context, CursorStyle, Entity, FocusHandle, Focusable as _, IntoElement,
    KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement, Pixels,
    Point, Render, ScrollEvent, SharedString, Styled, Subscription, Window,
};

use gpui_kit::component::{
    button::{Button, ButtonVariants as _},
    checkbox::Checkbox,
    h_flex,
    input::{Input, InputEvent, InputState},
    label::Label,
    link::Link,
    menu::{DropdownMenu as _, PopupMenu, PopupMenuItem},
    radio::{Radio, RadioGroup},
    separator::Separator,
    v_flex, Disableable, Selectable, Sizable, WindowExt as _,
};

use crate::actions;
use crate::image_doc::{self, ImageDoc};
use crate::model::{self, ControlPoints, LoadOptions, PointOrdering};
use crate::screenshot::{self, Capture};
use crate::theme;
use crate::values_view::{self, ValuesView};
use crate::vector;
use crate::InitialImage;

/// Size of the zoom lens, as in the original (`ZOOMPIXSIZE`).
const ZOOM_PIX_SIZE: f32 = 200.0;
/// Magnification of the zoom lens (`ZOOMFACTOR`).
const ZOOM_FACTOR: f32 = 4.0;
/// Smallest display zoom: keeps a wildly oversized scan usable.
const MIN_VIEW_ZOOM: f32 = 0.02;
/// Largest display zoom. Past the point where one image pixel covers more than
/// a screen pixel there is nothing left to reveal, only interpolation.
const MAX_VIEW_ZOOM: f32 = 8.0;
/// Multiplier applied by one zoom step (menu item, ⌘+ / ⌘-, or one wheel notch).
const ZOOM_STEP: f32 = 1.25;
/// Width of the `-` / `+` buttons under "View zoom".
///
/// Both are set explicitly so they match: a content-sized button is as wide as
/// its label, and `-` is about half the width of `+` in every UI font, which
/// made the pair look misaligned (the minus button visibly narrower).
const ZOOM_BUTTON_WIDTH: f32 = 26.0;
/// Ceiling for a re-rendered page: 64 megapixels is 256 MB once decoded.
const MAX_DETAIL_PIXELS: f64 = 64_000_000.0;
/// Ceiling for the resolution itself, past which a page gains nothing.
const MAX_DETAIL_DPI: f32 = 1600.0;
/// Ceiling for one side of the render, well inside GPU texture limits.
const MAX_DETAIL_SIDE: f64 = 12_000.0;
/// Thickness of the scrollbars drawn over the image viewport.
const SCROLLBAR: f32 = 12.0;
const MIN_THUMB: f32 = 24.0;

/// Key context of the whole graph window.
///
/// The arrow-key bindings carry it, so they fire while the focus is anywhere in
/// this window (the image, the menubar, the window root) but not in the axis
/// entries: those bind the arrows themselves with the deeper `Input` context,
/// which wins over this one.
pub const WINDOW_KEY_CONTEXT: &str = "G3data";

/// How far one arrow key press moves the crosshair, in image pixels.
///
/// One image pixel at 100 % and above. Below 100 % the image is scaled down, so
/// a single image pixel can be less than a screen pixel and the crosshair would
/// appear not to move; the step then grows to at least one screen pixel.
fn nudge_step(zoom: f32) -> i32 {
    if zoom >= 1.0 {
        1
    } else {
        (1.0 / zoom.max(MIN_VIEW_ZOOM)).round().max(1.0) as i32
    }
}

/// Move the placement crosshair by one step, clamped to the image.
fn nudged_cursor(cursor: (i32, i32), dx: i32, dy: i32, width: u32, height: u32) -> (i32, i32) {
    let max_x = width.saturating_sub(1) as i32;
    let max_y = height.saturating_sub(1) as i32;
    (
        (cursor.0 + dx).clamp(0, max_x),
        (cursor.1 + dy).clamp(0, max_y),
    )
}

/// Where a click places a point.
///
/// Normally that is the pointer. After the arrow keys have moved the crosshair,
/// the point follows the crosshair instead, so the pixel that was aimed at is
/// the one recorded even though the mouse itself never moved.
fn click_target(
    keyboard_nudged: bool,
    crosshair: Option<(i32, i32)>,
    pointer: Option<(i32, i32)>,
) -> Option<(i32, i32)> {
    if keyboard_nudged {
        crosshair.or(pointer)
    } else {
        pointer
    }
}

#[derive(Clone, Copy, Debug)]
enum ScrollDrag {
    Vertical { grab: f32 },
    Horizontal { grab: f32 },
}

/// Geometry of the scrollbars for a given viewport size.
#[derive(Clone, Copy, Debug, Default)]
struct ScrollMetrics {
    max: Point<f32>,
    vertical: Option<(Bounds<Pixels>, Bounds<Pixels>)>,
    horizontal: Option<(Bounds<Pixels>, Bounds<Pixels>)>,
}

/// Everything the digitized values are computed from, so the values window can
/// skip a rebuild when a notification was about something else (the graph
/// window notifies on every mouse move).
#[derive(Clone)]
pub(crate) struct ValuesKey {
    // Rc::make_mut invalidates weak references on every edit, without
    // keeping a second copy of the entire point list in the table.
    points: Weak<Vec<(f64, f64)>>,
    control: ControlPoints,
    x_log: bool,
    y_log: bool,
}

impl PartialEq for ValuesKey {
    fn eq(&self, other: &Self) -> bool {
        self.points.ptr_eq(&other.points)
            && self.control == other.control
            && self.x_log == other.x_log
            && self.y_log == other.y_log
    }
}

pub struct G3dataView {
    doc: Option<ImageDoc>,

    load_options: LoadOptions,
    document_generation: u64,
    load_generation: u64,
    /// Dimensions of the first raster, which defines the measurement coordinates.
    measurement_size: (u32, u32),

    control: ControlPoints,
    /// The four axis-value fields, from the component library's input engine.
    entries: Vec<Entity<InputState>>,
    /// Text waiting to be written into an entry. `InputState::set_value` needs
    /// a window, and several call sites (a background load, an observer) do not
    /// have one, so the text is pushed in at the next render instead.
    pending_text: [Option<SharedString>; 4],
    entry_enabled: [bool; 4],
    pending: Option<usize>,

    points: Rc<Vec<(f64, f64)>>,
    /// Index into `points` of the point selected in the values table, which is
    /// drawn with a ring around it so a row can be found on the image.
    highlight: Option<usize>,

    x_log: bool,
    y_log: bool,
    ordering: PointOrdering,

    full_screen: bool,

    scroll: Point<f32>,
    /// Display pixels per image pixel. Set so that a freshly opened image fits
    /// the viewport; 1.0 means one image pixel per logical pixel.
    zoom: f32,
    /// The current image has not been fitted to the viewport yet.
    fit_pending: bool,
    /// A callback that performs the fit once the viewport has been measured.
    fit_scheduled: bool,
    /// A higher-resolution render of a vector page is in flight.
    detail_job: bool,
    /// Device pixels per logical pixel, refreshed from the window each frame.
    /// A vector page is only worth re-rendering once one image pixel has to
    /// cover more than one device pixel.
    screen_scale: f32,
    cursor: Option<(i32, i32)>,
    /// The arrow keys have moved the crosshair away from the pointer: the
    /// crosshair is drawn, and a click places the point there instead of under
    /// the pointer, until the mouse moves again.
    keyboard_nudged: bool,
    status: [String; 2],

    viewport_bounds: Rc<Cell<Bounds<Pixels>>>,
    image_origin: Rc<Cell<Point<Pixels>>>,
    drag: Option<ScrollDrag>,

    error_message: Option<SharedString>,
    opening_values: bool,
    /// The "Values" window opened from this one, if any. Kept so a second click
    /// on View refreshes that window instead of stacking another one. The handle
    /// names the window's `Root`; the entity is the view it wraps.
    values_window: Option<(AnyWindowHandle, gpui::Entity<ValuesView>)>,

    focus: FocusHandle,
    image_focus: FocusHandle,
    last_title: Option<String>,
    /// Window bounds of the previous frame, to notice a resize (macOS titlebar
    /// repair).
    #[cfg(target_os = "macos")]
    last_window_bounds: Option<Bounds<Pixels>>,
    /// Whether the window was active on the previous frame.
    #[cfg(target_os = "macos")]
    was_active: bool,
    /// When the fullscreen action last ran, to swallow a second toggle that
    /// would land in the middle of AppKit's transition.
    fullscreen_toggled_at: Option<std::time::Instant>,
    /// When the window last changed size, so the macOS titlebar repair can
    /// wait for a live resize to settle before touching AppKit.
    #[cfg(target_os = "macos")]
    titlebar_resize_at: Option<std::time::Instant>,
    _subscriptions: Vec<Subscription>,
}

impl G3dataView {
    pub fn new(
        window: &mut Window,
        cx: &mut Context<Self>,
        options: LoadOptions,
        initial: Option<InitialImage>,
    ) -> Self {
        // The axis fields are the component library's single-line inputs. The
        // state owns the editing engine (caret, selection, paste, undo); the
        // `Input` element only presents it.
        let entries: Vec<Entity<InputState>> = (0..4)
            .map(|_| cx.new(|cx| InputState::new(window, cx)))
            .collect();

        let mut subscriptions = Vec::new();
        for (index, entry) in entries.iter().enumerate() {
            subscriptions.push(cx.subscribe(
                entry,
                move |this: &mut Self, _entry, event: &InputEvent, cx| {
                    if matches!(event, InputEvent::Change) {
                        this.control_value_changed(index, cx);
                    }
                },
            ));
        }

        let mut control = ControlPoints::default();
        let mut entry_enabled = [false; 4];
        for (index, value) in options.control_point_coords.iter().enumerate() {
            if let Some(value) = value {
                control.values[index] = *value;
                control.filled[index] = true;
                entry_enabled[index] = true;
            }
        }

        for (entry, value) in entries.iter().zip(options.control_point_coords.iter()) {
            let text = value.map(format_number).unwrap_or_default();
            entry.update(cx, |entry, cx| entry.set_value(text, window, cx));
        }

        let mut this = Self {
            doc: None,
            x_log: options.x_is_log,
            y_log: options.y_is_log,
            load_options: options.clone(),
            control,
            entries,
            pending_text: Default::default(),
            entry_enabled,
            pending: None,
            points: Rc::default(),
            highlight: None,
            ordering: PointOrdering::None,
            full_screen: false,
            scroll: point(0.0, 0.0),
            zoom: 1.0,
            fit_pending: false,
            fit_scheduled: false,
            detail_job: false,
            document_generation: 0,
            load_generation: 0,
            measurement_size: (1, 1),
            screen_scale: 1.0,
            cursor: None,
            keyboard_nudged: false,
            status: Default::default(),
            viewport_bounds: Rc::new(Cell::new(Bounds::default())),
            image_origin: Rc::new(Cell::new(point(px(0.), px(0.)))),
            drag: None,
            error_message: None,
            opening_values: false,
            values_window: None,
            focus: cx.focus_handle(),
            image_focus: cx.focus_handle(),
            last_title: None,
            #[cfg(target_os = "macos")]
            last_window_bounds: None,
            #[cfg(target_os = "macos")]
            was_active: false,
            fullscreen_toggled_at: None,
            #[cfg(target_os = "macos")]
            titlebar_resize_at: None,
            _subscriptions: subscriptions,
        };

        match initial {
            Some(InitialImage::Path(path)) => this.load_document(path, options.clone(), cx),
            Some(InitialImage::Loaded(doc)) => this.install_document(doc, &options, cx),
            None => {}
        }

        this
    }

    fn has_image(&self) -> bool {
        self.doc.is_some()
    }

    fn load_options_snapshot(&self) -> LoadOptions {
        self.load_options.clone()
    }

    fn load_document(&mut self, path: PathBuf, options: LoadOptions, cx: &mut Context<Self>) {
        self.load_generation += 1;
        let generation = self.load_generation;
        cx.spawn(async move |this, cx| {
            let load_options = options.clone();
            let loaded = cx
                .background_spawn(async move { image_doc::load(&path, &load_options) })
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.load_generation == generation {
                    match loaded {
                        Ok(doc) => this.install_document(doc, &options, cx),
                        Err(message) => this.show_error(message, cx),
                    }
                }
            });
        })
        .detach();
    }

    fn raster_scale(&self) -> (f64, f64) {
        self.doc.as_ref().map_or((1.0, 1.0), |doc| {
            (
                f64::from(doc.width) / f64::from(self.measurement_size.0),
                f64::from(doc.height) / f64::from(self.measurement_size.1),
            )
        })
    }

    fn measurement_position(&self, x: i32, y: i32) -> (f64, f64) {
        let (sx, sy) = self.raster_scale();
        (f64::from(x) / sx, f64::from(y) / sy)
    }

    /// Install an already decoded image, discarding every measurement made on
    /// the previous one. Shared by file loading and in-memory screenshots.
    fn install_document(&mut self, doc: ImageDoc, options: &LoadOptions, cx: &mut Context<Self>) {
        self.load_generation += 1;
        self.document_generation += 1;
        self.detail_job = false;
        self.measurement_size = (doc.width, doc.height);
        self.load_options = options.clone();
        self.doc = Some(doc);
        self.points = Rc::default();
        self.highlight = None;
        self.control = ControlPoints::default();
        self.entry_enabled = [false; 4];
        self.pending = None;
        self.scroll = point(0.0, 0.0);
        self.zoom = 1.0;
        self.fit_pending = true;
        self.cursor = None;
        self.keyboard_nudged = false;
        self.status = Default::default();
        self.x_log = options.x_is_log;
        self.y_log = options.y_is_log;

        for index in 0..4 {
            let preset = options.control_point_coords[index];
            // The entries were created with these values already, so setting
            // them again does not emit a change event: record the state here.
            self.control.filled[index] = preset.is_some();
            if let Some(value) = preset {
                self.control.values[index] = value;
                self.entry_enabled[index] = true;
            }
            let text = preset.map(format_number).unwrap_or_default();
            self.set_entry_text(index, text);
        }

        self.error_message = None;
        cx.notify();
    }

    /// Queue an error to be shown in a modal alert dialog.
    ///
    /// The dialog is opened from `render`, once the window exists: errors can
    /// be raised while `Self::new` runs, before the window's presentation layer
    /// is installed, and a dialog opened there would be lost.
    fn show_error(&mut self, message: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.error_message = Some(message.into());
        cx.notify();
    }

    /// Queue text for one of the axis-value inputs.
    fn set_entry_text(&mut self, index: usize, text: impl Into<SharedString>) {
        self.pending_text[index] = Some(text.into());
    }

    /// Open decoded image bytes: in this window when it is empty, otherwise in
    /// a new window, exactly like File > Open.
    fn open_image_bytes(&mut self, bytes: Vec<u8>, name: &str, cx: &mut Context<Self>) {
        let options = self.load_options_snapshot();
        match image_doc::from_bytes(&bytes, name, &options) {
            Ok(doc) => {
                if self.doc.is_none() {
                    self.install_document(doc, &options, cx);
                } else {
                    crate::open_window_for_doc(cx, doc, options);
                }
            }
            Err(message) => self.show_error(message, cx),
        }
    }

    /// File > Paste Image: read an image from the system clipboard.
    fn do_paste_image(&mut self, cx: &mut Context<Self>) {
        let bytes = clipboard_image(cx.read_from_clipboard());

        let Some(bytes) = bytes else {
            let screenshot_hint = if cfg!(target_os = "macos") {
                "Control+Shift+Command+4"
            } else if cfg!(target_os = "windows") {
                "Win+Shift+S"
            } else {
                "your desktop's screenshot shortcut"
            };
            self.show_error(
                format!(
                    "The clipboard contains no image. Take a screenshot with \
                     {screenshot_hint}, or copy an image from another \
                     application, then paste it here."
                ),
                cx,
            );
            return;
        };
        self.open_image_bytes(bytes, "Pasted image", cx);
    }

    /// File > Capture Screen...: hand the region selection to the desktop, then
    /// treat the result exactly like a pasted image.
    ///
    /// The subprocess runs on the background executor so the UI stays
    /// responsive while the user drags out a rectangle. Our own window steps
    /// aside first, otherwise it would cover the graph being captured.
    fn do_capture_screen(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // A cancelled capture must not load a stale image left on the clipboard.
        let previous = clipboard_image(cx.read_from_clipboard());

        #[cfg(target_os = "macos")]
        cx.hide();
        #[cfg(target_os = "linux")]
        window.minimize_window();

        cx.spawn_in(window, async move |this, async_cx| {
            // Let the hide/minimize animation finish before the desktop's
            // selection overlay freezes the screen.
            async_cx
                .background_executor()
                .timer(std::time::Duration::from_millis(200))
                .await;
            let captured = async_cx
                .background_spawn(async move { screenshot::capture() })
                .await;

            // Restore the window on every path, including cancellation.
            let _ = async_cx.update(|window, app| {
                window.activate_window();
                app.activate(true);
                // Hiding the application for the capture can leave the window
                // without its titlebar; re-assert it on the way back.
                #[cfg(target_os = "macos")]
                if !window.is_fullscreen() && !window.is_simple_fullscreen() {
                    window.set_native_titlebar_visibility(true);
                }
            });

            let result: Result<(Vec<u8>, &'static str), String> = match captured {
                Err(message) => Err(message),
                Ok(Capture::Cancelled) => return,
                Ok(Capture::Bytes(bytes)) => Ok((bytes, "Screenshot")),
                Ok(Capture::File(path)) => {
                    let bytes = std::fs::read(&path);
                    let _ = std::fs::remove_file(&path);
                    bytes
                        .map(|bytes| (bytes, "Screenshot"))
                        .map_err(|error| format!("Could not read the screenshot: {error}"))
                }
                Ok(Capture::Clipboard) => {
                    let current = async_cx
                        .update(|_window, app| clipboard_image(app.read_from_clipboard()))
                        .ok()
                        .flatten();
                    match current {
                        Some(bytes) if Some(&bytes) != previous.as_ref() => {
                            Ok((bytes, "Screenshot"))
                        }
                        _ => Err("No new screenshot appeared on the clipboard. The capture \
                             may have been cancelled or blocked by Screen Recording \
                             permissions."
                            .to_string()),
                    }
                }
            };

            match result {
                Ok((bytes, name)) => {
                    let _ = this.update(async_cx, |this, cx| {
                        this.open_image_bytes(bytes, name, cx);
                    });
                }
                Err(message) => {
                    let _ = this.update(async_cx, |this, cx| this.show_error(message, cx));
                }
            }
        })
        .detach();
    }

    // ---------------------------------------------------------------- values

    fn control_value_changed(&mut self, index: usize, cx: &mut Context<Self>) {
        let text = self.entries[index].read(cx).value();
        let value = model::parse_axis_value(&text);
        self.control.filled[index] = value.is_some();
        self.control.values[index] = value.unwrap_or_default();
        self.refresh_status();
        cx.notify();
    }

    fn refresh_status(&mut self) {
        let Some((x, y)) = self.cursor else {
            self.status = Default::default();
            return;
        };
        if !self.control.is_calibrated(self.x_log, self.y_log) {
            self.status = Default::default();
            return;
        }

        let (x, y) = self.measurement_position(x, y);
        let value = model::calc_point_value(x, y, &self.control, self.x_log, self.y_log);
        self.status = [model::format_status(value.x), model::format_status(value.y)];
    }

    /// The digitized points in graph coordinates, ordered as requested.
    pub(crate) fn values_in(&self, ordering: PointOrdering) -> Vec<model::PointValue> {
        let mut values: Vec<model::PointValue> = self
            .points
            .iter()
            .map(|(x, y)| model::calc_point_value(*x, *y, &self.control, self.x_log, self.y_log))
            .collect();

        model::order_points(&mut values, ordering);
        values
    }

    /// The digitized points in graph coordinates, in export order.
    fn sorted_values(&self) -> Vec<model::PointValue> {
        self.values_in(self.ordering)
    }

    /// The table rows for the values window: the computed value plus the index
    /// of the picked point it came from, ordered like the export.
    ///
    /// Each row also carries how many decimals it is worth printing, from the
    /// picking error at that very pixel: a linear axis resolves the same number
    /// of digits everywhere, while a logarithmic one gains a digit per decade.
    pub(crate) fn rows_in(&self, ordering: PointOrdering) -> Vec<values_view::Row> {
        if !self.control.is_calibrated(self.x_log, self.y_log) {
            return Vec::new();
        }
        let mut rows: Vec<values_view::Row> = self
            .points
            .iter()
            .enumerate()
            .map(|(source, (x, y))| {
                let error = model::calc_point_error(*x, *y, &self.control, self.x_log, self.y_log);
                values_view::Row {
                    value: model::calc_point_value(*x, *y, &self.control, self.x_log, self.y_log),
                    source,
                    places: [
                        model::places_for_error(error.x),
                        model::places_for_error(error.y),
                    ],
                }
            })
            .collect();

        model::order_by(&mut rows, ordering, |row| &row.value);
        rows
    }

    /// The export order, shared with the values window so both agree.
    pub(crate) fn ordering(&self) -> PointOrdering {
        self.ordering
    }

    /// Mark the point the values table has selected, or clear the mark.
    ///
    /// `index` is a position in `points` (pick order). Out-of-range indices and
    /// an empty point list both mean "nothing selected", so a table that is one
    /// update behind can never draw a ring around the wrong point.
    pub(crate) fn set_highlight(&mut self, index: Option<usize>, cx: &mut Context<Self>) {
        let index = index.filter(|index| *index < self.points.len());
        if self.highlight == index {
            return;
        }
        self.highlight = index;
        cx.notify();
    }

    /// Drop a highlight that no longer points at anything.
    fn clamp_highlight(&mut self) {
        if self
            .highlight
            .is_some_and(|index| index >= self.points.len())
        {
            self.highlight = None;
        }
    }

    /// Adopt `ordering` from a control outside this view (the values window).
    ///
    /// Notifying makes the values window pick the change up through its
    /// observer, exactly as it does when the radio buttons here are clicked.
    pub(crate) fn set_ordering(&mut self, ordering: PointOrdering, cx: &mut Context<Self>) {
        if self.ordering == ordering {
            return;
        }
        self.ordering = ordering;
        cx.notify();
    }

    /// Everything `values_in` reads, for the values window's change detector.
    pub(crate) fn values_key(&self) -> ValuesKey {
        ValuesKey {
            points: Rc::downgrade(&self.points),
            control: self.control,
            x_log: self.x_log,
            y_log: self.y_log,
        }
    }

    /// The values window's contents, captured for a given ordering.
    pub(crate) fn snapshot_in(&self, ordering: PointOrdering) -> values_view::Snapshot {
        values_view::Snapshot {
            rows: self.rows_in(ordering),
            key: self.values_key(),
            save_directory: self.save_directory(),
            name: self
                .doc
                .as_ref()
                .map(|doc| doc.name.clone())
                .unwrap_or_else(|| "untitled".to_string()),
        }
    }

    /// Where Save As starts: next to the source image, or the user's home
    /// directory when the image has no file (a screenshot or a paste).
    pub(crate) fn save_directory(&self) -> PathBuf {
        self.doc
            .as_ref()
            .and_then(|doc| doc.path.as_ref())
            .and_then(|path| path.parent().map(Path::to_path_buf))
            .unwrap_or_else(default_save_directory)
    }

    // ------------------------------------------------------------ file menu

    fn do_open(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let options = self.load_options_snapshot();
        let use_fallback = crate::file_dialog::prefer_fallback();
        let rx = if use_fallback {
            None
        } else {
            Some(cx.prompt_for_paths(gpui::PathPromptOptions {
                files: true,
                directories: false,
                multiple: true,
                prompt: Some(SharedString::from("Open Image")),
            }))
        };

        cx.spawn(async move |this, cx| {
            let fallback = |cx: &mut gpui::AsyncApp| {
                cx.background_spawn(async { crate::file_dialog::open_paths("Open Image", true) })
            };

            let result = match rx {
                None => fallback(cx).await,
                Some(rx) => match rx.await {
                    Ok(Ok(paths)) => Ok(paths),
                    Ok(Err(_)) if crate::file_dialog::can_fall_back() => fallback(cx).await,
                    Ok(Err(error)) => Err(format!("Could not open the file dialog: {error:#}")),
                    Err(_) => return,
                },
            };

            let paths = match result {
                Ok(Some(paths)) => paths,
                Ok(None) => return,
                Err(message) => {
                    let _ = this.update(cx, |this, cx| this.show_error(message, cx));
                    return;
                }
            };

            let mut paths = paths.into_iter();
            if let Some(first) = paths.next() {
                let _ = this.update(cx, |this, cx| {
                    if this.has_image() {
                        crate::open_window_for_path(cx, first, options.clone());
                    } else {
                        this.load_document(first, options.clone(), cx);
                    }
                });
            }
            for path in paths {
                cx.update(|cx| crate::open_window_for_path(cx, path, options.clone()));
            }
        })
        .detach();
    }

    fn do_save_as(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        // Without a calibration the conversion has no scale (and divides by
        // zero on the unset reference positions), so the file would contain
        // nothing but NaNs. Check this before the point count: placing points
        // is pointless until the axes are known, and reporting it first saves
        // the user a second error round-trip.
        if !self.control.is_calibrated(self.x_log, self.y_log) {
            self.error_message = Some(SharedString::from(
                "Axes are not calibrated. Set four valid reference points and axis values before saving.",
            ));
            cx.notify();
            return;
        }
        if self.points.is_empty() {
            self.error_message = Some(SharedString::from(
                "There are no points to save yet. Click on the graph to add some.",
            ));
            cx.notify();
            return;
        }

        let directory = self.save_directory();

        let values = self.sorted_values();
        let use_fallback = crate::file_dialog::prefer_fallback();
        let rx = if use_fallback {
            None
        } else {
            Some(cx.prompt_for_new_path(&directory, Some("untitled.txt")))
        };
        let fallback_directory = directory.clone();

        cx.spawn(async move |this, cx| {
            let fallback = |cx: &mut gpui::AsyncApp| {
                let directory = fallback_directory.clone();
                cx.background_spawn(async move {
                    crate::file_dialog::save_path("Save File", &directory, Some("untitled.txt"))
                })
            };

            let result = match rx {
                None => fallback(cx).await,
                Some(rx) => match rx.await {
                    Ok(Ok(path)) => Ok(path),
                    Ok(Err(_)) if crate::file_dialog::can_fall_back() => fallback(cx).await,
                    Ok(Err(error)) => Err(format!("Could not open the save dialog: {error:#}")),
                    Err(_) => return,
                },
            };

            let path = match result {
                Ok(Some(path)) => path,
                Ok(None) => return,
                Err(message) => {
                    let _ = this.update(cx, |this, cx| this.show_error(message, cx));
                    return;
                }
            };
            // The extension decides the format: `.csv` gets a `x,y` header row,
            // `.npy` a NumPy float64 array of shape (n, 2), everything else the
            // original space-separated text.
            let bytes = model::encode_export(&path, &values);
            let result = std::fs::write(&path, bytes);
            let _ = this.update(cx, |this, cx| {
                if let Err(error) = result {
                    this.error_message =
                        Some(format!("Could not save '{}': {error}", path.display()).into());
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// View: list the digitized points in their own window, or refresh the one
    /// that is already open.
    ///
    /// The table only makes sense once the axes are calibrated: before that
    /// every value is a NaN from a degenerate transform.
    fn do_view_values(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.control.is_calibrated(self.x_log, self.y_log) {
            self.error_message = Some(SharedString::from(
                "Axes are not calibrated. Set four valid reference points and axis values before viewing the values.",
            ));
            cx.notify();
            return;
        }
        if self.points.is_empty() {
            self.error_message = Some(SharedString::from(
                "There are no points to view yet. Click on the graph to add some.",
            ));
            cx.notify();
            return;
        }

        let self_ordering = self.ordering;
        if let Some((handle, view)) = self.values_window.as_ref() {
            let window_id = handle.window_id();
            if cx
                .windows()
                .iter()
                .any(|window| window.window_id() == window_id)
            {
                let snapshot = self.snapshot_in(self_ordering);
                let view = view.clone();
                view.update(cx, |view, cx| {
                    view.refresh(snapshot, self_ordering, cx);
                });
                // Bring the existing window to the front instead of opening a
                // second one. The handle is stale only if it just closed; the
                // failure is the notice we need.
                let handle = *handle;
                let _ = handle.update(cx, |_root, window, _cx| window.activate_window());
                return;
            }
            // The window was closed behind our back; forget the stale handle.
            self.values_window = None;
        }

        if self.opening_values {
            return;
        }
        self.opening_values = true;
        let graph = cx.entity();
        let pending = values_view::open(cx, window.window_handle(), graph);
        cx.spawn(async move |this, cx| {
            let result = pending.await;
            let _ = this.update(cx, |this, cx| {
                this.opening_values = false;
                match result {
                    Ok((handle, view)) => this.values_window = Some((handle, view)),
                    Err(error) => {
                        this.error_message =
                            Some(format!("Could not open the values window: {error:#}").into());
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    fn do_close(&mut self, window: &mut Window) {
        window.remove_window();
    }

    /// Drop the current page and every measurement made on it, leaving the
    /// window open in the same state as a freshly launched empty window.
    /// Unlike `do_close`, the window itself stays alive so another file can
    /// be opened (or dropped) into it.
    fn close_image(&mut self, cx: &mut Context<Self>) {
        self.load_generation += 1;
        self.document_generation += 1;
        self.doc = None;
        self.points = Rc::default();
        self.highlight = None;
        self.control = ControlPoints::default();
        self.entry_enabled = [false; 4];
        self.pending = None;
        self.cursor = None;
        self.keyboard_nudged = false;
        self.status = Default::default();
        for index in 0..4 {
            self.set_entry_text(index, "");
        }
        self.scroll = point(0.0, 0.0);
        self.zoom = 1.0;
        self.fit_pending = false;
        self.fit_scheduled = false;
        self.detail_job = false;
        self.drag = None;
        self.error_message = None;
        cx.notify();
    }

    /// An image file was dropped onto the window.
    ///
    /// An empty window loads the file in place; a window that already shows a
    /// graph opens it in a new window, exactly like File > Open.
    fn accept_dropped_paths(&mut self, paths: &gpui::ExternalPaths, cx: &mut Context<Self>) {
        let Some(path) = paths.paths().iter().find(|path| path.is_file()).cloned() else {
            self.error_message = Some(SharedString::from(
                "Only image files can be opened by dropping them here.",
            ));
            cx.notify();
            return;
        };

        let options = self.load_options_snapshot();
        if self.doc.is_none() {
            self.load_document(path, options, cx);
        } else {
            crate::open_window_for_path(cx, path, options);
        }
    }

    fn do_about(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        Self::about_dialog(window, cx);
    }

    fn set_control_pending(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.pending = Some(index);
        if self.has_image() {
            window.focus(&self.image_focus, cx);
        }
        cx.notify();
    }

    fn toggle_full_screen(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // AppKit cannot re-enter its fullscreen animation; a second request
        // while the first one runs can leave the window without its native
        // titlebar. Ignore a toggle that lands inside the transition.
        let now = std::time::Instant::now();
        if self
            .fullscreen_toggled_at
            .is_some_and(|last| now.duration_since(last) < std::time::Duration::from_millis(600))
        {
            return;
        }
        self.fullscreen_toggled_at = Some(now);
        self.full_screen = !self.full_screen;
        window.toggle_fullscreen();
        cx.notify();
    }

    // -------------------------------------------------------------点 editing

    fn remove_last_point(&mut self, cx: &mut Context<Self>) {
        Rc::make_mut(&mut self.points).pop();
        self.clamp_highlight();
        cx.notify();
    }

    fn remove_all_points(&mut self, cx: &mut Context<Self>) {
        self.points = Rc::default();
        self.highlight = None;
        cx.notify();
    }

    /// Remove the points at the given indices.
    ///
    /// Called by the values window's Delete button. The indices are positions
    /// in `points` (pick order), which is why the table rows carry their source
    /// index around instead of just the value.
    pub(crate) fn remove_points(&mut self, sources: &[usize], cx: &mut Context<Self>) {
        if sources.is_empty() || self.points.is_empty() {
            return;
        }

        let mut doomed = vec![false; self.points.len()];
        let mut removed = 0;
        for &source in sources {
            if let Some(flag) = doomed.get_mut(source) {
                if !*flag {
                    *flag = true;
                    removed += 1;
                }
            }
        }
        if removed == 0 {
            return;
        }

        let mut index = 0;
        Rc::make_mut(&mut self.points).retain(|_| {
            let keep = !doomed[index];
            index += 1;
            keep
        });
        // Removing shifts every later index, so the selection cannot be kept
        // meaningful; the values window clears its selection for the same
        // reason and will turn the highlight off.
        self.highlight = None;
        cx.notify();
    }

    // -------------------------------------------------------- image geometry

    fn content_size(&self) -> Point<f32> {
        match &self.doc {
            Some(doc) => point(doc.width as f32 * self.zoom, doc.height as f32 * self.zoom),
            None => point(0.0, 0.0),
        }
    }

    /// Zoom by `factor`, keeping the image point under `anchor` (in window
    /// coordinates) where it is. `None` anchors on the middle of the viewport,
    /// which is what the menu entries and the keyboard shortcuts use.
    fn zoom_by(&mut self, factor: f32, anchor: Option<Point<Pixels>>, cx: &mut Context<Self>) {
        if self.doc.is_none() {
            return;
        }
        let view = self.viewport_bounds.get();
        if view.size.width <= px(8.) || view.size.height <= px(8.) {
            return;
        }

        let old = self.zoom.max(MIN_VIEW_ZOOM);
        let new = (old * factor).clamp(MIN_VIEW_ZOOM, MAX_VIEW_ZOOM);
        if (new - old).abs() <= f32::EPSILON * old {
            return;
        }

        let anchor = anchor
            .unwrap_or_else(|| view.origin + point(view.size.width / 2.0, view.size.height / 2.0));
        // Offset of the anchor inside the viewport, and the image coordinate
        // currently sitting under it.
        let off_x = (anchor.x - view.origin.x) / px(1.0);
        let off_y = (anchor.y - view.origin.y) / px(1.0);
        let image_x = (off_x + self.scroll.x) / old;
        let image_y = (off_y + self.scroll.y) / old;

        self.zoom = new;
        self.scroll = point(image_x * new - off_x, image_y * new - off_y);
        self.clamp_scroll();
        cx.notify();
        self.request_detail(cx);
    }

    /// Re-render a vector page when the zoom has outgrown the raster.
    ///
    /// A PDF has no fixed resolution, so instead of stretching the bitmap the
    /// page is rendered again at whatever resolution the current zoom needs —
    /// up to a memory ceiling. Rendering happens off the main thread and is
    /// delayed a little so that a whole zoom gesture only costs one pass. The
    /// target is computed *after* the delay: during a gesture the zoom keeps
    /// changing, and rendering for the zoom of the first wheel notch would
    /// still leave the page soft.
    fn request_detail(&mut self, cx: &mut Context<Self>) {
        if self.detail_job || self.detail_request().is_none() {
            return;
        }
        self.detail_job = true;
        let generation = self.document_generation;

        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(200))
                .await;

            // The caps make each pass smaller than the last one, so this
            // settles on its own; the bound is only a guard.
            for _ in 0..3 {
                let Ok(Some((path, options))) = this.update(cx, |this, _| {
                    (this.document_generation == generation)
                        .then(|| this.detail_request())
                        .flatten()
                }) else {
                    break;
                };
                let loaded = cx
                    .background_spawn(async move { image_doc::load(&path, &options) })
                    .await;
                let Ok(true) = this.update(cx, |this, cx| {
                    // The page rendered fine a moment ago; a failed re-render
                    // only means the extra detail is missing, not an error
                    // worth interrupting the user with.
                    if this.document_generation != generation {
                        return false;
                    }
                    if let Ok(doc) = loaded {
                        this.adopt_detail(doc, cx);
                        true
                    } else {
                        false
                    }
                }) else {
                    break;
                };
            }

            let _ = this.update(cx, |this, _| {
                if this.document_generation == generation {
                    this.detail_job = false;
                }
            });
        })
        .detach();
    }

    /// What a sharper render would have to look like, if any is needed.
    fn detail_request(&self) -> Option<(PathBuf, LoadOptions)> {
        let doc = self.doc.as_ref()?;
        // Bitmaps have nothing more to give; only vector pages can improve.
        let dpi = doc.dpi?;

        // How many device pixels one image pixel is currently stretched over.
        // At or below 1 the raster is still being downscaled and there is
        // nothing to gain; the default density is chosen so that a full-page
        // figure lands here on the first frame.
        let stretch = self.zoom * self.screen_scale.max(1.0);
        if stretch <= 1.0 {
            return None;
        }

        let pixels = doc.width as f64 * doc.height as f64;
        let side = doc.width.max(doc.height) as f64;
        // A little headroom over 1:1 so that nudging the zoom does not start
        // another pass for a few percent.
        let factor = (stretch as f64 * 1.1)
            .min((MAX_DETAIL_PIXELS / pixels).sqrt())
            .min(MAX_DETAIL_SIDE / side)
            .min((MAX_DETAIL_DPI / dpi) as f64);
        if factor < 1.15 {
            return None;
        }

        let mut options = self.load_options.clone();
        options.width = None;
        options.height = None;
        options.scale = Some(dpi as f64 * factor / vector::DPI as f64);
        Some((doc.path.clone()?, options))
    }

    /// Swap in a sharper render of the same page, keeping the view still.
    fn adopt_detail(&mut self, doc: ImageDoc, cx: &mut Context<Self>) {
        let Some(old) = self.doc.as_ref() else {
            return;
        };
        if old.path != doc.path {
            return;
        }
        let ratio = doc.width as f32 / old.width.max(1) as f32;
        if !(ratio.is_finite() && ratio > 1.0) {
            return;
        }

        let ratio_y = doc.height as f64 / old.height.max(1) as f64;
        self.doc = Some(doc);
        if let Some((x, y)) = self.cursor {
            self.cursor = Some((
                (x as f32 * ratio).round() as i32,
                (f64::from(y) * ratio_y).round() as i32,
            ));
        }
        // Same pixels on screen: the zoom shrinks by exactly the ratio.
        self.zoom /= ratio;
        self.clamp_scroll();
        self.refresh_status();
        cx.notify();
    }

    /// Return to the zoom at which the whole image is visible.
    fn zoom_to_fit(&mut self, cx: &mut Context<Self>) {
        let view = self.viewport_bounds.get();
        if view.size.width > px(8.) && view.size.height > px(8.) {
            self.fit_to_view(view, cx);
            cx.notify();
        } else {
            self.fit_pending = true;
            cx.notify();
        }
    }

    /// The zoom at which the whole image is visible.
    ///
    /// Also the 100 % reference for the readout: re-rendering a vector page
    /// changes the pixel count, so the raw ratio would jump around while the
    /// picture on screen stays exactly the same size.
    fn fit_zoom(&self) -> Option<f32> {
        self.fit_zoom_in(self.viewport_bounds.get())
    }

    fn fit_zoom_in(&self, view: Bounds<Pixels>) -> Option<f32> {
        let doc = self.doc.as_ref()?;
        let view_w = (view.size.width / px(1.0)).max(0.0);
        let view_h = (view.size.height / px(1.0)).max(0.0);
        if view_w < 8.0 || view_h < 8.0 {
            return None;
        }

        // A small margin keeps the plot frame clear of the scrollbars.
        let margin = 2.0;
        let scale = ((view_w - margin * 2.0) / doc.width.max(1) as f32)
            .min((view_h - margin * 2.0) / doc.height.max(1) as f32);
        Some(scale.clamp(MIN_VIEW_ZOOM, 1.0))
    }

    /// Scale the image down so that the whole plot fits into `view`.
    ///
    /// Images that are already smaller than the viewport keep their natural
    /// size (1:1), because upscaling a scan only makes it blurry.
    fn fit_to_view(&mut self, view: Bounds<Pixels>, cx: &mut Context<Self>) {
        let Some(scale) = self.fit_zoom_in(view) else {
            return;
        };
        self.zoom = scale;
        self.scroll = point(0.0, 0.0);
        self.fit_pending = false;
        self.cursor = None;
        self.keyboard_nudged = false;
        // A page rendered at the default density looks soft once it is shown
        // at 1:1 or larger, which is exactly what happens to a figure that is
        // smaller than the window. Fetch the matching render right away instead
        // of waiting for the first zoom gesture.
        self.request_detail(cx);
    }

    fn scroll_metrics(&self, view: Bounds<Pixels>) -> ScrollMetrics {
        scroll_metrics(view, self.content_size(), self.scroll)
    }

    fn clamp_scroll(&mut self) {
        let view = self.viewport_bounds.get();
        let metrics = self.scroll_metrics(view);
        self.scroll.x = self.scroll.x.clamp(0.0, metrics.max.x);
        self.scroll.y = self.scroll.y.clamp(0.0, metrics.max.y);
    }

    /// Where a click on the viewport places a point.
    fn click_target(&self, position: Point<Pixels>) -> Option<(i32, i32)> {
        click_target(
            self.keyboard_nudged,
            self.cursor,
            self.point_to_image(position),
        )
    }

    /// Place a point at an image pixel: the pending control point if one is
    /// waiting, otherwise a data point.
    fn place_point_at(&mut self, x: i32, y: i32, window: &mut Window, cx: &mut Context<Self>) {
        match self.pending {
            Some(index) => {
                let (x, y) = self.measurement_position(x, y);
                self.control.image[index] = Some([x, y]);
                self.entry_enabled[index] = true;
                self.pending = None;
                self.edit_control_value(index, window, cx);
            }
            None => {
                let position = self.measurement_position(x, y);
                Rc::make_mut(&mut self.points).push(position);
            }
        }
    }

    fn point_to_image(&self, position: Point<Pixels>) -> Option<(i32, i32)> {
        let doc = self.doc.as_ref()?;
        let origin = self.image_origin.get();
        let zoom = self.zoom.max(MIN_VIEW_ZOOM);
        let x = (position.x - origin.x) / px(zoom);
        let y = (position.y - origin.y) / px(zoom);
        if x < 0.0 || y < 0.0 || x >= doc.width as f32 || y >= doc.height as f32 {
            return None;
        }
        Some((x as i32, y as i32))
    }

    // ------------------------------------------------------------- mouse

    /// Focus the value entry of a control point that was just placed, with its
    /// text selected, so the axis value can be typed in right away.
    fn edit_control_value(&self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        // GPUI moves the focus to the focusable element under the mouse *after*
        // the mouse-down listeners have run. Without this the entry would be
        // focused and then immediately blurred again in favour of the image.
        window.prevent_default();
        let entry = self.entries[index].clone();
        let handle = entry.read(cx).focus_handle(cx);
        window.focus(&handle, cx);
        entry.update(cx, |entry, cx| entry.select_all(window, cx));
    }

    fn on_image_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.image_focus, cx);
        let view = self.viewport_bounds.get();
        let metrics = self.scroll_metrics(view);
        let position = event.position;

        match event.button {
            MouseButton::Left => {
                // Scrollbar thumbs win over the image, and clicks on the
                // scrollbar trough page the view like a GTK scrollbar instead
                // of dropping a data point.
                if let Some((track, thumb)) = metrics.vertical {
                    if track.contains(&position) {
                        if thumb.contains(&position) {
                            let grab = (position.y - thumb.origin.y) / px(1.0);
                            self.drag = Some(ScrollDrag::Vertical { grab });
                        } else {
                            let page = view.size.height / px(1.0) - SCROLLBAR;
                            let step = if position.y < thumb.origin.y {
                                -page
                            } else {
                                page
                            };
                            self.scroll.y += step;
                            self.clamp_scroll();
                            cx.notify();
                        }
                        return;
                    }
                }
                if let Some((track, thumb)) = metrics.horizontal {
                    if track.contains(&position) {
                        if thumb.contains(&position) {
                            let grab = (position.x - thumb.origin.x) / px(1.0);
                            self.drag = Some(ScrollDrag::Horizontal { grab });
                        } else {
                            let page = view.size.width / px(1.0) - SCROLLBAR;
                            let step = if position.x < thumb.origin.x {
                                -page
                            } else {
                                page
                            };
                            self.scroll.x += step;
                            self.clamp_scroll();
                            cx.notify();
                        }
                        return;
                    }
                }

                let Some((x, y)) = self.click_target(position) else {
                    return;
                };

                self.place_point_at(x, y, window, cx);
            }
            MouseButton::Middle => {
                let Some((x, y)) = self.click_target(position) else {
                    return;
                };
                if let Some(index) = (0..2).find(|index| !self.control.is_set(*index)) {
                    let (x, y) = self.measurement_position(x, y);
                    self.control.image[index] = Some([x, y]);
                    self.entry_enabled[index] = true;
                    self.edit_control_value(index, window, cx);
                }
            }
            MouseButton::Right => {
                let Some((x, y)) = self.click_target(position) else {
                    return;
                };
                if let Some(index) = (2..4).find(|index| !self.control.is_set(*index)) {
                    let (x, y) = self.measurement_position(x, y);
                    self.control.image[index] = Some([x, y]);
                    self.entry_enabled[index] = true;
                    self.edit_control_value(index, window, cx);
                }
            }
            _ => {}
        }

        // A click that used the crosshair leaves it in place; moving the mouse
        // is what hands control back to the pointer.
        if !self.keyboard_nudged {
            self.cursor = self.point_to_image(position);
        }
        self.refresh_status();
        cx.notify();
    }

    fn on_image_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(drag) = self.drag {
            let view = self.viewport_bounds.get();
            let metrics = self.scroll_metrics(view);
            match drag {
                ScrollDrag::Vertical { grab } => {
                    let Some((track, thumb)) = metrics.vertical else {
                        return;
                    };
                    let track_h = (track.size.height / px(1.0)).max(1.0);
                    let travel = (track_h - (thumb.size.height / px(1.0))).max(1.0);
                    let top = (event.position.y - track.origin.y) / px(1.0) - grab;
                    let ratio = (top / travel).clamp(0.0, 1.0);
                    self.scroll.y = ratio * metrics.max.y;
                }
                ScrollDrag::Horizontal { grab } => {
                    let Some((track, thumb)) = metrics.horizontal else {
                        return;
                    };
                    let track_w = (track.size.width / px(1.0)).max(1.0);
                    let travel = (track_w - (thumb.size.width / px(1.0))).max(1.0);
                    let left = (event.position.x - track.origin.x) / px(1.0) - grab;
                    let ratio = (left / travel).clamp(0.0, 1.0);
                    self.scroll.x = ratio * metrics.max.x;
                }
            }
            self.cursor = self.point_to_image(event.position);
            self.keyboard_nudged = false;
            self.refresh_status();
            cx.notify();
            return;
        }

        let cursor = self.point_to_image(event.position);
        if cursor != self.cursor || self.keyboard_nudged {
            self.cursor = cursor;
            self.keyboard_nudged = false;
            self.refresh_status();
            cx.notify();
        }
    }

    fn on_image_mouse_up(
        &mut self,
        _event: &MouseUpEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.drag.take().is_some() {
            cx.notify();
        }
    }

    fn on_image_scroll(
        &mut self,
        event: &ScrollEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // ⌘/Ctrl + wheel zooms around the pointer, like every other viewer.
        if event.modifiers.secondary(cx) || event.modifiers.control {
            let delta = (event.delta.pixel_delta(px(24.)).y / px(1.0)).clamp(-120.0, 120.0);
            if delta != 0.0 {
                let steps = (delta / 40.0).clamp(-3.0, 3.0);
                self.zoom_by(ZOOM_STEP.powf(steps), Some(event.position), cx);
            }
            return;
        }

        let delta = event.delta.pixel_delta(px(24.));
        self.scroll.x -= delta.x / px(1.0);
        self.scroll.y -= delta.y / px(1.0);
        self.clamp_scroll();
        cx.notify();
    }

    /// Move the placement crosshair one image pixel.
    ///
    /// Returns whether the key belongs to the image: even at the image edge the
    /// key is consumed, so it neither scrolls the view nor moves the caret.
    fn nudge(&mut self, dx: i32, dy: i32, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(doc) = self.doc.as_ref() else {
            return false;
        };
        let (width, height) = (doc.width, doc.height);
        // While a nudge sequence is running the crosshair is authoritative;
        // otherwise start from where the pointer actually is. That also keeps
        // the key from being consumed (and the pointer hidden) when the mouse
        // is not over the image at all, where there is no crosshair to show.
        let start = if self.keyboard_nudged {
            self.cursor
        } else {
            self.point_to_image(window.mouse_position())
        };
        let Some((x, y)) = start else {
            return false;
        };
        let step = nudge_step(self.zoom);
        let next = nudged_cursor((x, y), dx * step, dy * step, width, height);
        self.cursor = Some(next);
        self.refresh_status();
        // GPUI hides the system pointer as soon as an action consumes a
        // keystroke; the drawn crosshair takes over until the mouse moves.
        // Always repaint, even when the crosshair is already at the edge, so
        // the pointer never disappears without the crosshair.
        self.keyboard_nudged = true;
        cx.notify();
        true
    }

    fn nudge_left(&mut self, _: &actions::NudgeLeft, window: &mut Window, cx: &mut Context<Self>) {
        if self.nudge(-1, 0, window, cx) {
            cx.stop_propagation();
        }
    }

    fn nudge_right(
        &mut self,
        _: &actions::NudgeRight,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.nudge(1, 0, window, cx) {
            cx.stop_propagation();
        }
    }

    fn nudge_up(&mut self, _: &actions::NudgeUp, window: &mut Window, cx: &mut Context<Self>) {
        if self.nudge(0, -1, window, cx) {
            cx.stop_propagation();
        }
    }

    fn nudge_down(&mut self, _: &actions::NudgeDown, window: &mut Window, cx: &mut Context<Self>) {
        if self.nudge(0, 1, window, cx) {
            cx.stop_propagation();
        }
    }

    /// Space / Enter: drop a point where the crosshair is.
    ///
    /// Only an active nudge sequence has a crosshair, so without one the keys
    /// are left alone for whatever has focus.
    fn place_point(&mut self, _: &actions::PlacePoint, window: &mut Window, cx: &mut Context<Self>) {
        if !self.keyboard_nudged {
            return;
        }
        // A value entry can still hold focus while the crosshair is active; the
        // keys belong to the text field there.
        let focused = window.focused(cx);
        if self
            .entries
            .iter()
            .any(|entry| Some(entry.read(cx).focus_handle(cx)) == focused)
        {
            return;
        }
        let Some((x, y)) = self.cursor else {
            return;
        };
        self.place_point_at(x, y, window, cx);
        self.refresh_status();
        cx.notify();
        cx.stop_propagation();
    }

    fn on_image_key_down(
        &mut self,
        event: &KeyDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let view = self.viewport_bounds.get();
        let step = (view.size.height / px(1.0)) / 10.0;
        let step_x = (view.size.width / px(1.0)) / 10.0;
        match event.keystroke.key.as_str() {
            "left" => self.scroll.x -= step_x,
            "right" => self.scroll.x += step_x,
            "up" => self.scroll.y -= step,
            "down" => self.scroll.y += step,
            "pageup" => self.scroll.y -= view.size.height / px(1.0),
            "pagedown" => self.scroll.y += view.size.height / px(1.0),
            "home" => self.scroll = point(0.0, 0.0),
            _ => return,
        }
        self.clamp_scroll();
        cx.notify();
    }

    // ------------------------------------------------------------- rendering

    fn menubar(&self) -> impl IntoElement {
        let has_doc = self.has_image();
        let full_screen = self.full_screen;
        let capture_supported = screenshot::is_supported();

        h_flex()
            .h(px(26.))
            .w_full()
            .flex_none()
            .items_center()
            .gap_1()
            .px_1()
            .bg(rgb(theme::WINDOW_BG))
            .border_b_1()
            .border_color(rgb(theme::BORDER))
            .child(menu_button("menu-file", "File", move |menu| {
                menu.item(PopupMenuItem::new("Open...").action(Box::new(actions::Open)))
                    .item(PopupMenuItem::new("Paste Image").action(Box::new(actions::PasteImage)))
                    // Still listed where the platform cannot capture: a missing
                    // row would look like the feature was removed rather than
                    // unavailable here.
                    .item(
                        PopupMenuItem::new("Capture Screen...")
                            .action(Box::new(actions::CaptureScreen))
                            .disabled(!capture_supported),
                    )
                    .separator()
                    .item(PopupMenuItem::new("Save As...").action(Box::new(actions::SaveAs)))
                    .item(
                        PopupMenuItem::new("Close Image")
                            .action(Box::new(actions::CloseImage))
                            .disabled(!has_doc),
                    )
                    .separator()
                    .item(PopupMenuItem::new("Close").action(Box::new(actions::CloseWindow)))
            }))
            .child(menu_button("menu-view", "View", move |menu| {
                menu.item(PopupMenuItem::new("Zoom in").action(Box::new(actions::ZoomIn)))
                    .item(PopupMenuItem::new("Zoom out").action(Box::new(actions::ZoomOut)))
                    .item(PopupMenuItem::new("Fit to window").action(Box::new(actions::ZoomToFit)))
                    .separator()
                    .item(
                        PopupMenuItem::new("Full Screen")
                            .action(Box::new(actions::ToggleFullScreen))
                            .checked(full_screen),
                    )
            }))
            .child(menu_button("menu-help", "Help", move |menu| {
                menu.item(PopupMenuItem::new("About").action(Box::new(actions::About)))
            }))
    }

    fn axis_points_panel(&self, cx: &mut Context<Self>) -> impl IntoElement {
        const BUTTONS: [&str; 4] = [
            "Set point X1 on X axis  (Alt+1)",
            "Set point X2 on X axis  (Alt+2)",
            "Set point Y1 on Y axis  (Alt+3)",
            "Set point Y2 on Y axis  (Alt+4)",
        ];
        const LABELS: [&str; 4] = ["X1 value : ", "X2 value : ", "Y1 value : ", "Y2 value : "];

        let mut rows: Vec<gpui::AnyElement> = Vec::new();
        for index in 0..4 {
            let active = self.pending == Some(index);
            // While one reference point is being picked, the other three are
            // unavailable: a second pending point would be meaningless.
            let enabled = self.pending.is_none() || active;
            rows.push(
                h_flex()
                    .items_center()
                    .gap_1()
                    .child(
                        Button::new(SharedString::from(format!("cp-button-{index}")))
                            .label(BUTTONS[index])
                            .small()
                            .h(px(23.))
                            .px_2()
                            .w(px(202.))
                            .selected(active)
                            .disabled(!enabled)
                            .on_click(cx.listener(move |this, _event, window, cx| {
                                this.set_control_pending(index, window, cx)
                            })),
                    )
                    // A fixed-height label column: the text is centred in the
                    // same 20 px row as the input next to it, so the two line
                    // up instead of sharing only their top edge.
                    .child(
                        div()
                            .w(px(62.))
                            .h(px(20.))
                            .flex_none()
                            .flex()
                            .items_center()
                            .child(Label::new(LABELS[index]).text_size(px(theme::FONT_SIZE))),
                    )
                    .child(
                        // The values can be typed in before their reference
                        // point is placed, exactly like the original, so the
                        // field stays editable; an unplaced point is only
                        // dimmed.
                        div()
                            .w(px(70.))
                            .h(px(21.))
                            .flex_none()
                            .when(!self.entry_enabled[index], |this| this.opacity(0.55))
                            .child(Input::new(&self.entries[index]).small().w_full()),
                    )
                    .into_any_element(),
            );
        }

        theme::panel()
            .child(theme::section_title("Axis points"))
            .children(rows)
    }

    fn processing_panel(&self, cx: &mut Context<Self>) -> impl IntoElement {
        // Every row is the height of an axis-point row (a 23 px button), so
        // the four rows here line up with the four axis rows beside them. The
        // labels keep their natural width: each field sits directly to the
        // right of its own label, like the original GTK form.
        let label = |text: &'static str| {
            div()
                .h(px(23.))
                .flex_none()
                .flex()
                .items_center()
                .child(Label::new(text).text_size(px(theme::FONT_SIZE)))
        };
        let field = |text: &str, width: f32| -> gpui::AnyElement {
            div()
                .w(px(width))
                .flex_none()
                .child(theme::read_only_field(text.to_string()))
                .into_any_element()
        };
        let row = || h_flex().h(px(23.)).items_center().gap_1();

        theme::panel()
            .child(theme::section_title("Processing information"))
            .child(
                row()
                    .child(label("X :"))
                    .child(field(&self.status[0], 104.)),
            )
            .child(
                row()
                    .child(label("Y :"))
                    .child(field(&self.status[1], 104.)),
            )
            .child(
                row()
                    .child(label("Number of points :"))
                    .child(field(&self.points.len().to_string(), 58.)),
            )
            // The axis switches sit beside the readouts whose values they
            // change, under the point counter. They start at the same left edge
            // as the three labels above.
            .child(
                row().child(
                    h_flex()
                        .h(px(23.))
                        .items_center()
                        .gap_3()
                        .child(
                            Checkbox::new("log-x")
                                .small()
                                .checked(self.x_log)
                                .label("log10 x")
                                .on_change(cx.listener(|this, checked, _window, cx| {
                                    this.x_log = *checked;
                                    this.apply_log_constraints(cx);
                                })),
                        )
                        .child(
                            Checkbox::new("log-y")
                                .small()
                                .checked(self.y_log)
                                .label("log10 y")
                                .on_change(cx.listener(|this, checked, _window, cx| {
                                    this.y_log = *checked;
                                    this.apply_log_constraints(cx);
                                })),
                        ),
                ),
            )
    }

    fn zoom_panel(&self) -> impl IntoElement {
        let doc = self
            .doc
            .as_ref()
            .map(|doc| (doc.render.clone(), doc.width as f32, doc.height as f32));
        let cursor = self.cursor;
        // The lens magnifies the image *as displayed* four times, like the
        // original did when it still showed everything 1:1. Using the view
        // zoom keeps it from blowing a 400 dpi page up eightfold on screen.
        let lens = (self.zoom.max(MIN_VIEW_ZOOM) * ZOOM_FACTOR).max(MIN_VIEW_ZOOM);

        theme::panel()
            .child(theme::section_title("Zoom area"))
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, _cx| {
                        window.paint_quad(gpui::quad(
                            bounds,
                            px(0.),
                            rgb(0xfbfbf9),
                            px(1.),
                            rgb(theme::BORDER),
                            Default::default(),
                        ));

                        if let (Some((render, width, height)), Some((x, y))) = (&doc, cursor) {
                            let origin = bounds.origin
                                + point(
                                    px(ZOOM_PIX_SIZE / 2.0 - (x as f32) * lens),
                                    px(ZOOM_PIX_SIZE / 2.0 - (y as f32) * lens),
                                );
                            let image_bounds =
                                Bounds::new(origin, size(px(width * lens), px(height * lens)));
                            window.with_content_mask(Some(ContentMask { bounds }), |window| {
                                let _ = window.paint_image(
                                    image_bounds,
                                    image_bounds,
                                    gpui::Corners::default(),
                                    render.clone(),
                                    0,
                                    false,
                                );
                            });
                        }

                        // A faint crosshair through the lens centre — the pixel
                        // currently under the cursor — spanning the whole zoom
                        // area. Semi-transparent so it never hides the curve it
                        // is helping to line up.
                        let mid_x = bounds.origin.x + px(ZOOM_PIX_SIZE / 2.0);
                        let mid_y = bounds.origin.y + px(ZOOM_PIX_SIZE / 2.0);
                        let hairline = gpui::rgba(0x00000066);
                        window.paint_quad(gpui::quad(
                            Bounds::new(
                                point(bounds.left(), mid_y - px(0.5)),
                                size(bounds.size.width, px(1.)),
                            ),
                            px(0.),
                            hairline,
                            px(0.),
                            transparent_black(),
                            Default::default(),
                        ));
                        window.paint_quad(gpui::quad(
                            Bounds::new(
                                point(mid_x - px(0.5), bounds.top()),
                                size(px(1.), bounds.size.height),
                            ),
                            px(0.),
                            hairline,
                            px(0.),
                            transparent_black(),
                            Default::default(),
                        ));

                        theme::paint_marker(
                            window,
                            bounds.origin,
                            ZOOM_PIX_SIZE / 2.0,
                            ZOOM_PIX_SIZE / 2.0,
                            2,
                        );
                    },
                )
                .w(px(ZOOM_PIX_SIZE))
                .h(px(ZOOM_PIX_SIZE)),
            )
    }

    fn apply_log_constraints(&mut self, cx: &mut Context<Self>) {
        // A non-positive value cannot be represented on a logarithmic axis, so
        // the original clears the corresponding entries.
        for (axis, enabled) in [(0usize, self.x_log), (2usize, self.y_log)] {
            if !enabled {
                continue;
            }
            for index in axis..axis + 2 {
                if self.control.values[index] <= 0.0 {
                    self.control.filled[index] = false;
                    self.set_entry_text(index, "");
                }
            }
        }
        self.refresh_status();
        cx.notify();
    }

    fn ordering_panel(&self, cx: &mut Context<Self>) -> impl IntoElement {
        // The panel title already explains what is being ordered, so the three
        // choices can be terse enough to share a single row in the 216 px column.
        let selected = match self.ordering {
            PointOrdering::ByX => 1,
            PointOrdering::ByY => 2,
            PointOrdering::None => 0,
        };
        let has_points = !self.points.is_empty();

        theme::panel()
            .child(theme::section_title("Sort output points"))
            .child(
                RadioGroup::horizontal("sort-output")
                    .gap_3()
                    .selected_index(Some(selected))
                    .children([
                        Radio::new("sort-none")
                            .small()
                            .text_size(px(theme::OPTION_FONT_SIZE))
                            .label("None"),
                        Radio::new("sort-x")
                            .small()
                            .text_size(px(theme::OPTION_FONT_SIZE))
                            .label("By X"),
                        Radio::new("sort-y")
                            .small()
                            .text_size(px(theme::OPTION_FONT_SIZE))
                            .label("By Y"),
                    ])
                    .on_change(cx.listener(|this, index, _window, cx| {
                        let ordering = match *index {
                            1 => PointOrdering::ByX,
                            2 => PointOrdering::ByY,
                            _ => PointOrdering::None,
                        };
                        this.set_ordering(ordering, cx);
                    })),
            )
            // The table and the export both belong next to the ordering choice,
            // since all three affect the numbers the user takes away.
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .pt_1()
                    .child(
                        h_flex()
                            .items_center()
                            .gap_1()
                            .child(
                                Button::new("view-values-button")
                                    .label("View")
                                    .small()
                                    .h(px(23.))
                                    .w(px(112.))
                                    .disabled(!has_points)
                                    .on_click(cx.listener(|this, _event, window, cx| {
                                        this.do_view_values(window, cx)
                                    })),
                            )
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(rgb(theme::TEXT_DIM))
                                    .child("table of x / y"),
                            ),
                    )
                    .child(
                        h_flex()
                            .items_center()
                            .gap_1()
                            .child(
                                Button::new("save-as-button")
                                    .label("Save As...")
                                    .small()
                                    .h(px(23.))
                                    .w(px(112.))
                                    .disabled(!has_points)
                                    .on_click(cx.listener(|this, _event, window, cx| {
                                        this.do_save_as(window, cx)
                                    })),
                            )
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(rgb(theme::TEXT_DIM))
                                    .child(".txt / .csv / .npy"),
                            ),
                    ),
            )
    }

    /// How large the picture is shown, as a percentage of "fit the window".
    ///
    /// The original also had an "Image scale" entry, which resampled the
    /// bitmap itself. That is the same thing this zoom does — the pixels the
    /// user sees are identical either way — so the entry is gone and the
    /// zoom has the buttons a mouse user needs.
    fn scale_panel(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let percent = match self.fit_zoom() {
            Some(fit) if fit > 0.0 => (self.zoom / fit * 100.0).round().max(1.0) as i64,
            _ => 100,
        };
        let active = self.doc.is_some();

        theme::panel()
            .child(theme::section_title("View zoom"))
            .child(
                h_flex()
                    .items_center()
                    .gap_1()
                    .child(
                        div()
                            .w(px(58.))
                            .flex_none()
                            .child(theme::read_only_field(format!("{percent} %"))),
                    )
                    .child(
                        // Both zoom buttons get the same explicit width. A
                        // content-sized button takes its width from the label,
                        // and a hyphen is roughly half as wide as a plus in
                        // every proportional UI font, so the pair ended up
                        // looking lopsided (the minus noticeably narrower).
                        Button::new("zoom-out")
                            .label("-")
                            .small()
                            .h(px(23.))
                            .w(px(ZOOM_BUTTON_WIDTH))
                            .disabled(!active)
                            .on_click(cx.listener(|this, _event, _window, cx| {
                                this.zoom_by(1.0 / ZOOM_STEP, None, cx)
                            })),
                    )
                    .child(
                        Button::new("zoom-in")
                            .label("+")
                            .small()
                            .h(px(23.))
                            .w(px(ZOOM_BUTTON_WIDTH))
                            .disabled(!active)
                            .on_click(cx.listener(|this, _event, _window, cx| {
                                this.zoom_by(ZOOM_STEP, None, cx)
                            })),
                    )
                    .child(
                        Button::new("zoom-fit")
                            .label("Fit")
                            .small()
                            .h(px(23.))
                            .px_2()
                            .disabled(!active)
                            .on_click(
                                cx.listener(|this, _event, _window, cx| this.zoom_to_fit(cx)),
                            ),
                    ),
            )
    }

    fn left_column(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let has_points = !self.points.is_empty();

        div()
            .flex()
            .flex_col()
            .gap_1()
            .p_2()
            // Width is the 200px zoom lens plus the 8px padding on each side,
            // so the lens and the buttons above it sit centred in the column
            // with an equal blank margin on the left and right.
            .w(px(ZOOM_PIX_SIZE + 16.))
            .flex_none()
            // Keep the buttons tied to the lens width rather than relying on
            // the column stretching them, so the right edges stay aligned.
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .w(px(ZOOM_PIX_SIZE))
                    .child(
                        Button::new("remove-last")
                            .label("Remove last point")
                            .small()
                            .h(px(23.))
                            .disabled(!has_points)
                            .on_click(
                                cx.listener(|this, _event, _window, cx| this.remove_last_point(cx)),
                            ),
                    )
                    .child(
                        Button::new("remove-all")
                            .label("Remove all points")
                            .small()
                            .h(px(23.))
                            .disabled(!has_points)
                            .on_click(
                                cx.listener(|this, _event, _window, cx| this.remove_all_points(cx)),
                            ),
                    ),
            )
            .child(self.zoom_panel())
            .child(self.ordering_panel(cx))
            .child(self.scale_panel(cx))
    }

    fn image_viewport(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(doc) = self.doc.as_ref() else {
            return div().flex_1();
        };

        let render = doc.render.clone();
        let width = doc.width as f32;
        let height = doc.height as f32;
        let zoom = self.zoom.max(MIN_VIEW_ZOOM);
        let scroll = self.scroll;
        let control = self.control;
        let (sx, sy) = self.raster_scale();
        let points = self.points.clone();
        let highlight = self.highlight;
        let cursor = self.cursor;
        let nudged = self.keyboard_nudged;
        let viewport_bounds = self.viewport_bounds.clone();
        let image_origin = self.image_origin.clone();
        let x_log = self.x_log;
        let y_log = self.y_log;
        let _ = (x_log, y_log);

        div()
            .relative()
            .flex_1()
            .min_w(px(0.))
            .h_full()
            .bg(rgb(theme::VIEWPORT_BG))
            .overflow_hidden()
            .cursor(CursorStyle::Crosshair)
            .track_focus(&self.image_focus)
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_image_mouse_down))
            .on_mouse_down(MouseButton::Middle, cx.listener(Self::on_image_mouse_down))
            .on_mouse_down(MouseButton::Right, cx.listener(Self::on_image_mouse_down))
            .on_mouse_move(cx.listener(Self::on_image_mouse_move))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_image_mouse_up))
            .on_scroll(cx.listener(Self::on_image_scroll))
            .on_key_down(cx.listener(Self::on_image_key_down))
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, _cx| {
                        viewport_bounds.set(bounds);
                        let origin = bounds.origin + point(px(-scroll.x), px(-scroll.y));
                        image_origin.set(origin);

                        let image_bounds =
                            Bounds::new(origin, size(px(width * zoom), px(height * zoom)));

                        window.with_content_mask(Some(ContentMask { bounds }), |window| {
                            let _ = window.paint_image(
                                image_bounds,
                                image_bounds,
                                gpui::Corners::default(),
                                render.clone(),
                                0,
                                false,
                            );

                            // Iterating the markers themselves keeps clippy quiet
                            // (`needless_range_loop`) and says what the index is
                            // for: the marker kind is its position in the array.
                            for (index, marker) in control.image.iter().enumerate() {
                                if let Some([x, y]) = *marker {
                                    theme::paint_marker(
                                        window,
                                        origin,
                                        (x * sx) as f32 * zoom,
                                        (y * sy) as f32 * zoom,
                                        index / 2,
                                    );
                                }
                            }
                            for (index, &(x, y)) in points.iter().enumerate() {
                                let x = (x * sx) as f32 * zoom;
                                let y = (y * sy) as f32 * zoom;
                                if highlight == Some(index) {
                                    theme::paint_highlight(window, origin, x, y);
                                } else {
                                    theme::paint_marker(window, origin, x, y, 2);
                                }
                            }

                            // While the arrow keys are nudging, the system
                            // pointer is hidden and this crosshair shows where
                            // the next click will land: the centre of the pixel
                            // under it.
                            if nudged {
                                if let Some((x, y)) = cursor {
                                    let center = origin
                                        + point(
                                            px((x as f32 + 0.5) * zoom),
                                            px((y as f32 + 0.5) * zoom),
                                        );
                                    theme::paint_crosshair(window, bounds, center);
                                }
                            }
                        });

                        paint_scrollbars(
                            window,
                            bounds,
                            point(width * zoom, height * zoom),
                            scroll,
                        );
                    },
                )
                .size_full(),
            )
    }

    fn empty_state(&self) -> impl IntoElement {
        div()
            .flex_1()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_2()
            .bg(rgb(theme::WINDOW_BG))
            .child(
                div()
                    .text_size(px(14.))
                    .text_color(theme::text_hsla())
                    .child("No image loaded"),
            )
            .child(
                div()
                    .text_size(px(theme::FONT_SIZE))
                    .text_color(rgb(theme::TEXT_DIM))
                    .child(start_hint()),
            )
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(rgb(theme::TEXT_DIM))
                    .child(format_hint()),
            )
    }

    fn about_dialog(window: &mut Window, cx: &mut Context<Self>) {
        let license = "g3data-rs is free software; you can redistribute it and/or modify it under \
the terms of the GNU General Public License as published by the Free Software \
Foundation; either version 2 of the License, or (at your option) any later \
version.\n\n\
g3data-rs is distributed in the hope that it will be useful, but WITHOUT ANY WARRANTY; \
without even the implied warranty of MERCHANTABILITY or FITNESS FOR A PARTICULAR \
PURPOSE.  See the GNU General Public License for more details.";

        const G3DATA_URL: &str = "https://github.com/pn2200/g3data";
        const G3DATA_RS_URL: &str = "https://github.com/szqtc/g3data-rs";

        window.open_dialog(cx, move |dialog, _window, _cx| {
            dialog
                .title(format!("g3data-rs {}", env!("CARGO_PKG_VERSION")))
                .width(px(520.))
                .child(
                    v_flex()
                        .gap_2()
                        // Dialog chrome is sized for a 14–16 px body; the app is
                        // 12 px, so the content states it explicitly.
                        .text_size(px(theme::FONT_SIZE))
                        .child(Label::new(
                            "Grab graph data, a program for extracting data from graphs",
                        ))
                        .child(Separator::horizontal())
                        .child(Label::new(
                            "g3data (original GTK+ version) by J. Frantz, P. Novak",
                        ))
                        .child(
                            h_flex()
                                .items_center()
                                .gap_1()
                                .child(Label::new("Home page:"))
                                .child(
                                    Link::new("about-g3data-home")
                                        .href(G3DATA_URL)
                                        .child(G3DATA_URL),
                                ),
                        )
                        .child(Label::new(
                            "g3data-rs (this GPUI Kit rewrite) by Whale-chan, Z.-Q. Shen",
                        ))
                        .child(
                            h_flex()
                                .items_center()
                                .gap_1()
                                .child(Label::new("Project page:"))
                                .child(
                                    Link::new("about-g3data-rs-home")
                                        .href(G3DATA_RS_URL)
                                        .child(G3DATA_RS_URL),
                                ),
                        )
                        .child(Separator::horizontal())
                        .child(
                            Label::new(license)
                                .text_size(px(11.))
                                .text_color(rgb(theme::TEXT_DIM)),
                        ),
                )
                .footer(
                    h_flex().w_full().justify_end().child(
                        Button::new("about-close")
                            .label("Close")
                            .small()
                            .h(px(23.))
                            .px_2()
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    ),
                )
        });
    }

    /// Re-assert the native macOS titlebar when it can have been lost.
    ///
    /// AppKit has been observed to leave a window borderless after a fast live
    /// resize (the frame and the content view disagree, the traffic lights and
    /// title disappear). GPUI exposes no getter for that state, so after a
    /// resize or when the window becomes active again we ask for the titlebar
    /// to be visible. The call is skipped while the window is really
    /// fullscreen, and while it is animating towards the display size, so it
    /// cannot fight the fullscreen transition.
    #[cfg(target_os = "macos")]
    fn repair_native_titlebar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let bounds = window.bounds();
        if self.last_window_bounds != Some(bounds) {
            self.last_window_bounds = Some(bounds);
            self.titlebar_resize_at = Some(std::time::Instant::now());
        }

        let active = window.is_window_active();
        let activated = active && !self.was_active;
        self.was_active = active;

        // A live resize keeps AppKit busy on every mouse move; only touch it
        // once the drag has settled (or when the window comes back into
        // focus), so this can never take part in the resize itself.
        let settled = self
            .titlebar_resize_at
            .is_some_and(|at| at.elapsed() >= std::time::Duration::from_millis(300));
        if !(activated || settled) {
            return;
        }
        self.titlebar_resize_at = None;

        if window.is_fullscreen() || window.is_simple_fullscreen() {
            return;
        }

        // A frame that fills the display is the fullscreen animation; do not
        // re-show the titlebar over it.
        let Some(display) = window.display(cx) else {
            return;
        };
        let screen = display.bounds();
        if bounds.size.width >= screen.size.width - px(40.)
            && bounds.size.height >= screen.size.height - px(40.)
        {
            return;
        }

        window.set_native_titlebar_visibility(true);
    }

    /// Show the queued error in a modal alert, unless one is already open.
    fn show_queued_error(window: &mut Window, cx: &mut App, message: SharedString) {
        if window.has_active_dialog(cx) {
            return;
        }
        window.open_alert_dialog(cx, move |alert, _window, _cx| {
            alert
                .title(
                    div()
                        .text_size(px(15.))
                        .font_weight(gpui::FontWeight::BOLD)
                        .child("Error"),
                )
                // The alert body follows the component's text size; match the
                // application's 12 px type instead.
                .description(div().text_size(px(theme::FONT_SIZE)).child(message.clone()))
                .show_cancel(false)
        });
    }
}

impl Render for G3dataView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.screen_scale = window.scale_factor();

        #[cfg(target_os = "macos")]
        self.repair_native_titlebar(window, cx);

        // Queued axis values need a window to be written into the inputs, so
        // they are applied here rather than at the call site.
        for index in 0..4 {
            if let Some(text) = self.pending_text[index].take() {
                let entry = self.entries[index].clone();
                entry.update(cx, |entry, cx| entry.set_value(text, window, cx));
            }
        }

        // Errors can be raised before the window's presentation layer exists
        // (a file passed on the command line is loaded inside `new`), so the
        // alert is opened after this frame instead of at the failure site.
        if let Some(message) = self.error_message.take() {
            cx.defer_in(window, move |_this, window, cx| {
                Self::show_queued_error(window, cx, message.clone());
            });
        }

        // GPUI only delivers key bindings along the focused element's chain.
        // Clicking the title bar (to drag the window) or another non-focusable
        // spot leaves the window with no focus at all, and the zoom shortcuts
        // would go dead until the image is clicked again. An empty window needs
        // the same treatment for Open / Paste Image / Capture Screen.
        if window.focused(cx).is_none() {
            let handle = if self.doc.is_some() {
                self.image_focus.clone()
            } else {
                self.focus.clone()
            };
            window.focus(&handle, cx);
        }

        let title = match &self.doc {
            Some(doc) => format!("{} - g3data-rs", doc.name),
            None => "g3data-rs - no file".to_string(),
        };
        if self.last_title.as_deref() != Some(title.as_str()) {
            window.set_window_title(&title);
            self.last_title = Some(title);
        }

        // A newly loaded image is scaled to the viewport. The viewport size is
        // only known once the image layout has been painted, so the first frame
        // measures it and the fit is applied right after that frame.
        if self.fit_pending {
            let view = self.viewport_bounds.get();
            if view.size.width > px(8.) && view.size.height > px(8.) {
                self.fit_to_view(view, cx);
            } else if !self.fit_scheduled {
                self.fit_scheduled = true;
                cx.on_next_frame(window, |this, _window, cx| {
                    this.fit_scheduled = false;
                    let view = this.viewport_bounds.get();
                    this.fit_to_view(view, cx);
                    cx.notify();
                });
            }
        }

        let body = if self.doc.is_some() {
            div()
                .flex_1()
                .min_h(px(0.))
                .flex()
                .flex_col()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_start()
                        .gap_4()
                        .p_2()
                        .child(self.axis_points_panel(cx))
                        .child(self.processing_panel(cx)),
                )
                .child(
                    div()
                        .flex_1()
                        .min_h(px(0.))
                        .flex()
                        .flex_row()
                        // The control column needs ~560px of height; on very
                        // short windows it scrolls instead of losing widgets.
                        .child(
                            div()
                                .id("left-column-scroll")
                                .flex_none()
                                .h_full()
                                .min_h(px(0.))
                                .overflow_y_scroll()
                                .child(self.left_column(cx)),
                        )
                        // No left padding here: the control column's own 8px
                        // right padding already provides the gutter, and adding
                        // another 8px would leave the zoom area with twice as
                        // much blank space on its right as on its left.
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.))
                                .p_2()
                                .pl(px(0.))
                                .h_full()
                                .child(self.image_viewport(cx)),
                        ),
                )
        } else {
            div()
                .flex_1()
                .min_h(px(0.))
                .flex()
                .flex_col()
                .child(self.empty_state())
        };

        div()
            .id("root")
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(theme::WINDOW_BG))
            .text_size(px(theme::FONT_SIZE))
            .text_color(theme::text_hsla())
            .track_focus(&self.focus)
            .key_context(WINDOW_KEY_CONTEXT)
            // Dropping an image file anywhere on the window opens it.
            .on_drop(
                cx.listener(|this, paths: &gpui::ExternalPaths, _window, cx| {
                    this.accept_dropped_paths(paths, cx);
                }),
            )
            .on_action(cx.listener(|this, _: &actions::Open, window, cx| this.do_open(window, cx)))
            .on_action(
                cx.listener(|this, _: &actions::SaveAs, window, cx| this.do_save_as(window, cx)),
            )
            .on_action(
                cx.listener(|this, _: &actions::PasteImage, _window, cx| this.do_paste_image(cx)),
            )
            .on_action(cx.listener(|this, _: &actions::CaptureScreen, window, cx| {
                this.do_capture_screen(window, cx)
            }))
            .on_action(
                cx.listener(|this, _: &actions::CloseWindow, window, _cx| this.do_close(window)),
            )
            .on_action(
                cx.listener(|this, _: &actions::ToggleFullScreen, window, cx| {
                    this.toggle_full_screen(window, cx)
                }),
            )
            .on_action(cx.listener(|this, _: &actions::ZoomIn, _window, cx| {
                this.zoom_by(ZOOM_STEP, None, cx)
            }))
            .on_action(cx.listener(|this, _: &actions::ZoomOut, _window, cx| {
                this.zoom_by(1.0 / ZOOM_STEP, None, cx)
            }))
            .on_action(
                cx.listener(|this, _: &actions::ZoomToFit, _window, cx| this.zoom_to_fit(cx)),
            )
            .on_action(
                cx.listener(|this, _: &actions::About, window, cx| this.do_about(window, cx)),
            )
            .on_action(
                cx.listener(|this, _: &actions::CloseImage, _window, cx| this.close_image(cx)),
            )
            .on_action(
                cx.listener(|this, _: &actions::SetControlPoint1, window, cx| {
                    this.set_control_pending(0, window, cx)
                }),
            )
            .on_action(
                cx.listener(|this, _: &actions::SetControlPoint2, window, cx| {
                    this.set_control_pending(1, window, cx)
                }),
            )
            .on_action(
                cx.listener(|this, _: &actions::SetControlPoint3, window, cx| {
                    this.set_control_pending(2, window, cx)
                }),
            )
            .on_action(
                cx.listener(|this, _: &actions::SetControlPoint4, window, cx| {
                    this.set_control_pending(3, window, cx)
                }),
            )
            .on_action(cx.listener(Self::nudge_left))
            .on_action(cx.listener(Self::nudge_right))
            .on_action(cx.listener(Self::nudge_up))
            .on_action(cx.listener(Self::nudge_down))
            .on_action(cx.listener(Self::place_point))
            .child(self.menubar())
            .child(body)
    }
}

/// A menubar entry: a compact button whose popup is built by `build`.
///
/// The builder runs again whenever the menu is shown, so items can describe
/// state that changed since the last frame.
fn menu_button(
    id: &'static str,
    label: &'static str,
    build: impl Fn(PopupMenu) -> PopupMenu + 'static,
) -> impl IntoElement {
    Button::new(id)
        .label(label)
        .ghost()
        .small()
        .h(px(24.))
        .px(px(8.))
        .dropdown_menu(move |menu, _window, _cx| build(menu))
}

fn format_number(value: f64) -> String {
    if value.fract() == 0.0 && value.abs() < 1e15 {
        format!("{}", value as i64)
    } else {
        let text = format!("{value}");
        text
    }
}

/// The image on the clipboard, if there is one.
///
/// GPUI first: on macOS and Linux it reports every image flavour the pasteboard
/// offers. On Windows it only looks at PNG/GIF/JFIF/SVG, so a Win+Shift+S
/// screenshot (`CF_DIB`) needs the platform hook in `clipboard_image` as well.
fn clipboard_image(item: Option<gpui::ClipboardItem>) -> Option<Vec<u8>> {
    item.as_ref()
        .and_then(clipboard_image_bytes)
        .or_else(crate::clipboard_image::platform_image)
}

/// Extract the first image entry of a clipboard item, if it has one.
///
/// GPUI returns the whole set of clipboard flavors as entries. On macOS a
/// pasteboard carrying both text and an image resolves to text only, which is
/// why a plain "copy image" from a browser may not be pasteable here while a
/// system screenshot always is.
fn clipboard_image_bytes(item: &gpui::ClipboardItem) -> Option<Vec<u8>> {
    item.entries().iter().find_map(|entry| match entry {
        gpui::ClipboardEntry::Image(image) => Some(image.bytes.clone()),
        _ => None,
    })
}

/// Where Save As starts when the current image has no source file (a screenshot
/// or a pasted image). The home directory is a better default than the working
/// directory, which is `/` when the app is launched from the Finder.
fn default_save_directory() -> PathBuf {
    // Windows sets USERPROFILE natively; HOME there often comes from a shell
    // such as Git Bash and can name an MSYS path that no native API resolves.
    // Unix is the other way around.
    let candidates = if cfg!(windows) {
        ["USERPROFILE", "HOME"]
    } else {
        ["HOME", "USERPROFILE"]
    };
    candidates
        .iter()
        .filter_map(std::env::var_os)
        .map(PathBuf::from)
        .find(|path| path.is_dir())
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(|| PathBuf::from("."))
}

/// The one-line "how to start" prompt on an empty window.
///
/// The capture part is left out where the platform cannot do it, so the hint
/// never advertises a menu entry that is greyed out anyway.
fn start_hint() -> String {
    let open = format!("Use File > Open... ({})", shortcut("O"));
    let paste = format!("Paste Image ({})", shortcut_shift("V"));
    if screenshot::is_supported() {
        format!(
            "{open}, {paste} or Capture Screen... ({}), drop a file here, or pass one on the command line.",
            shortcut_shift("C")
        )
    } else {
        format!("{open}, {paste}, drop a file here, or pass one on the command line.")
    }
}

/// Formats the empty window advertises: everything the `image` crate decodes,
/// plus the vector formats this machine can actually rasterise.
///
/// External-only mode may lack a PostScript interpreter.
fn format_hint() -> String {
    let mut formats = String::from("PNG / JPEG / GIF / BMP / TIFF / PDF");
    if vector::can_render_postscript() {
        formats.push_str(" / PostScript/EPS");
    }
    formats.push_str(" / SVG");
    formats
}

fn shortcut(key: &str) -> SharedString {
    if cfg!(target_os = "macos") {
        SharedString::from(format!("⌘{key}"))
    } else {
        SharedString::from(format!("Ctrl+{key}"))
    }
}

fn shortcut_shift(key: &str) -> SharedString {
    if cfg!(target_os = "macos") {
        SharedString::from(format!("⇧⌘{key}"))
    } else {
        SharedString::from(format!("Ctrl+Shift+{key}"))
    }
}

/// Scrollbar geometry for a viewport of the given size.
fn scroll_metrics(view: Bounds<Pixels>, content: Point<f32>, scroll: Point<f32>) -> ScrollMetrics {
    let view_w = (view.size.width / px(1.0)).max(0.0);
    let view_h = (view.size.height / px(1.0)).max(0.0);
    let max = point((content.x - view_w).max(0.0), (content.y - view_h).max(0.0));

    let need_h = max.x > 0.5;
    let need_v = max.y > 0.5;
    let h_space = if need_h { SCROLLBAR } else { 0.0 };
    let v_space = if need_v { SCROLLBAR } else { 0.0 };

    let mut metrics = ScrollMetrics {
        max,
        ..Default::default()
    };

    if need_v {
        let track = Bounds::new(
            point(
                view.origin.x + view.size.width - px(SCROLLBAR),
                view.origin.y,
            ),
            size(px(SCROLLBAR), view.size.height - px(h_space)),
        );
        let track_h = (track.size.height / px(1.0)).max(1.0);
        let thumb_h = (track_h * (view_h / content.y.max(1.0))).clamp(MIN_THUMB, track_h);
        let travel = (track_h - thumb_h).max(0.0);
        let ratio = if max.y > 0.0 {
            (scroll.y / max.y).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let thumb = Bounds::new(
            point(track.origin.x, track.origin.y + px(travel * ratio)),
            size(px(SCROLLBAR), px(thumb_h)),
        );
        metrics.vertical = Some((track, thumb));
    }

    if need_h {
        let track = Bounds::new(
            point(
                view.origin.x,
                view.origin.y + view.size.height - px(SCROLLBAR),
            ),
            size(view.size.width - px(v_space), px(SCROLLBAR)),
        );
        let track_w = (track.size.width / px(1.0)).max(1.0);
        let thumb_w = (track_w * (view_w / content.x.max(1.0))).clamp(MIN_THUMB, track_w);
        let travel = (track_w - thumb_w).max(0.0);
        let ratio = if max.x > 0.0 {
            (scroll.x / max.x).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let thumb = Bounds::new(
            point(track.origin.x + px(travel * ratio), track.origin.y),
            size(px(thumb_w), px(SCROLLBAR)),
        );
        metrics.horizontal = Some((track, thumb));
    }

    metrics
}

/// Draw the classic grey scrollbars on top of the image.
fn paint_scrollbars(
    window: &mut Window,
    view: Bounds<Pixels>,
    content: Point<f32>,
    scroll: Point<f32>,
) {
    let metrics = scroll_metrics(view, content, scroll);

    let mut bar = |bounds: Bounds<Pixels>, fill_color: u32, border_color: u32| {
        window.paint_quad(gpui::quad(
            bounds,
            px(0.),
            rgb(fill_color),
            px(1.),
            rgb(border_color),
            Default::default(),
        ));
    };

    if let Some((track, thumb)) = metrics.vertical {
        bar(track, 0xcfccc4, 0x9a978f);
        bar(thumb, 0xf1efea, 0x8b8880);
    }
    if let Some((track, thumb)) = metrics.horizontal {
        bar(track, 0xcfccc4, 0x9a978f);
        bar(thumb, 0xf1efea, 0x8b8880);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_key_tracks_edits_with_and_without_a_live_canvas() {
        let mut points = Rc::new(vec![(1.0, 2.0)]);
        let key = |points: &Rc<Vec<(f64, f64)>>| ValuesKey {
            points: Rc::downgrade(points),
            control: ControlPoints::default(),
            x_log: false,
            y_log: false,
        };
        let initial = key(&points);
        assert!(initial == key(&points));

        Rc::make_mut(&mut points).push((3.0, 4.0));
        let added = key(&points);
        assert!(initial != added);
        let canvas = points.clone();
        Rc::make_mut(&mut points).pop();
        assert!(added != key(&points));
        assert_eq!(canvas.len(), 2);
        assert_eq!(points.len(), 1);
    }

    #[test]
    fn arrow_nudge_steps_are_visible_at_every_zoom() {
        assert_eq!(nudge_step(1.0), 1);
        assert_eq!(nudge_step(2.0), 1);
        assert_eq!(nudge_step(8.0), 1);
        assert_eq!(nudge_step(0.5), 2);
        assert_eq!(nudge_step(0.25), 4);
        assert_eq!(nudge_step(0.02), 50);
    }

    #[test]
    fn arrow_nudges_move_one_image_pixel_and_stop_at_the_edges() {
        assert_eq!(nudged_cursor((10, 10), -1, 0, 100, 50), (9, 10));
        assert_eq!(nudged_cursor((10, 10), 0, 1, 100, 50), (10, 11));
        assert_eq!(nudged_cursor((0, 0), -1, -1, 100, 50), (0, 0));
        assert_eq!(nudged_cursor((99, 49), 1, 1, 100, 50), (99, 49));
        assert_eq!(nudged_cursor((5, 5), 1, 0, 0, 0), (0, 0));
    }

    /// A click follows the crosshair once the arrow keys have moved it, and
    /// the pointer otherwise.
    #[test]
    fn a_click_follows_the_nudged_crosshair() {
        let pointer = Some((40, 20));
        let crosshair = Some((39, 20));
        assert_eq!(click_target(false, crosshair, pointer), pointer);
        assert_eq!(click_target(true, crosshair, pointer), crosshair);
        // Without a crosshair there is nothing to nudge, so the pointer wins.
        assert_eq!(click_target(true, None, pointer), pointer);
        assert_eq!(click_target(true, None, None), None);
    }

    #[test]
    fn clipboard_text_is_not_an_image() {
        let item = gpui::ClipboardItem::new_string("12.5".to_string());
        assert_eq!(clipboard_image_bytes(&item), None);
    }

    #[test]
    fn clipboard_image_bytes_are_extracted() {
        let bytes = vec![0x89, b'P', b'N', b'G'];
        let image = gpui::Image::from_bytes(gpui::ImageFormat::Png, bytes.clone());
        let item = gpui::ClipboardItem::new_image(&image);
        assert_eq!(clipboard_image_bytes(&item), Some(bytes));
    }

    #[test]
    fn save_directory_for_images_without_a_path_is_usable() {
        let directory = default_save_directory();
        assert!(
            directory.is_dir(),
            "not a directory: {}",
            directory.display()
        );
    }

    /// The empty window must not advertise screen capture where the menu entry
    /// is greyed out.
    #[test]
    fn the_start_hint_only_offers_capture_where_it_works() {
        let hint = start_hint();
        assert_eq!(
            hint.contains("Capture Screen"),
            screenshot::is_supported(),
            "{hint}"
        );
        assert!(hint.contains("Paste Image"), "{hint}");
    }

    /// External-only mode still respects the installed converter set.
    #[test]
    fn the_format_hint_follows_what_can_be_opened() {
        let hint = format_hint();
        for always in ["PNG", "JPEG", "PDF", "SVG"] {
            assert!(hint.contains(always), "{hint} is missing {always}");
        }
        assert_eq!(
            hint.contains("PostScript/EPS"),
            vector::can_render_postscript(),
            "{hint}"
        );
    }
}
