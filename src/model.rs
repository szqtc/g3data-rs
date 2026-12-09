//! Core data model of g3data, ported from the original C implementation
//! (`points.c`, `sort.c`, `main.h`).
//!
//! Two reference points on each axis define an affine transform from
//! document coordinates to axis values, with optional logarithmic scaling.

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
/// `image` holds coordinates relative to the first raster of the document;
/// `values` holds the corresponding graph values typed in by the user.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ControlPoints {
    pub image: [Option<[f64; 2]>; 4],
    pub values: [f64; 4],
    /// Whether each control point currently has a parsed axis value.
    pub filled: [bool; 4],
}

impl Default for ControlPoints {
    fn default() -> Self {
        Self {
            image: [None; 4],
            values: [0.0; 4],
            filled: [false; 4],
        }
    }
}

impl ControlPoints {
    pub fn is_set(&self, index: usize) -> bool {
        self.image[index].is_some()
    }

    pub fn any_set(&self) -> bool {
        (0..4).any(|i| self.is_set(i))
    }

    pub fn all_values_filled(&self) -> bool {
        self.filled.iter().all(|f| *f)
    }

    pub fn is_calibrated(&self, x_log: bool, y_log: bool) -> bool {
        let [Some(x0), Some(x1), Some(y0), Some(y1)] = self.image else {
            return false;
        };
        let x = [x1[0] - x0[0], x1[1] - x0[1]];
        let y = [y1[0] - y0[0], y1[1] - y0[1]];
        let determinant = cross(x, y);
        self.all_values_filled()
            && self.values.iter().enumerate().all(|(index, value)| {
                value.is_finite() && (!(if index < 2 { x_log } else { y_log }) || *value > 0.0)
            })
            && self.values[0] != self.values[1]
            && self.values[2] != self.values[3]
            && determinant.abs() > 1e-8 * x[0].hypot(x[1]) * y[0].hypot(y[1])
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

fn cross(a: [f64; 2], b: [f64; 2]) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}

/// The calibrated axes, in the form both the forward transform and its error
/// estimate need: the two axis vectors in image space, the determinant of the
/// pair, and the control values in the space they are interpolated in (`log10`
/// for a logarithmic axis, matching the `log10` labels in the UI).
///
/// A point `p` is expressed as `alpha` along the x axis and `beta` along the y
/// axis — the affine (possibly skewed) projection the original g3data computes
/// with its `alpha`/`beta` formulas.
struct Calibration {
    x0: [f64; 2],
    y0: [f64; 2],
    x: [f64; 2],
    y: [f64; 2],
    determinant: f64,
    values: [f64; 4],
}

impl Calibration {
    fn new(control: &ControlPoints, x_log: bool, y_log: bool) -> Option<Self> {
        let [Some(x0), Some(x1), Some(y0), Some(y1)] = control.image else {
            return None;
        };
        let coords = &control.values;
        Some(Self {
            x0,
            y0,
            x: [x1[0] - x0[0], x1[1] - x0[1]],
            y: [y1[0] - y0[0], y1[1] - y0[1]],
            determinant: cross(
                [x1[0] - x0[0], x1[1] - x0[1]],
                [y1[0] - y0[0], y1[1] - y0[1]],
            ),
            values: [
                if x_log { coords[0].log10() } else { coords[0] },
                if x_log { coords[1].log10() } else { coords[1] },
                if y_log { coords[2].log10() } else { coords[2] },
                if y_log { coords[3].log10() } else { coords[3] },
            ],
        })
    }

    /// Where the point sits along the x axis, 0 at the first control point and 1
    /// at the second.
    fn alpha(&self, p: [f64; 2]) -> f64 {
        cross([p[0] - self.x0[0], p[1] - self.x0[1]], self.y) / self.determinant
    }

    /// Where the point sits along the y axis, 0 at the first control point and 1
    /// at the second.
    fn beta(&self, p: [f64; 2]) -> f64 {
        cross(self.x, [p[0] - self.y0[0], p[1] - self.y0[1]]) / self.determinant
    }
}

/// Convert a point from document coordinates using the two calibrated axes.
pub fn calc_point_value(
    x_pos: f64,
    y_pos: f64,
    control: &ControlPoints,
    x_log: bool,
    y_log: bool,
) -> PointValue {
    let Some(calibration) = Calibration::new(control, x_log, y_log) else {
        return PointValue {
            x: f64::NAN,
            y: f64::NAN,
        };
    };
    let values = &calibration.values;

    // The base cancels between this transform and the inverse below
    // (v = v1 * (v2/v1)^t), so the digitized values are the same as the original
    // C implementation's log()/exp() pair.
    let map_x = |alpha: f64| -> f64 {
        let value = alpha * (values[1] - values[0]) + values[0];
        if x_log {
            10f64.powf(value)
        } else {
            value
        }
    };
    let map_y = |beta: f64| -> f64 {
        let value = beta * (values[3] - values[2]) + values[2];
        if y_log {
            10f64.powf(value)
        } else {
            value
        }
    };

    PointValue {
        x: map_x(calibration.alpha([x_pos, y_pos])),
        y: map_y(calibration.beta([x_pos, y_pos])),
    }
}

/// The picking error of a digitized point, in value units.
///
/// A click is good to about half a pixel, so the error is half a pixel times the
/// gradient of the value field: `0.5 * |dV/dpixel|`. On an upright axis that is
/// the same number the original g3data produced — it sampled one pixel either
/// side of the click, on the diagonal, and divided the difference by four, which
/// is half a pixel of value there.
///
/// The two formulations part ways as soon as an axis is skewed: the original's
/// diagonal walk mixes both axes, so a y axis tilted one way inflates the x
/// error (by up to 41 % at 45°) and a tilt the other way collapses it (exactly
/// 0 at 45°, which would then be read as "infinite precision" and print eight
/// decimals). The gradient keeps the estimate honest for any axis orientation,
/// and on a logarithmic axis it stays a fraction of the reading, as it should.
pub fn calc_point_error(
    x_pos: f64,
    y_pos: f64,
    control: &ControlPoints,
    x_log: bool,
    y_log: bool,
) -> PointValue {
    let Some(calibration) = Calibration::new(control, x_log, y_log) else {
        return PointValue {
            x: f64::NAN,
            y: f64::NAN,
        };
    };
    let values = &calibration.values;
    let (x, y) = (calibration.x, calibration.y);
    let determinant = calibration.determinant;

    // alpha and beta at the click, and their gradients in image space:
    // alpha = cross(p - x0, y)/det, so d(alpha)/d(px) = y[1]/det and
    // d(alpha)/d(py) = -y[0]/det (similarly for beta, with x).
    let alpha = calibration.alpha([x_pos, y_pos]);
    let beta = calibration.beta([x_pos, y_pos]);
    let d_alpha = [y[1] / determinant, -y[0] / determinant];
    let d_beta = [-x[1] / determinant, x[0] / determinant];

    let slope_x = values[1] - values[0];
    let slope_y = values[3] - values[2];

    // A logarithmic axis maps the interpolated exponent through 10^(), which
    // scales its gradient by ln(10) * value.
    let scale_x = if x_log {
        std::f64::consts::LN_10 * 10f64.powf(alpha * slope_x + values[0])
    } else {
        1.0
    };
    let scale_y = if y_log {
        std::f64::consts::LN_10 * 10f64.powf(beta * slope_y + values[2])
    } else {
        1.0
    };

    let gradient_x = scale_x * slope_x;
    let gradient_y = scale_y * slope_y;

    PointValue {
        x: 0.5 * (gradient_x * d_alpha[0]).hypot(gradient_x * d_alpha[1]),
        y: 0.5 * (gradient_y * d_beta[0]).hypot(gradient_y * d_beta[1]),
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
        return if value.is_sign_negative() {
            "-inf"
        } else {
            "inf"
        }
        .to_string();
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
        return if value.is_sign_negative() {
            "-inf"
        } else {
            "inf"
        }
        .to_string();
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
        return if value.is_sign_negative() {
            "-inf"
        } else {
            "inf"
        }
        .to_string();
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

/// Parse a complete, finite axis value.
pub fn parse_axis_value(text: &str) -> Option<f64> {
    text.trim()
        .parse::<f64>()
        .ok()
        .filter(|value| value.is_finite())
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
            image: [
                Some([10.0, 90.0]),
                Some([110.0, 90.0]),
                Some([10.0, 90.0]),
                Some([10.0, 10.0]),
            ],
            values: [0.0, 10.0, 0.0, 100.0],
            filled: [true; 4],
        }
    }

    #[test]
    fn linear_transform_maps_axis_points() {
        let control = linear_control();
        let left = calc_point_value(10.0, 90.0, &control, false, false);
        assert!((left.x - 0.0).abs() < 1e-9);
        assert!((left.y - 0.0).abs() < 1e-9);

        let right = calc_point_value(110.0, 90.0, &control, false, false);
        assert!((right.x - 10.0).abs() < 1e-9);

        let top = calc_point_value(10.0, 10.0, &control, false, false);
        assert!((top.y - 100.0).abs() < 1e-9);
    }

    #[test]
    fn linear_transform_midpoint() {
        let control = linear_control();
        let mid = calc_point_value(60.0, 50.0, &control, false, false);
        assert!((mid.x - 5.0).abs() < 1e-9);
        assert!((mid.y - 50.0).abs() < 1e-9);
    }

    #[test]
    fn logarithmic_transform_maps_decades() {
        let control = ControlPoints {
            image: [
                Some([0.0, 0.0]),
                Some([100.0, 0.0]),
                Some([0.0, 0.0]),
                Some([0.0, 100.0]),
            ],
            values: [1.0, 100.0, 1.0, 1000.0],
            filled: [true; 4],
        };
        let point = calc_point_value(50.0, 50.0, &control, true, true);
        assert!((point.x - 10.0).abs() < 1e-6);
        assert!((point.y - 31.6227766016838).abs() < 1e-6);
        // A quarter of the way along a 1..100 decade is 10^0.5, not 25.75.
        // This also guards the log10/powf pair against the old ln/exp values.
        let quarter = calc_point_value(25.0, 50.0, &control, true, true);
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
        assert_eq!(
            points.iter().map(|p| p.x).collect::<Vec<_>>(),
            vec![1.0, 2.0, 3.0]
        );
        order_points(&mut points, PointOrdering::ByY);
        assert_eq!(
            points.iter().map(|p| p.y).collect::<Vec<_>>(),
            vec![1.0, 3.0, 5.0]
        );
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
        assert_eq!(
            rows.iter().map(|row| row.0).collect::<Vec<_>>(),
            vec![1, 2, 0]
        );

        order_by(&mut rows, PointOrdering::ByY, |row| &row.1);
        assert_eq!(
            rows.iter().map(|row| row.0).collect::<Vec<_>>(),
            vec![0, 2, 1]
        );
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
        assert_eq!(
            &encode_export(Path::new("/tmp/points.npy"), &values)[..6],
            b"\x93NUMPY"
        );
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
    fn point_error_is_half_a_pixel_of_the_value_gradient() {
        let control = linear_control();
        // 100 px across 10 units: the gradient is 0.1 per pixel, and half a
        // pixel of it is 0.05 — the same number the original's two-pixel sample
        // produced on an upright axis.
        let error = calc_point_error(60.0, 50.0, &control, false, false);
        assert!((error.x - 0.05).abs() < 1e-9, "x error {}", error.x);
        // 80 px down 100 units: 1.25 per pixel, half of it is 0.625.
        assert!((error.y - 0.625).abs() < 1e-9, "y error {}", error.y);
    }

    #[test]
    fn a_skewed_axis_keeps_the_error_honest() {
        // The y axis leans 45 degrees: its direction is (-1, -1)/sqrt(2), so
        // moving one pixel right *and* one pixel down leaves `alpha` unchanged.
        // The original's diagonal sample therefore reported an error of exactly
        // 0 here — "infinitely precise" — and the table would have printed eight
        // decimals. The gradient still says half a pixel along a diagonal, which
        // is sqrt(2) times the upright case.
        let mut control = linear_control();
        let step = 80.0 / 2f64.sqrt();
        control.image[3] = Some([
            control.image[2].unwrap()[0] - step,
            control.image[2].unwrap()[1] - step,
        ]);
        let error = calc_point_error(60.0, 50.0, &control, false, false);
        let expected = 0.5 * (10.0 / 100.0) * std::f64::consts::SQRT_2;
        assert!(
            (error.x - expected).abs() < 1e-9,
            "x error {} (expected {expected})",
            error.x
        );
        assert!(error.x > 0.0, "a skewed axis must not report zero error");
    }

    #[test]
    fn a_logarithmic_axis_scales_the_error_with_the_reading() {
        // A decade per 50 px: at 100 the gradient is ln(10) * 100 / 50 per pixel.
        let mut control = linear_control();
        control.values = [1.0, 1000.0, 1.0, 1000.0];
        let error = calc_point_error(60.0, 50.0, &control, true, true);
        let value = calc_point_value(60.0, 50.0, &control, true, true);
        let expected = 0.5 * std::f64::consts::LN_10 * value.x * (3.0 / 100.0);
        assert!(
            (error.x - expected).abs() < 1e-6 * expected,
            "x error {} (expected {expected})",
            error.x
        );
        // And the y axis: 80 px per three decades.
        let expected_y = 0.5 * std::f64::consts::LN_10 * value.y * (3.0 / 80.0);
        assert!(
            (error.y - expected_y).abs() < 1e-6 * expected_y,
            "y error {} (expected {expected_y})",
            error.y
        );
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
    fn axis_values_require_a_complete_finite_number() {
        assert_eq!(parse_axis_value("12.5abc"), None);
        assert_eq!(parse_axis_value(" -3"), Some(-3.0));
        assert_eq!(parse_axis_value(""), None);
        assert_eq!(parse_axis_value("abc"), None);
        assert_eq!(parse_axis_value("1e3"), Some(1000.0));
        assert_eq!(parse_axis_value("1e"), None);
        assert_eq!(parse_axis_value("1e999"), None);
        assert_eq!(parse_axis_value("NaN"), None);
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
    fn rotated_axes_map_the_center_and_parallel_axes_are_rejected() {
        let mut control = ControlPoints {
            image: [
                Some([0.0, 100.0]),
                Some([0.0, 0.0]),
                Some([0.0, 100.0]),
                Some([100.0, 100.0]),
            ],
            values: [0.0, 10.0, 0.0, 20.0],
            filled: [true; 4],
        };
        assert!(control.is_calibrated(false, false));
        assert_eq!(
            calc_point_value(50.0, 50.0, &control, false, false),
            PointValue { x: 5.0, y: 10.0 },
        );
        assert!(!control.is_calibrated(true, false));
        control.image[3] = control.image[1];
        assert!(!control.is_calibrated(false, false));
    }

    #[test]
    fn calibration_requires_every_position_and_every_value() {
        let mut control = ControlPoints::default();
        assert!(!control.is_calibrated(false, false));

        control.image = [
            Some([0.0, 0.0]),
            Some([0.0, 100.0]),
            Some([0.0, 0.0]),
            Some([100.0, 0.0]),
        ];
        // Positions alone are not enough: the axes still have no numbers.
        assert!(!control.is_calibrated(false, false));

        control.filled = [true; 4];
        control.values = [0.0, 10.0, 0.0, 5.0];
        assert!(control.is_calibrated(false, false));

        control.filled[2] = false;
        assert!(!control.is_calibrated(false, false));
        control.filled[2] = true;
        control.image[3] = None;
        assert!(!control.is_calibrated(false, false));
    }
}
