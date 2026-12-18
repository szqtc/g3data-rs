//! Visual language of the app: a restrained, GTK2-inspired light grey look,
//! which is what the original g3data looked like.
//!
//! The window, its frames and the dialogs all share one light grey background;
//! the controls themselves come from GPUI Component. [`apply`] maps the palette
//! below onto the component library's design tokens so the two do not read as
//! two different programs.

use gpui::{
    div, point, px, quad, rgb, rgba, size, transparent_black, App, Bounds, Div, FontWeight, Hsla,
    IntoElement, ParentElement, Pixels, Point, SharedString, Styled, Window,
};

/// Shared light background for the window, the frames and the Help/About
/// dialog. Keeping these identical avoids the yellow cast the old darker grey
/// had when seen next to a dialog.
pub const WINDOW_BG: u32 = 0xeae8e3;
pub const PANEL_BG: u32 = 0xeae8e3;
pub const BORDER: u32 = 0x9a978f;
pub const TEXT: u32 = 0x1b1b1b;
pub const TEXT_DIM: u32 = 0x66635c;
pub const ENTRY_BG: u32 = 0xffffff;
pub const ENTRY_BORDER: u32 = 0x7d7a72;
pub const VIEWPORT_BG: u32 = 0x8f8f8f;

/// Purple marker used for the x axis control points.
pub const X_AXIS_MARKER: u32 = 0x9c4ebb;
/// Olive marker used for the y axis control points.
pub const Y_AXIS_MARKER: u32 = 0x9cba4e;
/// Red marker for the digitized data points.
pub const POINT_MARKER: u32 = 0xff0000;
/// Ring drawn around the point selected in the values table, so the row and
/// the mark on the image can be matched at a glance.
pub const POINT_HIGHLIGHT: u32 = 0xe11d48;

pub const FONT_SIZE: f32 = 12.0;
/// Font size of the radio labels ("None", "By X", "Scientific", ...).
///
/// One step below [`FONT_SIZE`] so the caption that introduces them ("Sort
/// data:", "Format:", "Sort output points") stays the visual lead.
pub const OPTION_FONT_SIZE: f32 = 11.0;

/// Radius shared by the small controls, close to the original's square GTK
/// widgets without looking unrendered.
const RADIUS: f32 = 3.0;

/// Base size of the component library's rem, chosen so its `text_sm` (0.875 rem)
/// is the 12 px type the rest of the interface uses.
const COMPONENT_REM: f32 = 14.0;

/// Map the GTK-ish palette onto GPUI Component's design tokens.
///
/// Only the tokens the interface actually draws are overridden; everything
/// else keeps the library's light defaults. `Theme::update` keeps the solid
/// colors and their derived tokens (used by the Base layer) in step.
pub fn apply(cx: &mut App) {
    use gpui_kit::component::Theme;

    Theme::update(cx, |theme| {
        let mut colors = theme.colors;
        colors.foreground = rgb(TEXT).into();
        colors.border = rgb(BORDER).into();
        // `input` is the input frame's border color, `background` its fill.
        colors.input = rgb(ENTRY_BORDER).into();
        colors.muted = rgb(0xe2dfd8).into();
        colors.muted_foreground = rgb(TEXT_DIM).into();
        colors.accent = rgb(0xdfe6f2).into();
        colors.accent_foreground = rgb(TEXT).into();
        colors.selection = rgb(0x3d6bb3).into();
        colors.ring = rgb(0x3d6bb3).into();
        colors.link = rgb(0x3d6bb3).into();
        colors.link_hover = rgb(0x2b4f85).into();
        colors.caret = rgb(TEXT).into();

        // The default push button: a shade lighter than the panel, like the
        // original's raised GTK buttons.
        colors.button = rgb(0xf4f2ee).into();
        colors.button_hover = rgb(0xfbfaf7).into();
        colors.button_active = rgb(0xdedbd5).into();
        colors.button_foreground = rgb(TEXT).into();
        colors.secondary = rgb(0xe8e5de).into();
        colors.secondary_hover = rgb(0xf1efea).into();
        colors.secondary_active = rgb(0xd8d5ce).into();
        colors.secondary_foreground = rgb(TEXT).into();

        colors.primary = rgb(0x3d6bb3).into();
        colors.primary_hover = rgb(0x335c99).into();
        colors.primary_active = rgb(0x2b4f85).into();
        colors.primary_foreground = rgb(0xffffff).into();

        // Popups and the data table render on their own surfaces, so they are
        // given the same warm white the rest of the app uses.
        colors.popover = rgb(0xf7f5f1).into();
        colors.popover_foreground = rgb(TEXT).into();
        colors.list = rgb(0xf7f5f1).into();
        colors.list_hover = rgb(0xdfe6f2).into();
        colors.list_active = rgb(0xdfe6f2).into();
        colors.table = rgb(0xffffff).into();
        colors.table_head = rgb(0xf1efea).into();
        colors.table_even = rgb(0xfaf9f6).into();
        colors.table_hover = rgb(0xdfe6f2).into();
        colors.table_active = rgb(0xdfe6f2).into();
        colors.danger = rgb(0xb04a3a).into();
        // The modal scrim: translucent, as in the library's own theme.
        colors.overlay = rgba(0x00000059).into();

        theme.colors = colors;
        theme.radius = px(RADIUS);
        theme.radius_lg = px(RADIUS + 1.0);
        // The component root turns `font_size` into the window's rem size, and
        // every component text size and spacing is a fraction of it. 14 makes
        // `Size::Small` — what this app uses for every compact control — land
        // on `text_sm` = 12.25 px and `text_xs` = 10.5 px. That keeps buttons,
        // checkboxes, inputs, table cells and (crucially) dropdown menu items
        // at the application's own 12 px type.
        //
        // Do not set this to 12: rem would be 12, `text_sm` 10.5 px and the
        // menu/checkbox labels become unreadably small. The chrome this crate
        // draws itself uses `FONT_SIZE` (12 px) explicitly and is unaffected.
        theme.font_size = px(COMPONENT_REM);
        theme.mono_font_size = px(COMPONENT_REM);
    });
}

pub fn text_hsla() -> Hsla {
    rgb(TEXT).into()
}

/// A section header: bold, left aligned, with a little breathing room.
pub fn section_title(label: &'static str) -> impl IntoElement {
    div()
        .font_weight(FontWeight::BOLD)
        .text_size(px(FONT_SIZE))
        .text_color(text_hsla())
        .pb_1()
        .child(label)
}

/// A read-only value cell, sized and framed like a compact input so that it
/// lines up with the component library's fields.
pub fn read_only_field(text: impl Into<SharedString>) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .h(px(20.))
        .px_1()
        .rounded(px(3.))
        .bg(rgb(ENTRY_BG))
        .border_1()
        .border_color(rgb(ENTRY_BORDER))
        .text_size(px(FONT_SIZE))
        .text_color(text_hsla())
        .whitespace_nowrap()
        .overflow_hidden()
        .child(text.into())
}

/// A grey panel that mirrors a GTK frame from the original layout.
pub fn panel() -> Div {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .bg(rgb(PANEL_BG))
        .text_size(px(FONT_SIZE))
        .text_color(text_hsla())
}

/// Draw one of the three marker shapes the original draws with cairo.
///
/// `kind` is 0 for an x axis point, 1 for a y axis point, 2 for a data point.
/// Coordinates are in image pixels, relative to `origin`.
pub fn paint_marker(window: &mut Window, origin: Point<Pixels>, x: f32, y: f32, kind: usize) {
    const LEN: f32 = 6.0;
    const THICK: f32 = 2.0;

    let rect = |x0: f32, y0: f32, w: f32, h: f32| -> Bounds<Pixels> {
        Bounds::new(origin + point(px(x0), px(y0)), size(px(w), px(h)))
    };
    let mut bar = |x0: f32, y0: f32, w: f32, h: f32, color: u32| {
        window.paint_quad(quad(
            rect(x0, y0, w, h),
            px(0.),
            rgb(color),
            px(0.),
            transparent_black(),
            Default::default(),
        ));
    };

    match kind {
        // x axis marker: a horizontal bar with a short tick going up
        0 => {
            bar(x - LEN, y - THICK / 2.0, LEN * 2.0, THICK, X_AXIS_MARKER);
            bar(x - THICK / 2.0, y - LEN, THICK, LEN, X_AXIS_MARKER);
        }
        // y axis marker: a vertical bar with a short tick going right
        1 => {
            bar(x - THICK / 2.0, y - LEN, THICK, LEN * 2.0, Y_AXIS_MARKER);
            bar(x, y - THICK / 2.0, LEN, THICK, Y_AXIS_MARKER);
        }
        // data point: a 6x6 square outline, drawn as four thin bars so that it
        // stays crisp on every platform
        _ => {
            let x0 = x - LEN / 2.0;
            let y0 = y - LEN / 2.0;
            bar(x0, y0, LEN, THICK, POINT_MARKER);
            bar(x0, y0 + LEN - THICK, LEN, THICK, POINT_MARKER);
            bar(x0, y0 + THICK, THICK, LEN - THICK * 2.0, POINT_MARKER);
            bar(
                x0 + LEN - THICK,
                y0 + THICK,
                THICK,
                LEN - THICK * 2.0,
                POINT_MARKER,
            );
        }
    }
}

/// The selected point replaces the square with an open, concentric marker.
/// Radii are in screen pixels so zooming the plot never enlarges the marker.
pub fn paint_highlight(window: &mut Window, origin: Point<Pixels>, x: f32, y: f32) {
    let center = origin + point(px(x), px(y));
    let mut ring = |radius: f32, width: f32, color: gpui::Rgba| {
        let r = px(radius);
        window.paint_quad(quad(
            Bounds::new(center - point(r, r), size(r * 2., r * 2.)),
            r,
            transparent_black(),
            px(width),
            color,
            Default::default(),
        ));
    };

    // A faint halo on light paper and a white keyline over dark curves.
    // Leave both the center and the gap between the rings transparent.
    ring(12., 4., rgba(0xe11d4824));
    ring(10., 3.5, rgba(0xffffffd9));
    ring(9., 1.5, rgb(POINT_HIGHLIGHT));
    ring(4., 2.5, rgba(0xffffffe6));
    ring(3.5, 2., rgb(POINT_HIGHLIGHT));
}

/// Crosshair drawn while the arrow keys move the placement point.
///
/// Two one-pixel lines with a gap around the target pixel, so the pixel being
/// aimed at stays visible instead of being covered by the lines themselves. The
/// colour is translucent, which reads over both the image and the grey viewport
/// and never hides the curve it is helping to line up.
pub fn paint_crosshair(window: &mut Window, clip: Bounds<Pixels>, center: Point<Pixels>) {
    const GAP: f32 = 5.0;
    let color = rgba(0x000000bb);
    // One *device* pixel: a full logical pixel is two rows on a Retina display,
    // which reads as a bar next to the thin plot lines. Snapping the start to
    // the device grid keeps the hairline crisp instead of spreading it over two
    // rows with antialiasing.
    let scale = window.scale_factor().max(1.0);
    let thin = 1.0 / scale;
    let snap = |value: f32| (value * scale).floor() / scale;

    let mut bar = |x0: f32, y0: f32, w: f32, h: f32| {
        window.paint_quad(quad(
            Bounds::new(point(px(x0), px(y0)), size(px(w), px(h))),
            px(0.),
            color,
            px(0.),
            transparent_black(),
            Default::default(),
        ));
    };

    let left = f32::from(clip.origin.x);
    let top = f32::from(clip.origin.y);
    let right = left + f32::from(clip.size.width);
    let bottom = top + f32::from(clip.size.height);
    let x = snap(f32::from(center.x));
    let y = snap(f32::from(center.y));

    let (left_end, right_start) = (x - GAP, x + GAP);
    let (top_end, bottom_start) = (y - GAP, y + GAP);

    if left_end > left {
        bar(left, y, left_end - left, thin);
    }
    if right_start < right {
        bar(right_start, y, right - right_start, thin);
    }
    if top_end > top {
        bar(x, top, thin, top_end - top);
    }
    if bottom_start < bottom {
        bar(x, bottom_start, thin, bottom - bottom_start);
    }
}
