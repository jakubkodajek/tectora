//! Lines in space: stretches of a line.

use crate::roof::Line;

/// The stretch of `l` from `s` to `t` (0 to 1 along it).
pub(crate) fn stretch(l: &Line, s: f64, t: f64) -> Line {
    let at = |k: f64| {
        [
            l.a[0] + (l.b[0] - l.a[0]) * k,
            l.a[1] + (l.b[1] - l.a[1]) * k,
            l.a[2] + (l.b[2] - l.a[2]) * k,
        ]
    };
    Line {
        a: at(s),
        b: at(t),
        ..l.clone()
    }
}
