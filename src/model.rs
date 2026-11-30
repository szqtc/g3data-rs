//! Core data model of g3data, ported from the original C implementation
//! (`points.c`, `sort.c`, `main.h`).
//!
//! The math is kept numerically equivalent to the original: a graph is
//! digitized by specifying two points on the x axis and two points on the y
//! axis, and every other pixel is mapped onto the value space with a bilinear
//! (optionally logarithmic) transform.

use std::path::Path;

/// A digitized point, in graph coordinates.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PointValue {
    pub x: f64,
    pub y: f64,
}

/// How to order the points before exporting them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PointOrdering {
    /// Keep the order in which the points were picked.
    #[default]
    None,
    ByX,
    ByY,
}

/// The four control points that anchor the pixel -> value transform.
///
/// `image` holds pixel coordinates inside the (possibly rescaled) image;
/// `values` holds the corresponding graph values typed in by the user.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ControlPoints {
    pub image: [[i32; 2]; 4],
    pub values: [f64; 4],
    /// Whether the text entry of each control point currently holds text.
    /// (The original checks the entry contents, not the parsed numbers.)
    pub filled: [bool; 4],
}

impl Default for ControlPoints {
    fn default() -> Self {
        Self {
            image: [[-1; 2]; 4],
            values: [0.0; 4],
            filled: [false; 4],
        }
    }
}

impl ControlPoints {
    pub fn is_set(&self, index: usize) -> bool {
        self.image[index][0] != -1 || self.image[index][1] != -1
    }

    pub fn any_set(&self) -> bool {
        (0..4).any(|i| self.is_set(i))
    }

    pub fn all_values_filled(&self) -> bool {
        self.filled.iter().all(|f| *f)
    }

    /// Whether the graph can be converted to data coordinates at all.
    ///
    /// Both halves of every reference point are needed: without the image
    /// positions `calc_point_value` divides by zero, and without the four
    /// values the axes have no scale. This is the same guard the status
    /// readout uses, extended to the point positions.
    pub fn is_calibrated(&self) -> bool {
        (0..4).all(|i| self.is_set(i)) && self.all_values_filled()
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

/// Result of `CalcPointValue` in the original.
///
/// `x_log` / `y_log` select a base-10 logarithmic mapping for the respective
/// axis. The pixel arguments are in image space.
pub fn calc_point_value(
    x_pos: i32,
    y_pos: i32,
    control: &ControlPoints,
    x_log: bool,
    y_log: bool,
) -> PointValue {
    let c = &control.image;
    let coords = &control.values;

    let x21 = (c[1][0] - c[0][0]) as f64;
    let y21 = (c[1][1] - c[0][1]) as f64;
    let x43 = (c[3][0] - c[2][0]) as f64;
    let y43 = (c[3][1] - c[2][1]) as f64;

    // Recalculate the control point values on a base-10 log axis, matching the
    // log10 labels in the UI. The base cancels between this transform and the
    // inverse below (v = v1 * (v2/v1)^t), so the digitized values are the same
    // as the original C implementation's log()/exp() pair.
    let rlc = [
        if x_log { coords[0].log10() } else { coords[0] },
        if x_log { coords[1].log10() } else { coords[1] },
        if y_log { coords[2].log10() } else { coords[2] },
        if y_log { coords[3].log10() } else { coords[3] },
    ];

    let alpha_at = |x: f64, y: f64| -> f64 {
        ((c[0][0] as f64 - x) - (c[0][1] as f64 - y) * (x43 / y43)) / (x21 - (y21 * x43) / y43)
    };
    let beta_at = |x: f64, y: f64| -> f64 {
        ((c[2][1] as f64 - y) - (c[2][0] as f64 - x) * (y21 / x21)) / (y43 - (x43 * y21) / x21)
    };

    let map_x = |alpha: f64| -> f64 {
        let value = -alpha * (rlc[1] - rlc[0]) + rlc[0];
        if x_log {
            10f64.powf(value)
        } else {
            value
        }
    };
    let map_y = |beta: f64| -> f64 {
        let value = -beta * (rlc[3] - rlc[2]) + rlc[2];
        if y_log {
            10f64.powf(value)
        } else {
            value
        }
    };

    let (xp, yp) = (x_pos as f64, y_pos as f64);
    PointValue {
        x: map_x(alpha_at(xp, yp)),
        y: map_y(beta_at(xp, yp)),
    }
}

/// The picking error of a digitized point, in value units.
///
/// Ported from the tail of the original `CalcPointValue`: the value is sampled
/// one pixel either side of the clicked one (on the diagonal, exactly as the
/// original does) and a quarter of the difference is taken as the error. On a
/// linear axis that works out to half a pixel worth of value — the rounding of
/// the click itself; on a logarithmic axis it becomes a small fraction of the
/// reading, which is the honest way to state it there.
pub fn calc_point_error(
    x_pos: i32,
    y_pos: i32,
    control: &ControlPoints,
    x_log: bool,
    y_log: bool,
) -> PointValue {
    let ahead = calc_point_value(x_pos + 1, y_pos + 1, control, x_log, y_log);
    let behind = calc_point_value(x_pos - 1, y_pos - 1, control, x_log, y_log);
    PointValue {
        x: ((ahead.x - behind.x) / 4.0).abs(),
        y: ((ahead.y - behind.y) / 4.0).abs(),
    }
}

/// Decimal places a reading deserves when its picking error is `error`: one
/// digit beyond the error's leading digit, so `0.05` keeps three decimals and
/// `500` keeps none.
pub fn places_for_error(error: f64) -> u8 {
    if !error.is_finite() || error <= 0.0 {
        // Nothing to go on (an uncalibrated or degenerate transform): print
        // enough digits to show what the number is, and no more.
        return PLACES_WITHOUT_AN_ESTIMATE;
    }
    let leading = error.log10().floor();
    (1.0 - leading).clamp(0.0, 15.0) as u8
}

/// Fallback for [`places_for_error`] when the transform yields no error at all.
const PLACES_WITHOUT_AN_ESTIMATE: u8 = 8;

/// Sort the points in place, mirroring `Order()` from `sort.c`.
pub fn order_points(points: &mut [PointValue], ordering: PointOrdering) {
    order_by(points, ordering, |point| point);
}

/// Sort arbitrary items by one axis of the value they carry.
///
/// `order_points` is the special case where the item *is* the value. The values
/// window keeps the index of the picked point next to its value, so a row can
/// be traced back and deleted; sorting the pair as a unit keeps the table and
/// the exported files in exactly the same order.
pub fn order_by<T>(items: &mut [T], ordering: PointOrdering, value: impl Fn(&T) -> &PointValue) {
    match ordering {
        PointOrdering::None => {}
        PointOrdering::ByX => items.sort_by(|a, b| value(a).x.total_cmp(&value(b).x)),
        PointOrdering::ByY => items.sort_by(|a, b| value(a).y.total_cmp(&value(b).y)),
    }
}

// ------------------------------------------------------------- output formats

/// Serialize the points as plain text in the original g3data shape: two
/// space-separated `%.12g` columns per line.
pub fn format_text(values: &[PointValue]) -> String {
    let mut output = String::new();
    for value in values {
        output.push_str(&format_g(value.x, 12));
        output.push_str("  ");
        output.push_str(&format_g(value.y, 12));
        output.push('\n');
    }
    output
}

/// Serialize the points as CSV with an `x,y` header row. `pandas.read_csv`
/// picks the header up by default; `numpy.loadtxt` users pass `skiprows=1`.
pub fn format_csv(values: &[PointValue]) -> String {
    let mut output = String::from("x,y\n");
    for value in values {
        output.push_str(&format_g(value.x, 12));
        output.push(',');
        output.push_str(&format_g(value.y, 12));
        output.push('\n');
    }
    output
}

/// Serialize the points as a NumPy `.npy` file (format version 1.0): a
/// little-endian float64 array of shape `(n, 2)`, so `np.load(f)` yields the
/// x and y columns directly.
///
/// The header is a Python dict literal, space-padded so that the whole header
/// (magic string, two version bytes, 2-byte length and the dict) is a multiple
/// of 64 bytes, as the format requires.
pub fn format_npy(values: &[PointValue]) -> Vec<u8> {
    let dict = format!(
        "{{'descr': '<f8', 'fortran_order': False, 'shape': ({}, 2), }}",
        values.len()
    );
    // 6 (magic) + 1 (major) + 1 (minor) + 2 (header length) bytes.
    const PREFIX: usize = 10;

    // The dict itself, the padding and the terminating newline together must
    // make `PREFIX + header` a multiple of 64.
    let mut header_len = dict.len() + 1;
    if !(PREFIX + header_len).is_multiple_of(64) {
        header_len += 64 - (PREFIX + header_len) % 64;
    }
    let padding = header_len - dict.len() - 1;

    let mut output = Vec::with_capacity(PREFIX + header_len + values.len() * 16);
    output.extend_from_slice(b"\x93NUMPY");
    output.push(1);
    output.push(0);
    output.extend_from_slice(&(header_len as u16).to_le_bytes());
    output.extend_from_slice(dict.as_bytes());
    output.extend(std::iter::repeat_n(b' ', padding));
    output.push(b'\n');
    for value in values {
        output.extend_from_slice(&value.x.to_le_bytes());
        output.extend_from_slice(&value.y.to_le_bytes());
    }
    output
}

/// Format a float the way C's `printf("%.5f")` does.
pub fn format_f5(value: f64) -> String {
    if value.is_nan() {
        "-nan".to_string()
    } else if value.is_infinite() {
        if value.is_sign_negative() {
            "-inf".to_string()
        } else {
            "inf".to_string()
        }
    } else {
        format!("{value:.5}")
    }
}

/// Format a value for the "Processing information" fields.
///
/// Everyday numbers keep the original `%.5f` shape. Values that fixed point
/// would render either unreadable (`0.00000` for 1e-6) or silly long
/// (`23456000.00000`) switch to scientific notation: `1e-6`, `2.3456e7`.
pub fn format_status(value: f64) -> String {
    if !value.is_finite() || value == 0.0 {
        return format_f5(value);
    }
    let magnitude = value.abs();
    if (1e-4..1e6).contains(&magnitude) {
        return format_f5(value);
    }
    // `{:.5e}` yields `2.34560e7`; drop the trailing zeros of the mantissa.
    let exponential = format!("{value:.5e}");
    match exponential.split_once('e') {
        Some((mantissa, exponent)) => {
            format!("{}e{}", trim_trailing_zeros(mantissa), exponent)
        }
        None => exponential,
    }
}

/// Format a float the way C's `printf("%.12g")` does.
pub fn format_g(value: f64, precision: usize) -> String {
    if value == 0.0 {
        return "0".to_string();
    }
    if value.is_nan() {
        return "-nan".to_string();
    }
    if value.is_infinite() {
        return if value.is_sign_negative() { "-inf" } else { "inf" }.to_string();
    }

    let precision = precision.max(1);
    let exponential = format!("{:.*e}", precision - 1, value);
    let (mantissa, exponent) = exponential
        .split_once('e')
        .expect("`{:e}` always prints an exponent");
    let exponent: i32 = exponent.parse().expect("exponent is an integer");

    if exponent < -4 || exponent >= precision as i32 {
        let mantissa = trim_trailing_zeros(mantissa);
        let sign = if exponent < 0 { '-' } else { '+' };
        format!("{mantissa}e{sign}{:02}", exponent.abs())
    } else {
        let decimals = (precision as i32 - 1 - exponent).max(0) as usize;
        trim_trailing_zeros(&format!("{value:.decimals$}")).to_string()
    }
}

fn trim_trailing_zeros(text: &str) -> &str {
    if text.contains('.') {
        let trimmed = text.trim_end_matches('0');
        trimmed.trim_end_matches('.')
    } else {
        text
    }
}

/// How the values table renders its numbers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NumberFormat {
    /// Always exponential: `1.234e5`.
    #[default]
    Scientific,
    /// `%g`-like: fixed point for everyday magnitudes, `E` exponents outside
    /// `1e-4 .. 1e<digits>` (`12.3450`, `1.2340E24`, and `12.` when the budget
    /// leaves no decimals at all).
    General,
}

impl NumberFormat {
    /// Print `value` at the precision the pixel grid justifies: `places` is how
    /// many decimals are worth keeping (see [`places_for_error`]), and the
    /// style decides how to spend them.
    pub fn format(self, value: f64, places: u8) -> String {
        let digits = significant_digits(value, places);
        match self {
            NumberFormat::Scientific => format_scientific(value, digits),
            NumberFormat::General => format_general(value, digits),
        }
    }
}

/// How many significant digits to print for `value` when its last meaningful
/// digit sits at 10^-`places`: 12.34 with two decimals keeps four.
fn significant_digits(value: f64, places: u8) -> usize {
    if !value.is_finite() || value == 0.0 {
        return usize::from(places).max(1);
    }
    // The decimal exponent comes from the printed form rather than `log10`,
    // which rounds values like 1000 the wrong way on the boundary.
    let before_point = decimal_exponent(value) + 1;
    (before_point + i32::from(places)).clamp(1, 15) as usize
}

/// The exponent of `value` in scientific notation: `1234` -> 3, `0.001` -> -3.
fn decimal_exponent(value: f64) -> i32 {
    format!("{value:e}")
        .split_once('e')
        .and_then(|(_, exponent)| exponent.parse().ok())
        .unwrap_or(0)
}

/// Format a value in scientific notation, keeping `digits` significant digits.
///
/// The mantissa is padded to `digits` digits, so a table column keeps its
/// decimal points aligned: `12.5` prints as `1.250e1`, not `1.25e1`.
pub fn format_scientific(value: f64, digits: usize) -> String {
    if value.is_nan() {
        return "-nan".to_string();
    }
    if value.is_infinite() {
        return if value.is_sign_negative() { "-inf" } else { "inf" }.to_string();
    }

    let digits = digits.clamp(1, 17);
    format!("{value:.*e}", digits - 1)
}

/// Format a value the way Python's `%g` does with `digits` significant digits,
/// except that the exponent is upper case, integral values keep the decimal
/// point, and the fraction is padded to the digit budget so the column lines
/// up: `12.3450`, `-34532.000`, `1.2340E24`, `0.000100`, `1.0000E-7`.
pub fn format_general(value: f64, digits: usize) -> String {
    if value.is_nan() {
        return "-nan".to_string();
    }
    if value.is_infinite() {
        return if value.is_sign_negative() { "-inf" } else { "inf" }.to_string();
    }

    let digits = digits.clamp(1, 17) as i32;
    let exponential = format!("{:.*e}", digits as usize - 1, value);
    let (mantissa, exponent) = exponential
        .split_once('e')
        .expect("`{:e}` always prints an exponent");
    let exponent: i32 = exponent.parse().expect("exponent is an integer");

    // `%g` switches to the exponent form outside `1e-4 .. 1e<digits>`.
    if exponent < -4 || exponent >= digits {
        return format!("{mantissa}E{exponent}");
    }

    let decimals = (digits - 1 - exponent).max(0) as usize;
    let fixed = format!("{value:.decimals$}");
    match fixed.split_once('.') {
        Some((integer, fraction)) => {
            format!("{integer}.{fraction}")
        }
        // No room for decimals at this magnitude (a zero error estimate, say);
        // still mark the value as a float.
        None => format!("{fixed}."),
    }
}

/// Encode `values` in the format implied by the file name: `.csv` gets an
/// `x,y` header row, `.npy` a NumPy float64 array of shape (n, 2), everything
/// else the original space-separated text.
pub fn encode_export(path: &Path, values: &[PointValue]) -> Vec<u8> {
    let extension = path
        .extension()
        .and_then(|extension| extension.to_str())
        .map(|extension| extension.to_ascii_lowercase())
        .unwrap_or_default();

    match extension.as_str() {
        "csv" => format_csv(values).into_bytes(),
        "npy" => format_npy(values),
        _ => format_text(values).into_bytes(),
    }
}

/// The table as tab-separated text with an `x`/`y` header row: what the values
/// window puts on the clipboard, so pasting into a spreadsheet fills two
/// columns instead of one.
///
/// Each row carries its own `[x, y]` decimal places, since a logarithmic axis
/// resolves a different number of digits at each magnitude.
pub fn format_tsv(rows: &[(PointValue, [u8; 2])], number_format: NumberFormat) -> String {
    let mut output = String::from("x\ty\n");
    for (value, places) in rows {
        output.push_str(&number_format.format(value.x, places[0]));
        output.push('\t');
        output.push_str(&number_format.format(value.y, places[1]));
        output.push('\n');
    }
    output
}

/// Parse a leading float out of `text`, like `sscanf(text, "%lf")` does.
///
/// Returns `None` when no number could be parsed (the caller then keeps the
/// previous value, exactly like the original does on an empty entry).
pub fn parse_leading_f64(text: &str) -> Option<f64> {
    let text = text.trim_start();
    let mut end = 0;
    let bytes = text.as_bytes();
    let mut seen_digit = false;
    let mut seen_dot = false;

    while end < bytes.len() {
        let c = bytes[end] as char;
        match c {
            '0'..='9' => seen_digit = true,
            '.' if !seen_dot => seen_dot = true,
            '-' | '+' if end == 0 => {}
            'e' | 'E' if seen_digit => {
                // Accept an exponent only if it is followed by digits.
                let mut probe = end + 1;
                if probe < bytes.len() && (bytes[probe] == b'-' || bytes[probe] == b'+') {
                    probe += 1;
                }
                if probe < bytes.len() && bytes[probe].is_ascii_digit() {
                    end = probe;
                    while end < bytes.len() && bytes[end].is_ascii_digit() {
                        end += 1;
                    }
                    break;
                }
                break;
            }
            _ => break,
        }
        end += 1;
    }

    if !seen_digit {
        return None;
    }

    text[..end].parse::<f64>().ok()
}

/// The options that can be provided on the command line.
///
/// Every field's default is "not specified", so `Default` is derived.
#[derive(Clone, Debug, Default)]
pub struct LoadOptions {
    pub height: Option<i32>,
    pub width: Option<i32>,
    pub scale: Option<f64>,
    pub x_is_log: bool,
    pub y_is_log: bool,
    pub control_point_coords: [Option<f64>; 4],
}

impl LoadOptions {
    /// Compute the scale factor to apply to an image of the given size,
    /// following `g3data_image_insert()`.
    pub fn resolve_scale(&self, width: u32, height: u32) -> Option<f64> {
        if let Some(scale) = self.scale {
            return Some(scale);
        }
        match (self.width, self.height) {
            (None, None) => None,
            (Some(_), Some(_)) => {
                let sw = self.width.unwrap() as f64 / width as f64;
                let sh = self.height.unwrap() as f64 / height as f64;
                Some(sw.min(sh))
            }
            (Some(w), None) => Some(w as f64 / width as f64),
            (None, Some(h)) => Some(h as f64 / height as f64),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_uses_scientific_notation_outside_the_comfortable_range() {
        assert_eq!(format_status(1e-6), "1e-6");
        assert_eq!(format_status(2.3456e7), "2.3456e7");
        assert_eq!(format_status(1.3e-32), "1.3e-32");
        assert_eq!(format_status(-4.75e-9), "-4.75e-9");
        assert_eq!(format_status(1.5e300), "1.5e300");
    }

    #[test]
    fn status_keeps_five_decimals_for_everyday_values() {
        assert_eq!(format_status(0.0), "0.00000");
        assert_eq!(format_status(12.345678), "12.34568");
        assert_eq!(format_status(-3.5), "-3.50000");
        assert_eq!(format_status(0.0001), "0.00010");
        assert_eq!(format_status(999_999.0), "999999.00000");
    }

    fn linear_control() -> ControlPoints {
        // A 100x100 plot area: x axis from 0..=10, y axis from 0..=100 (inverted).
        ControlPoints {
            image: [[10, 90], [110, 90], [10, 90], [10, 10]],
            values: [0.0, 10.0, 0.0, 100.0],
            filled: [true; 4],
        }
    }

    #[test]
    fn linear_transform_maps_axis_points() {
        let control = linear_control();
        let left = calc_point_value(10, 90, &control, false, false);
        assert!((left.x - 0.0).abs() < 1e-9);
        assert!((left.y - 0.0).abs() < 1e-9);

        let right = calc_point_value(110, 90, &control, false, false);
        assert!((right.x - 10.0).abs() < 1e-9);

        let top = calc_point_value(10, 10, &control, false, false);
        assert!((top.y - 100.0).abs() < 1e-9);
    }

    #[test]
    fn linear_transform_midpoint() {
        let control = linear_control();
        let mid = calc_point_value(60, 50, &control, false, false);
        assert!((mid.x - 5.0).abs() < 1e-9);
        assert!((mid.y - 50.0).abs() < 1e-9);
    }

    #[test]
    fn logarithmic_transform_maps_decades() {
        let control = ControlPoints {
            image: [[0, 0], [100, 0], [0, 0], [0, 100]],
            values: [1.0, 100.0, 1.0, 1000.0],
            filled: [true; 4],
        };
        let point = calc_point_value(50, 50, &control, true, true);
        assert!((point.x - 10.0).abs() < 1e-6);
        assert!((point.y - 31.6227766016838).abs() < 1e-6);
        // A quarter of the way along a 1..100 decade is 10^0.5, not 25.75.
        // This also guards the log10/powf pair against the old ln/exp values.
        let quarter = calc_point_value(25, 50, &control, true, true);
        assert!((quarter.x - 10f64.powf(0.5)).abs() < 1e-6);
    }

    #[test]
    fn ordering_sorts_by_axis() {
        let mut points = [
            PointValue { x: 3.0, y: 1.0 },
            PointValue { x: 1.0, y: 5.0 },
            PointValue { x: 2.0, y: 3.0 },
        ];
        order_points(&mut points, PointOrdering::ByX);
        assert_eq!(points.iter().map(|p| p.x).collect::<Vec<_>>(), vec![1.0, 2.0, 3.0]);
        order_points(&mut points, PointOrdering::ByY);
        assert_eq!(points.iter().map(|p| p.y).collect::<Vec<_>>(), vec![1.0, 3.0, 5.0]);
    }

    #[test]
    fn ordering_keeps_the_source_index_with_its_value() {
        // The values window sorts rows that remember where they came from; the
        // index has to travel with the value or Delete would hit another point.
        let mut rows = [
            (0usize, PointValue { x: 3.0, y: 1.0 }),
            (1, PointValue { x: 1.0, y: 5.0 }),
            (2, PointValue { x: 2.0, y: 3.0 }),
        ];
        order_by(&mut rows, PointOrdering::ByX, |row| &row.1);
        assert_eq!(rows.iter().map(|row| row.0).collect::<Vec<_>>(), vec![1, 2, 0]);

        order_by(&mut rows, PointOrdering::ByY, |row| &row.1);
        assert_eq!(rows.iter().map(|row| row.0).collect::<Vec<_>>(), vec![0, 2, 1]);
    }

    #[test]
    fn g_format_matches_c() {
        assert_eq!(format_g(0.0, 12), "0");
        assert_eq!(format_g(1.0, 12), "1");
        assert_eq!(format_g(10.0, 12), "10");
        assert_eq!(format_g(0.5, 12), "0.5");
        assert_eq!(format_g(1.0e-5, 12), "1e-05");
        // %g switches to scientific notation only for exponents < -4 or >= 12.
        assert_eq!(format_g(123456789012.0, 12), "123456789012");
        assert_eq!(format_g(1.234567890123e12, 12), "1.23456789012e+12");
        assert_eq!(format_g(1.0 / 3.0, 12), "0.333333333333");
        assert_eq!(format_g(-2.5e-7, 12), "-2.5e-07");
    }

    #[test]
    fn scientific_format_spends_the_digit_budget() {
        // The mantissa is padded, so the exponent column lines up.
        assert_eq!(format_scientific(12.5, 9), "1.25000000e1");
        assert_eq!(format_scientific(1.0, 9), "1.00000000e0");
        assert_eq!(format_scientific(0.0, 9), "0.00000000e0");
        assert_eq!(format_scientific(-3.0e-7, 9), "-3.00000000e-7");
        // One leading digit plus eight decimals: nine significant digits.
        assert_eq!(format_scientific(1.2345678901234, 9), "1.23456789e0");
        assert_eq!(format_scientific(6.02214076e23, 9), "6.02214076e23");
        // A tighter budget rounds the mantissa instead.
        assert_eq!(format_scientific(1.2345678901234, 4), "1.235e0");
        assert_eq!(format_scientific(1.2345678901234, 1), "1e0");
        assert_eq!(format_scientific(f64::NAN, 9), "-nan");
        assert_eq!(format_scientific(f64::INFINITY, 9), "inf");
        assert_eq!(format_scientific(f64::NEG_INFINITY, 9), "-inf");
    }

    #[test]
    fn export_encoding_follows_the_file_extension() {
        let values = [PointValue { x: 1.0, y: 2.5 }];
        assert_eq!(
            encode_export(Path::new("/tmp/points.txt"), &values),
            b"1  2.5\n".to_vec()
        );
        assert_eq!(
            encode_export(Path::new("/tmp/points.CSV"), &values),
            b"x,y\n1,2.5\n".to_vec()
        );
        assert_eq!(&encode_export(Path::new("/tmp/points.npy"), &values)[..6], b"\x93NUMPY");
    }

    #[test]
    fn text_and_csv_output_have_the_documented_shape() {
        let values = [
            PointValue { x: 1.0, y: -2.5 },
            PointValue { x: 3.25, y: 4.0 },
        ];
        assert_eq!(format_text(&values), "1  -2.5\n3.25  4\n");
        assert_eq!(format_csv(&values), "x,y\n1,-2.5\n3.25,4\n");
    }

    /// A minimal reader for `.npy` version 1.0, enough to prove the writer's
    /// output is what `numpy.load` will meet: aligned header, the documented
    /// dtype and shape, and the raw payload matching the points.
    #[test]
    fn npy_output_is_a_valid_version_one_file() {
        let values = [
            PointValue { x: 1.5, y: -2.5 },
            PointValue { x: 3.0, y: 4.0 },
        ];
        let bytes = format_npy(&values);

        assert_eq!(&bytes[..6], b"\x93NUMPY");
        assert_eq!(&bytes[6..8], &[1, 0], "format version 1.0");
        let header_len = u16::from_le_bytes([bytes[8], bytes[9]]) as usize;
        let header_end = 10 + header_len;
        assert_eq!((10 + header_len) % 64, 0, "header must be 64-byte aligned");

        let header = std::str::from_utf8(&bytes[10..header_end]).expect("header is ASCII");
        assert!(header.starts_with("{'descr': '<f8',"));
        assert!(header.contains("'fortran_order': False"));
        assert!(header.contains("'shape': (2, 2)"));
        assert!(header.ends_with('\n'));

        let payload = &bytes[header_end..];
        assert_eq!(payload.len(), values.len() * 16);
        for (index, value) in values.iter().enumerate() {
            let base = index * 16;
            let x = f64::from_le_bytes(payload[base..base + 8].try_into().unwrap());
            let y = f64::from_le_bytes(payload[base + 8..base + 16].try_into().unwrap());
            assert_eq!((x, y), (value.x, value.y));
        }
    }

    #[test]
    fn general_format_matches_the_documented_examples() {
        // Every digit of the budget is printed, zeros included, so the decimal
        // points of a column line up.
        assert_eq!(format_general(12.345, 5), "12.345");
        assert_eq!(format_general(12.0, 5), "12.000");
        assert_eq!(format_general(-34532.0, 12), "-34532.0000000");
        assert_eq!(format_general(0.0, 5), "0.0000");
        // Outside 1e-4..1e<digits> the exponent form takes over, upper case.
        assert_eq!(format_general(1.234e24, 5), "1.2340E24");
        assert_eq!(format_general(1e-7, 5), "1.0000E-7");
        assert_eq!(format_general(0.0001, 5), "0.00010000");
        assert_eq!(format_general(1.0 / 3.0, 12), "0.333333333333");
        // A zero digit budget at this magnitude keeps the point but no digits.
        assert_eq!(format_general(12.0, 2), "12.");
        assert_eq!(format_general(f64::NAN, 12), "-nan");
        assert_eq!(format_general(f64::INFINITY, 12), "inf");
    }

    #[test]
    fn number_format_dispatches_between_the_two_styles() {
        assert_eq!(NumberFormat::Scientific.format(12.5, 3), "1.2500e1");
        assert_eq!(NumberFormat::General.format(12.5, 3), "12.500");
        assert_eq!(NumberFormat::default(), NumberFormat::Scientific);
    }

    #[test]
    fn decimal_places_follow_the_picking_error() {
        // One digit beyond the error's leading digit.
        assert_eq!(places_for_error(0.05), 3);
        assert_eq!(places_for_error(0.5), 2);
        assert_eq!(places_for_error(2.0), 1);
        assert_eq!(places_for_error(500.0), 0);
        assert_eq!(places_for_error(2.5e-6), 7);
        // No usable estimate: fall back rather than claim absurd precision.
        assert_eq!(places_for_error(0.0), PLACES_WITHOUT_AN_ESTIMATE);
        assert_eq!(places_for_error(f64::NAN), PLACES_WITHOUT_AN_ESTIMATE);
    }

    #[test]
    fn point_error_is_a_quarter_of_the_neighbouring_pixels() {
        let control = linear_control();
        // 100 px across 10 units: 0.1 per pixel, so the two-pixel sample spans
        // 0.2 and a quarter of that is 0.05.
        let error = calc_point_error(60, 50, &control, false, false);
        assert!((error.x - 0.05).abs() < 1e-9, "x error {}", error.x);
        // 80 px down 100 units: 1.25 per pixel, a quarter of 2.5 is 0.625.
        assert!((error.y - 0.625).abs() < 1e-9, "y error {}", error.y);
    }

    #[test]
    fn a_reading_is_printed_to_one_digit_beyond_its_error() {
        // A 0.05 error leaves three decimals: 12.345 is exact as typed, and a
        // longer reading is rounded to the same place.
        assert_eq!(NumberFormat::General.format(12.345, 3), "12.345");
        assert_eq!(NumberFormat::General.format(12.3456789, 3), "12.346");
        assert_eq!(NumberFormat::Scientific.format(12.3456789, 3), "1.2346e1");
        // Two decimals: 12.34 -> four significant digits, exponent form once
        // the integer part outgrows them.
        assert_eq!(NumberFormat::General.format(1234.5678, 2), "1234.57");
        // Nothing to round at integer precision.
        assert_eq!(NumberFormat::General.format(1234.5678, 0), "1235.");
        assert_eq!(NumberFormat::Scientific.format(1234.5678, 0), "1.235e3");
        // A value below the resolution still prints as itself rather than as 0.
        assert_eq!(NumberFormat::General.format(0.0004, 3), "0.0004");
        // Huge magnitudes keep their exponent, with the digits available.
        // Beyond 15 digits the budget stops: f64 itself has no more.
        assert_eq!(
            NumberFormat::General.format(1.23456789012e24, 3),
            "1.23456789012000E24"
        );
    }

    #[test]
    fn tsv_copy_has_a_header_and_one_line_per_point() {
        let rows = [
            (PointValue { x: 1.0, y: -2.5 }, [3, 3]),
            (PointValue { x: 3.25, y: 4.0 }, [3, 3]),
        ];
        assert_eq!(
            format_tsv(&rows, NumberFormat::General),
            "x\ty\n1.000\t-2.500\n3.250\t4.000\n"
        );
        assert_eq!(
            format_tsv(&rows, NumberFormat::Scientific),
            "x\ty\n1.000e0\t-2.500e0\n3.250e0\t4.000e0\n"
        );
    }

    #[test]
    fn parse_leading_number() {
        assert_eq!(parse_leading_f64("12.5abc"), Some(12.5));
        assert_eq!(parse_leading_f64(" -3"), Some(-3.0));
        assert_eq!(parse_leading_f64(""), None);
        assert_eq!(parse_leading_f64("abc"), None);
        assert_eq!(parse_leading_f64("1e3"), Some(1000.0));
        assert_eq!(parse_leading_f64("1e"), Some(1.0));
    }

    #[test]
    fn scale_resolution() {
        let mut options = LoadOptions::default();
        assert_eq!(options.resolve_scale(100, 50), None);
        options.height = Some(100);
        assert_eq!(options.resolve_scale(100, 50), Some(2.0));
        options.width = Some(50);
        assert_eq!(options.resolve_scale(100, 50), Some(0.5));
        options.scale = Some(0.25);
        assert_eq!(options.resolve_scale(100, 50), Some(0.25));
    }

    #[test]
    fn calibration_requires_every_position_and_every_value() {
        let mut control = ControlPoints::default();
        assert!(!control.is_calibrated());

        for (index, position) in control.image.iter_mut().enumerate() {
            *position = [10 + index as i32, 20 + index as i32];
        }
        // Positions alone are not enough: the axes still have no numbers.
        assert!(!control.is_calibrated());

        control.filled = [true; 4];
        control.values = [0.0, 10.0, 0.0, 5.0];
        assert!(control.is_calibrated());

        control.filled[2] = false;
        assert!(!control.is_calibrated());
        control.filled[2] = true;
        control.image[3] = [-1, -1];
        assert!(!control.is_calibrated());
    }
}
