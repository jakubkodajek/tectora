//! How DACAD's core compares two directions, in single precision and with
//! its tolerances: what [`super::same_way`] is held to. A copy of the
//! port's `dcore::num` that needs no port.

pub(super) type V3 = [f32; 3];

const ZERO3: V3 = [0.0; 3];

/// The tolerance set (DACAD.INI may override; the defaults are used).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Tol {
    /// POLYG_EPS: polygon closing (0.02).
    polyg: f32,
    /// VALUE_EPS: general value comparisons (0.01).
    value: f32,
    /// ANGLE_EPS: angle comparisons in radians (0.5 degrees).
    angle: f32,
    /// POINT_EPS: point matching while closing polygons (0.02); the closing
    /// retries change it.
    point: f32,
    /// INTSCT_EPS: intersection tests (0.05).
    intsct: f32,
}

impl Default for Tol {
    fn default() -> Self {
        Tol {
            polyg: f32::from_bits(0x3ca3_d70a),
            value: f32::from_bits(0x3c23_d70a),
            angle: f32::from_bits(0x3c0e_fa35),
            point: f32::from_bits(0x3ca3_d70a),
            intsct: f32::from_bits(0x3d4c_cccd),
        }
    }
}

#[inline]
fn d(a: f32, b: f32) -> f64 {
    (f64::from(a) - f64::from(b)).abs()
}

/// `|a-b| < t`.
#[inline]
fn eq(a: f32, b: f32, t: f32) -> bool {
    f64::from(t) > d(a, b)
}

/// `|a| < t`.
#[inline]
fn zero(a: f32, t: f32) -> bool {
    f64::from(t) > f64::from(a).abs()
}

/// `sqrt((x*x + y*y) + z*z)`, left unrounded on the x87 stack.
#[inline]
fn len(v: V3) -> f64 {
    let (x, y, z) = (f64::from(v[0]), f64::from(v[1]), f64::from(v[2]));
    ((x * x + y * y) + z * z).sqrt()
}

/// The normalised vector: `L = f32(len)`, zero vector when `zero(L, value)`.
#[inline]
fn norm(v: V3, t: &Tol) -> V3 {
    let l = len(v) as f32;
    if zero(l, t.value) {
        return ZERO3;
    }
    let l = f64::from(l);
    [
        (f64::from(v[0]) / l) as f32,
        (f64::from(v[1]) / l) as f32,
        (f64::from(v[2]) / l) as f32,
    ]
}

/// Parallel test of two directions: 1 same, -1 opposite, 0 neither
/// (normalised components within VALUE_EPS).
pub(super) fn par(a: V3, b: V3, t: &Tol) -> i32 {
    let na = norm(a, t);
    let nb = norm(b, t);
    if eq(na[0], nb[0], t.value) && eq(na[1], nb[1], t.value) && eq(na[2], nb[2], t.value) {
        return 1;
    }
    if eq(-na[0], nb[0], t.value) && eq(-na[1], nb[1], t.value) && eq(-na[2], nb[2], t.value) {
        return -1;
    }
    0
}
