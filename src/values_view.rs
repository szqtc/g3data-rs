//! The "Values" window: a table of the digitized points.
//!
//! Opened from the View button of the graph window. It is a normal top-level
//! window — the graph window stays usable, and this one can be moved, resized
//! and covered on its own — but it belongs to the window it came from: the
//! graph window reports its closure, and `close_orphaned` takes this window
//! down with it.
//!
//! The table itself is `gpui_component::table::Table`. Below it, on a single
//! line, sit the sort choice (shared with the graph window, so both windows
//! always agree) and a number format selector for the cells; under those, the
//! centred Save As / Copy table / Delete buttons. Selecting a row rings the
//! matching point in the graph window, so a reading can be traced back to the
//! mark it came from; pressing Delete removes that point over there too, and
//! the last one takes the window with it.
//!
//! Numbers are printed to the precision the image actually supports: the
//! picking error of each axis (one pixel of value, as the original g3data
//! estimated it) decides how many decimals a reading carries. That many
//! decimals are always printed, zeros and all, so a column lines up.
//!
//! The export order and the file formats match the graph window exactly.

use std::path::PathBuf;

use gpui::{
    div, prelude::*, px, rgb, size, AnyWindowHandle, App, Bounds, ClipboardItem, Context, Entity,
    FocusHandle, FontWeight, FutureExt as _, IntoElement, ParentElement, Pixels, Render,
    SharedString, Styled, Subscription, TitlebarOptions, WeakEntity, Window, WindowBounds,
    WindowId, WindowOptions,
};
use gpui_kit::component::{
    alert::Alert,
    button::Button,
    h_flex,
    label::Label,
    radio::{Radio, RadioGroup},
    table::{Column, DataTable, TableDelegate, TableState},
    ActiveTheme as _, Disableable, Sizable, StyledExt as _,
};

use crate::model::{self, NumberFormat, PointOrdering, PointValue};
use crate::theme;
use crate::window_view::{G3dataView, ValuesKey};

/// Starting column width, replaced on the first frame by the width that fits
/// the window (see [`PointsTable::width_for`]).
const COLUMN_WIDTH: f32 = 200.0;

/// Horizontal padding around the table, in pixels. The column width is derived
/// from the window width minus this, so the two columns always fill the window.
const TABLE_PADDING_X: f32 = 8.0;

/// A column never gets narrower than this, however narrow the window is; below
/// it the values would be clipped rather than merely tight.
const COLUMN_MIN_WIDTH: f32 = 80.0;

/// The table's own left and right border, which the column widths have to leave
/// out: counting them makes the table a hair wider than its slot and the table
/// then shows a horizontal scrollbar at every window size.
const TABLE_BORDER: f32 = 2.0;

/// Width of the buttons in the footer, so the row of them lines up.
const BUTTON_WIDTH: f32 = 112.0;

/// One table row: the value, plus the point it was computed from.
///
/// `source` indexes the graph window's `points` in pick order, which is what
/// Delete needs; the row order here may be sorted differently.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Row {
    pub value: PointValue,
    pub source: usize,
    /// Decimal places each column is worth printing, `[x, y]`: one digit
    /// beyond the picking error at this pixel, so the table never claims
    /// precision the image does not have.
    pub places: [u8; 2],
}

/// The values, plus what they were computed from, captured in the graph window.
///
/// The graph window hands this over instead of letting this window read it:
/// View is handled inside the graph view's own update, where reading that
/// entity again would trip GPUI's single-lease rule.
#[derive(Clone)]
pub(crate) struct Snapshot {
    /// Points in graph coordinates, already in display order.
    pub rows: Vec<Row>,
    pub key: ValuesKey,
    pub save_directory: PathBuf,
    /// Name of the source image, so several Values windows are tellable apart.
    pub name: String,
}

/// One cell row of the table: the two columns are rendered from `rows`.
struct PointsTable {
    columns: [Column; 2],
    rows: Vec<Row>,
    /// How the cells print their numbers; mirrored from the view.
    format: NumberFormat,
}

impl PointsTable {
    fn new(rows: Vec<Row>) -> Self {
        // The table is a report, not an editor: no sorting, dragging or
        // resizing, so a stray drag cannot rearrange the readout. Rows can be
        // selected, but only to pick the one Delete removes.
        Self {
            columns: [Self::column("x"), Self::column("y")],
            rows,
            format: NumberFormat::default(),
        }
    }

    fn column(key: &'static str) -> Column {
        Column::new(key, key)
            .width(px(COLUMN_WIDTH))
            .text_right()
            .resizable(false)
            .movable(false)
            .selectable(false)
    }

    /// The width one column takes so that the two of them, plus the table's
    /// border, fill `available` exactly — never below [`COLUMN_MIN_WIDTH`].
    fn width_for(available: Pixels) -> Pixels {
        ((available - px(TABLE_BORDER)) / 2.0).max(px(COLUMN_MIN_WIDTH))
    }

    /// The width the columns are drawn at now.
    fn current_width(&self) -> Pixels {
        // Both columns are always changed together, so the first one speaks for
        // the pair.
        self.columns[0].width
    }

    /// Re-width both columns; the caller follows this with `TableState::refresh`,
    /// which is what re-reads them into the table's own layout.
    fn set_width(&mut self, width: Pixels) {
        for column in &mut self.columns {
            column.width = width;
        }
    }
}

impl TableDelegate for PointsTable {
    fn columns_count(&self, _cx: &App) -> usize {
        self.columns.len()
    }

    fn rows_count(&self, _cx: &App) -> usize {
        self.rows.len()
    }

    fn column(&self, col_ix: usize, _cx: &App) -> Column {
        // `col_ix` comes from the table's own column list, so it is in range
        // unless the delegate was rebuilt with fewer columns.
        self.columns[col_ix.min(self.columns.len() - 1)].clone()
    }

    fn render_th(
        &mut self,
        col_ix: usize,
        _window: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        div()
            .w_full()
            .text_right()
            .font_weight(FontWeight::BOLD)
            .child(self.column(col_ix, cx).name.clone())
    }

    fn render_td(
        &mut self,
        row_ix: usize,
        col_ix: usize,
        _window: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        let row = self.rows.get(row_ix);
        let value = row
            .map(|row| {
                if col_ix == 0 {
                    row.value.x
                } else {
                    row.value.y
                }
            })
            .unwrap_or(f64::NAN);
        let places = row.map(|row| row.places[col_ix.min(1)]).unwrap_or(0);

        div()
            .size_full()
            .flex()
            .items_center()
            .justify_end()
            // The table's own `xsmall` size sets the 12 px cell typography; the
            // theme's base size is the window rem (16), not this app's type size.
            .text_size(px(theme::FONT_SIZE))
            .text_color(cx.theme().foreground)
            .child(self.format.format(value, places))
    }

    fn render_empty(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .text_color(cx.theme().muted_foreground)
            .child("No points yet.")
    }
}

pub struct ValuesView {
    /// The graph window this table belongs to. Used to decide when this window
    /// has become an orphan; the window itself stays independent otherwise.
    parent: AnyWindowHandle,
    /// The graph window's view. Weak, so this window never keeps the graph
    /// window (or its data) alive.
    graph: WeakEntity<G3dataView>,
    table: Entity<TableState<PointsTable>>,
    /// Width the table was laid out at in the last frame, measured from its
    /// bounds in prepaint. The columns split it evenly; `None` until the first
    /// frame has drawn.
    table_width: Option<Pixels>,
    /// The points as currently displayed (already in `ordering` order).
    rows: Vec<Row>,
    /// What the rows were computed from, to skip pointless rebuilds: the graph
    /// window notifies on every mouse move.
    key: Option<ValuesKey>,
    /// Kept in step with the graph window: both windows edit the same setting,
    /// so a click here moves the radios there and vice versa.
    ordering: PointOrdering,
    /// How the cells print their numbers. Local to this window: the graph
    /// window has no such choice, and the saved files keep their own format.
    format: NumberFormat,
    save_directory: PathBuf,
    /// Source image name, shown in the title bar; refreshed with the data.
    name: String,
    last_title: Option<String>,
    error: Option<SharedString>,
    focus: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

impl ValuesView {
    fn new(
        parent: AnyWindowHandle,
        graph: Entity<G3dataView>,
        ordering: PointOrdering,
        snapshot: Snapshot,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let table = cx.new(|cx| {
            TableState::new(PointsTable::new(snapshot.rows.clone()), window, cx)
                .sortable(false)
                .row_selectable(true)
                .col_selectable(false)
                .col_movable(false)
                .col_resizable(false)
        });

        // Selecting a row is what arms Delete, so the button has to know when
        // the selection moves: the table is a separate entity, and its own
        // notifications only re-render the table itself. The same notification
        // mirrors the selected point onto the graph window, which rings it.
        let selection = cx.observe(&table, |this: &mut Self, table, cx| {
            this.sync_highlight(&table, cx);
            cx.notify();
        });

        // Live updates: adding or removing a point in the graph window
        // re-renders this table, and so does a sort choice made over there.
        // Notifications are delivered after the graph view's update finishes,
        // so reading it here is safe.
        let subscription = cx.observe(&graph, |this: &mut Self, graph, cx| {
            let (snapshot, ordering) = {
                let view = graph.read(cx);
                let ordering = view.ordering();
                (view.snapshot_in(ordering), ordering)
            };
            // A sort click in the graph window reaches us as a notification:
            // adopt it before the rows are compared, and force the rebuild
            // since the points themselves did not change.
            let reordered = this.ordering != ordering;
            this.ordering = ordering;
            this.apply(snapshot, reordered, cx);
        });

        // The ring belongs to this window: closing it must not leave a point in
        // the graph window looking selected.
        let release = cx.on_release(|this, cx| {
            let graph = this.graph.clone();
            let _ = graph.update(cx, |view, cx| view.set_highlight(None, cx));
        });

        Self {
            parent,
            graph: graph.downgrade(),
            table,
            table_width: None,
            rows: snapshot.rows,
            key: Some(snapshot.key),
            ordering,
            format: NumberFormat::default(),
            save_directory: snapshot.save_directory,
            name: snapshot.name,
            last_title: None,
            error: None,
            focus: cx.focus_handle(),
            _subscriptions: vec![subscription, selection, release],
        }
    }

    /// Replace the displayed rows. `force` rebuilds even when the underlying
    /// data did not change (re-sorting produces a new order from the same
    /// points, which the change detector would otherwise ignore).
    fn apply(&mut self, snapshot: Snapshot, force: bool, cx: &mut Context<Self>) {
        if !force && self.key.as_ref() == Some(&snapshot.key) {
            return;
        }

        self.key = Some(snapshot.key);
        self.rows = snapshot.rows;
        self.save_directory = snapshot.save_directory;
        self.name = snapshot.name;

        let rows = self.rows.clone();
        self.table.update(cx, |table, cx| {
            table.delegate_mut().rows = rows;
            // A row index means "the nth point in this order", so any change to
            // the points or to their order invalidates the highlight — and with
            // it the point that Delete would remove.
            table.clear_selection(cx);
            table.refresh(cx);
            cx.notify();
        });
        cx.notify();
    }

    /// Re-read the points with the current ordering; used when View is clicked
    /// again while the window is already open.
    pub(crate) fn refresh(
        &mut self,
        snapshot: Snapshot,
        ordering: PointOrdering,
        cx: &mut Context<Self>,
    ) {
        self.ordering = ordering;
        self.apply(snapshot, true, cx);
    }

    fn set_ordering(&mut self, ordering: PointOrdering, cx: &mut Context<Self>) {
        if self.ordering == ordering {
            return;
        }

        // The graph window owns this setting, and its own Save As reads it, so
        // the choice is pushed there rather than kept as a local override. Its
        // notify also brings the re-ordered rows back through the observer.
        let Some(graph) = self.graph.upgrade() else {
            return;
        };
        graph.update(cx, |view, cx| view.set_ordering(ordering, cx));

        // The graph window is not being updated here (this is our own event),
        // so it is safe to read directly.
        let snapshot = {
            let view = graph.read(cx);
            view.snapshot_in(ordering)
        };
        self.ordering = ordering;
        self.apply(snapshot, true, cx);
    }

    /// Mirror the table's selection onto the graph window, which draws a ring
    /// around the point that row was computed from.
    ///
    /// A row is selected to be read (and, with Delete, removed), so showing
    /// *which* mark it is beats scanning the image for the same numbers.
    fn sync_highlight(&self, table: &Entity<TableState<PointsTable>>, cx: &mut Context<Self>) {
        let source = table
            .read(cx)
            .selected_row()
            .and_then(|row| self.rows.get(row))
            .map(|row| row.source);

        let graph = self.graph.clone();
        // The graph window may have closed first; then there is nothing to
        // highlight, and the failed update is all the notice we need.
        let _ = graph.update(cx, |view, cx| view.set_highlight(source, cx));
    }

    fn set_format(&mut self, format: NumberFormat, cx: &mut Context<Self>) {
        if self.format == format {
            return;
        }
        self.format = format;
        self.table.update(cx, |table, cx| {
            table.delegate_mut().format = format;
            table.refresh(cx);
            cx.notify();
        });
        cx.notify();
    }

    /// The values in display order, for the export and the clipboard.
    fn values(&self) -> Vec<PointValue> {
        self.rows.iter().map(|row| row.value).collect()
    }

    /// Copy the table — header included, tab separated — so a spreadsheet
    /// splits it into two columns on paste. The numbers are copied exactly as
    /// displayed, which is the point of the format selector and of the
    /// error-derived precision.
    fn do_copy(&mut self, cx: &mut Context<Self>) {
        if self.rows.is_empty() {
            return;
        }

        let cells: Vec<(PointValue, [u8; 2])> = self
            .rows
            .iter()
            .map(|row| (row.value, row.places))
            .collect();
        let text = model::format_tsv(&cells, self.format);
        cx.write_to_clipboard(ClipboardItem::new_string(text));
    }

    /// Delete the selected point here and in the graph window.
    ///
    /// The graph window owns the points, so the removal goes through it and
    /// comes back through the observer as a fresh snapshot. When the removed
    /// point was the last one there is nothing left to show, and the window
    /// closes itself.
    fn delete_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(row_ix) = self.table.read(cx).selected_row() else {
            return;
        };
        let Some(source) = self.rows.get(row_ix).map(|row| row.source) else {
            return;
        };

        let last = self.rows.len() == 1;
        let Some(graph) = self.graph.upgrade() else {
            return;
        };
        graph.update(cx, |view, cx| view.remove_points(&[source], cx));

        if last {
            window.remove_window();
        }
    }

    /// Save the displayed rows. Same formats, same extension rules and the same
    /// starting directory as the graph window's Save As.
    fn do_save_as(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let values = self.values();
        let directory = self.save_directory.clone();
        let use_fallback = crate::file_dialog::prefer_fallback();
        let rx = if use_fallback {
            None
        } else {
            Some(cx.prompt_for_new_path(&directory, Some("untitled.txt")))
        };
        let fallback_directory = directory.clone();

        cx.spawn_in(window, async move |this, async_cx| {
            let fallback = |cx: &mut gpui::AsyncWindowContext| {
                let directory = fallback_directory.clone();
                cx.background_spawn(async move {
                    crate::file_dialog::save_path("Save File", &directory, Some("untitled.txt"))
                })
            };

            let result = match rx {
                None => fallback(async_cx).await,
                Some(rx) => {
                    let executor = async_cx.background_executor();
                    let answer = match crate::file_dialog::portal_timeout() {
                        Some(limit) => rx.with_timeout(limit, executor).await,
                        None => Ok(rx.await),
                    };
                    match answer {
                        Ok(Ok(Ok(Some(path)))) => Ok(Some(path)),
                        Ok(Ok(Ok(None))) => return,
                        Ok(Ok(Err(error))) => {
                            Err(format!("Could not open the save dialog: {error:#}"))
                        }
                        Ok(Err(_)) => return,
                        Err(_) => fallback(async_cx).await,
                    }
                }
            };

            let path = match result {
                Ok(Some(path)) => path,
                Ok(None) => return,
                Err(message) => {
                    let message: SharedString = message.into();
                    let _ = this.update(async_cx, |this, cx| {
                        this.error = Some(message);
                        cx.notify();
                    });
                    return;
                }
            };
            let bytes = model::encode_export(&path, &values);
            let result = std::fs::write(&path, bytes);
            let _ = this.update(async_cx, |this, cx| {
                this.error = match result {
                    Ok(()) => None,
                    Err(error) => {
                        Some(format!("Could not save '{}': {error}", path.display()).into())
                    }
                };
                cx.notify();
            });
        })
        .detach();
    }

    fn toolbar(&self) -> impl IntoElement {
        div()
            .flex_none()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap_2()
            .px_2()
            .py_1()
            .child(
                div()
                    .flex_none()
                    .font_weight(FontWeight::BOLD)
                    .text_size(px(theme::FONT_SIZE))
                    .text_color(theme::text_hsla())
                    .child("Digitized values"),
            )
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(rgb(theme::TEXT_DIM))
                    .whitespace_nowrap()
                    .child(format!("{} points", self.rows.len())),
            )
    }

    fn footer(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let sort_index = match self.ordering {
            PointOrdering::None => 0,
            PointOrdering::ByX => 1,
            PointOrdering::ByY => 2,
        };
        let format_index = match self.format {
            NumberFormat::Scientific => 0,
            NumberFormat::General => 1,
        };

        let has_rows = !self.rows.is_empty();
        let has_selection = self.table.read(cx).selected_row().is_some();

        // A caption inside a control row: small, bold, and clearly a label
        // rather than a choice.
        let caption = |text: &'static str| {
            Label::new(text)
                .flex_none()
                .font_semibold()
                .text_size(px(theme::FONT_SIZE))
                .text_color(theme::text_hsla())
                .whitespace_nowrap()
        };

        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap_2()
            .p_2()
            .border_t_1()
            .border_color(rgb(theme::BORDER))
            // Both settings describe how the table below reads, so they share
            // one line: sort on the left, format on the right. The row wraps
            // instead of clipping when the window is narrowed.
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        h_flex()
                            .items_center()
                            .gap_2()
                            .child(caption("Sort data:"))
                            .child(
                                RadioGroup::horizontal("values-sort")
                                    .gap_2()
                                    .selected_index(Some(sort_index))
                                    .children([
                                        Radio::new("values-order-none")
                                            .small()
                                            .text_size(px(theme::OPTION_FONT_SIZE))
                                            .label("None"),
                                        Radio::new("values-order-x")
                                            .small()
                                            .text_size(px(theme::OPTION_FONT_SIZE))
                                            .label("By X"),
                                        Radio::new("values-order-y")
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
                                        this.set_ordering(ordering, cx)
                                    })),
                            ),
                    )
                    .child(
                        h_flex()
                            .items_center()
                            .gap_2()
                            .child(caption("Format:"))
                            .child(
                                RadioGroup::horizontal("values-format")
                                    .gap_2()
                                    .selected_index(Some(format_index))
                                    .children([
                                        Radio::new("values-format-scientific")
                                            .small()
                                            .text_size(px(theme::OPTION_FONT_SIZE))
                                            .label("Scientific"),
                                        Radio::new("values-format-general")
                                            .small()
                                            .text_size(px(theme::OPTION_FONT_SIZE))
                                            .label("General"),
                                    ])
                                    .on_change(cx.listener(|this, index, _window, cx| {
                                        let format = if *index == 1 {
                                            NumberFormat::General
                                        } else {
                                            NumberFormat::Scientific
                                        };
                                        this.set_format(format, cx)
                                    })),
                            ),
                    ),
            )
            .child(
                h_flex()
                    .flex_wrap()
                    .items_center()
                    .justify_center()
                    .gap_1()
                    .child(
                        Button::new("values-save-as")
                            .label("Save As...")
                            .small()
                            .h(px(23.))
                            .w(px(BUTTON_WIDTH))
                            .on_click(
                                cx.listener(|this, _event, window, cx| this.do_save_as(window, cx)),
                            ),
                    )
                    .child(
                        Button::new("values-copy")
                            .label("Copy table")
                            .small()
                            .h(px(23.))
                            .w(px(BUTTON_WIDTH))
                            .disabled(!has_rows)
                            .on_click(cx.listener(|this, _event, _window, cx| this.do_copy(cx))),
                    )
                    .child(
                        Button::new("values-delete")
                            .label("Delete")
                            .small()
                            .h(px(23.))
                            .w(px(BUTTON_WIDTH))
                            .disabled(!has_selection)
                            .on_click(cx.listener(|this, _event, window, cx| {
                                this.delete_selected(window, cx)
                            })),
                    ),
            )
    }

    fn error_strip(&self, message: SharedString, cx: &mut Context<Self>) -> impl IntoElement {
        div().flex_none().mx_2().mb_1().child(
            Alert::error("values-error", message)
                .small()
                .on_close(cx.listener(|this, _event, _window, cx| {
                    this.error = None;
                    cx.notify();
                })),
        )
    }
}

impl Render for ValuesView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Same as the graph window: keep a focus target, so the Close Window
        // shortcut has something to travel along.
        if window.focused(cx).is_none() {
            window.focus(&self.focus, cx);
        }

        // The graph window may have loaded another image since this one opened.
        let title = format!("Values - {} - g3data-rs", self.name);
        if self.last_title.as_deref() != Some(title.as_str()) {
            window.set_window_title(&title);
            self.last_title = Some(title);
        }

        // The two columns split whatever width the table was actually laid out
        // at, so the readout stays readable at any window size instead of being
        // cut off by a horizontal scrollbar or leaving half the window empty.
        //
        // The number comes from the previous frame's prepaint (see the listener
        // on the table container): the table's own bounds are the truth, and
        // `viewport_size` is not necessarily refreshed by the time this runs.
        // The table keeps its own copy of the widths — that is what a drag or a
        // fit edits — so it has to be told when the number changes.
        if let Some(available) = self.table_width {
            let width = PointsTable::width_for(available);
            if self.table.read(cx).delegate().current_width() != width {
                self.table.update(cx, |table, cx| {
                    table.delegate_mut().set_width(width);
                    table.refresh(cx);
                });
            }
        }

        let error = self
            .error
            .clone()
            .map(|message| self.error_strip(message, cx).into_any_element());

        div()
            .id("values-root")
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(theme::WINDOW_BG))
            .text_size(px(theme::FONT_SIZE))
            .text_color(theme::text_hsla())
            .track_focus(&self.focus)
            .key_context("G3dataValues")
            .on_action(
                cx.listener(|_this, _: &crate::actions::CloseWindow, window, _cx| {
                    window.remove_window()
                }),
            )
            .child(self.toolbar())
            .child(
                div()
                    .flex_1()
                    .min_h(px(0.))
                    .px(px(TABLE_PADDING_X))
                    .pb_1()
                    // The table is the one element whose width decides the
                    // column layout, so report its measured bounds back to the
                    // next frame, which then sizes both columns from them.
                    .on_children_prepainted({
                        let view = cx.entity().downgrade();
                        move |bounds, _window, cx| {
                            let Some(width) = bounds.first().map(|b| b.size.width) else {
                                return;
                            };
                            view.update(cx, |this, cx| {
                                if this.table_width != Some(width) {
                                    this.table_width = Some(width);
                                    cx.notify();
                                }
                            })
                            .ok();
                        }
                    })
                    .child(
                        // The columns always fit, so only the vertical
                        // scrollbar is ever meaningful.
                        DataTable::new(&self.table)
                            .stripe(true)
                            .small()
                            .scrollbar_visible(true, false),
                    ),
            )
            .children(error)
            .child(self.footer(cx))
    }
}

/// Open the values window for `graph`, owned by the window `parent`.
///
/// Returns the window handle and the view entity. The window is wrapped in GPUI
/// Base's `Root` (by `gpui_kit::open_window`), so its handle names the `Root`,
/// not the `ValuesView`; the entity is kept alongside it.
pub fn open(
    cx: &mut App,
    parent: AnyWindowHandle,
    graph: Entity<G3dataView>,
    ordering: PointOrdering,
    snapshot: Snapshot,
) -> Result<(AnyWindowHandle, Entity<ValuesView>), String> {
    let bounds = Bounds::centered(None, size(px(520.), px(560.)), cx);
    let title = format!("Values - {} - g3data-rs", snapshot.name);

    gpui_kit::open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions {
                title: Some(SharedString::from(title)),
                ..Default::default()
            }),
            app_id: Some("g3data-rs".to_string()),
            window_min_size: Some(size(px(300.), px(320.))),
            ..Default::default()
        },
        cx,
        move |window, cx| {
            cx.new(|cx| ValuesView::new(parent, graph, ordering, snapshot, window, cx))
        },
    )
    .map_err(|error| format!("{error:#}"))
}

/// Close every values window whose graph window is gone.
///
/// Called from the application's window-closed observer, after the closed
/// window has left `cx.windows()`: a values window whose parent id is no longer
/// in that list has lost its graph and must go too. The close itself is
/// deferred because the observer runs in the middle of the platform's own
/// window teardown.
pub fn close_orphaned(cx: &mut App) {
    let live: Vec<WindowId> = cx
        .windows()
        .iter()
        .map(|window| window.window_id())
        .collect();
    let mut orphans = Vec::new();

    for handle in cx.windows() {
        // Every application window is rooted in GPUI Base's `Root` (see
        // `gpui_kit::open_window`); the graph/values view is the content it
        // wraps. Ask the root whether that content is a values window, and for
        // the window it belongs to.
        let Ok(parent) = handle.read::<gpui_kit::base::Root, _, _>(cx, |root, cx| {
            let view = root.read(cx).view().clone().downcast::<ValuesView>().ok()?;
            Some(view.read(cx).parent.window_id())
        }) else {
            continue;
        };
        let Some(parent) = parent else {
            continue;
        };
        if !live.contains(&parent) {
            orphans.push(handle);
        }
    }

    if orphans.is_empty() {
        return;
    }

    cx.defer(move |cx| {
        for handle in orphans {
            let _ = handle.update(cx, |_root, window, _cx| window.remove_window());
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn columns_split_the_width_the_window_gives_them() {
        // Two columns, so each takes half of what is left after the padding.
        assert_eq!(PointsTable::width_for(px(800.0)), px(399.0));
        assert_eq!(PointsTable::width_for(px(503.0)), px(250.5));
    }

    #[test]
    fn columns_stop_shrinking_at_the_minimum_width() {
        // A window narrower than two minimum columns keeps them readable and
        // lets the table scroll horizontally instead of clipping the numbers.
        assert_eq!(PointsTable::width_for(px(100.0)), px(COLUMN_MIN_WIDTH));
        assert_eq!(PointsTable::width_for(px(0.0)), px(COLUMN_MIN_WIDTH));
    }

    #[test]
    fn both_columns_are_resized_together() {
        let mut table = PointsTable::new(Vec::new());
        table.set_width(px(320.0));
        assert_eq!(table.columns[0].width, px(320.0));
        assert_eq!(table.columns[1].width, px(320.0));
        assert_eq!(table.current_width(), px(320.0));
    }
}
