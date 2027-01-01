//! Position and size of a chimney or roof opening as the editor's object
//! bar shows them: the smallest box around the plan polygon that lines up
//! with its first side. Port of `openingBox` / `reshapeOpening` in the
//! editor's `openings.ts`.
//!
//! This is editor geometry, not roof logic: the corners it writes go to the
//! core unchanged, in the order they had, so a rectangle stays the
//! rectangle DACAD gets and any other convex polygon keeps its shape.

use serde::{Deserialize, Serialize};

use super::round_to;
use crate::geom::Point2;
use crate::model::MIN_OBJECT_SIDE;

/// Sides shorter than this, m, give no direction.
const MIN_SIDE: f64 = 1e-6;

/// Corners laid out at most in one search for a shape that reads as the size
/// asked for: every try for up to 100 corners, fewer for more, so that the
/// corners an untrusted caller sends do not set the work.
const MAX_TRIED_CORNERS: usize = 500_000;

/// The box of an opening: corner `x`, `y` (the box corner with the smallest
/// coordinates along both box axes), `width` along the first side, `depth`
/// across it, and the direction of the first side in degrees.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct OpeningBox {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub depth: f64,
    pub rotation_deg: f64,
}

/// Exact box frame: origin, unit axes and extents along them.
struct Frame {
    origin: Point2,
    u: Point2,
    v: Point2,
    width: f64,
    depth: f64,
    /// Corners in box units, 0..1 along each axis.
    unit: Vec<(f64, f64)>,
    /// The corner its first side, the one along `u`, starts at.
    first: usize,
}

fn frame(corners: &[Point2]) -> Option<Frame> {
    let n = corners.len();
    if n < 3 || !corners.iter().all(|c| c.x.is_finite() && c.y.is_finite()) {
        return None;
    }
    let (first, dx, dy, len) = (0..n).find_map(|i| {
        let (a, b) = (corners[i], corners[(i + 1) % n]);
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let len = dx.hypot(dy);
        (len > MIN_SIDE).then_some((i, dx, dy, len))
    })?;
    let u = Point2::new(dx / len, dy / len);
    let v = Point2::new(-u.y, u.x);
    let o = corners[0];
    let st: Vec<(f64, f64)> = corners
        .iter()
        .map(|c| {
            let (x, y) = (c.x - o.x, c.y - o.y);
            (x * u.x + y * u.y, x * v.x + y * v.y)
        })
        .collect();
    let fold = |f: fn(&(f64, f64)) -> f64| {
        st.iter()
            .map(f)
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), x| {
                (lo.min(x), hi.max(x))
            })
    };
    let (s0, s1) = fold(|p| p.0);
    let (t0, t1) = fold(|p| p.1);
    let (width, depth) = (s1 - s0, t1 - t0);
    if width <= MIN_SIDE || depth <= MIN_SIDE {
        return None;
    }
    Some(Frame {
        origin: Point2::new(o.x + u.x * s0 + v.x * t0, o.y + u.y * s0 + v.y * t0),
        u,
        v,
        width,
        depth,
        unit: st
            .iter()
            .map(|&(s, t)| ((s - s0) / width, (t - t0) / depth))
            .collect(),
        first,
    })
}

/// A rectangle with corners rounded to the millimetre: the means of its
/// opposite sides, `across` turned to the left of `along`, the corner both
/// start from, and where each corner lies along the two (0 or 1).
struct Rect {
    corner: Point2,
    along: Point2,
    across: Point2,
    unit: [(f64, f64); 4],
}

/// The rectangle `corners` were rounded from; `None` for another shape.
/// Rounding moves a corner by up to 0.71 mm, so it leaves a gap of up to
/// 2.83 mm between opposite sides and turns the mean of two by up to 1.41 mm.
fn rectangle(corners: &[Point2]) -> Option<Rect> {
    let &[a, b, c, d] = corners else { return None };
    let mean = |x: f64, y: f64| Point2::new(x / 2.0, y / 2.0);
    let along = mean(b.x - a.x + c.x - d.x, b.y - a.y + c.y - d.y);
    let mut across = mean(d.x - a.x + c.x - b.x, d.y - a.y + c.y - b.y);
    let mut corner = a;
    let mut unit = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
    if along.x * across.y - along.y * across.x < 0.0 {
        // It runs clockwise.
        (corner, across) = (d, Point2::new(-across.x, -across.y));
        unit = [(0.0, 1.0), (1.0, 1.0), (1.0, 0.0), (0.0, 0.0)];
    }
    let gap = (a.x - b.x + c.x - d.x).hypot(a.y - b.y + c.y - d.y);
    let (w, h) = (along.x.hypot(along.y), across.x.hypot(across.y));
    let skew = (along.x * across.x + along.y * across.y).abs();
    (w > MIN_SIDE && h > MIN_SIDE && gap <= 3e-3 && skew <= 1.5e-3 * (w + h)).then_some(Rect {
        corner,
        along,
        across,
        unit,
    })
}

/// Width and depth to the millimetre. Of a rectangle they are the means of
/// its opposite sides, as the editor shows them: the extent across a short
/// first side takes the turn its rounding gives it for size.
fn size(corners: &[Point2], f: &Frame) -> (f64, f64) {
    let (width, depth) = if rectangle(corners).is_some() {
        let side = |i: usize| {
            let (a, b) = (corners[i], corners[(i + 1) % 4]);
            (b.x - a.x).hypot(b.y - a.y)
        };
        ((side(0) + side(2)) / 2.0, (side(1) + side(3)) / 2.0)
    } else {
        (f.width, f.depth)
    };
    (round_to(width, 3), round_to(depth, 3))
}

/// The box of a chimney or roof opening; `None` for fewer than 3 corners,
/// non-finite corners or a polygon with no area across its first side.
pub fn opening_box(corners: &[Point2]) -> Option<OpeningBox> {
    let f = frame(corners)?;
    let (width, depth) = size(corners, &f);
    Some(OpeningBox {
        x: round_to(f.origin.x, 3),
        y: round_to(f.origin.y, 3),
        width,
        depth,
        rotation_deg: round_to(f.u.y.atan2(f.u.x).to_degrees(), 4),
    })
}

/// The corners moved, stretched and turned so that their box becomes `to`.
/// Each corner keeps its place inside the box, so a rectangle stays a
/// rectangle and the corner order is kept. Values of `to` equal to the
/// current box keep the exact current frame, so changing only the width
/// does not turn or shift the opening by rounding.
///
/// The corners written read back as the size of `to` (`INP-007`), always for
/// a rectangle: corners merely rounded read up to 1.4 mm off, and the next
/// turn would take that for the size, so that it walked away.
pub fn reshape_opening(corners: &[Point2], to: &OpeningBox) -> Result<Vec<Point2>, String> {
    let f = frame(corners).ok_or("the opening has no area to resize")?;
    let ok = |v: f64| v.is_finite() && v.abs() < crate::model::MAX_COORD;
    if !(ok(to.x) && ok(to.y) && ok(to.rotation_deg)) {
        return Err("x, y and rotation must be finite numbers in range".into());
    }
    let was = opening_box(corners).expect("frame exists");
    let same = |a: f64, b: f64| (a - b).abs() < 1e-9;
    // A smaller one an older job holds can still be moved, turned and made
    // larger (`INP-007`).
    let least = |to: f64, was: f64| to >= MIN_OBJECT_SIDE || (to >= 0.01 && to >= was - 1e-9);
    if !(to.width.is_finite()
        && to.depth.is_finite()
        && least(to.width, was.width)
        && least(to.depth, was.depth))
    {
        return Err(format!(
            "width and depth must be at least {MIN_OBJECT_SIDE} m (a shorter side an object has already may stay, if it is at least 0.01 m)"
        ));
    }
    if to.width > 100.0 || to.depth > 100.0 {
        return Err("width and depth must be at most 100 m".into());
    }
    let turned = !same(to.rotation_deg, was.rotation_deg);
    let resized = !(same(to.width, was.width) && same(to.depth, was.depth));
    let rect = rectangle(corners);
    let (mut u, mut v) = (f.u, f.v);
    if turned {
        let (sin, cos) = to.rotation_deg.to_radians().sin_cos();
        (u, v) = (Point2::new(cos, sin), Point2::new(-sin, cos));
    }
    // A rectangle turns about its stored corner and as an exact one, or the
    // rounding of every turn would add to the next.
    let (from, unit) = match &rect {
        Some(r) if turned => (r.corner, r.unit.to_vec()),
        _ => (f.origin, f.unit),
    };
    let origin = Point2::new(
        if same(to.x, was.x) { from.x } else { to.x },
        if same(to.y, was.y) { from.y } else { to.y },
    );
    let place = |u: Point2, v: Point2, width: f64, depth: f64| -> Vec<Point2> {
        unit.iter()
            .map(|&(a, b)| {
                let (s, t) = (a * width, b * depth);
                Point2::new(
                    round_to(origin.x + u.x * s + v.x * t, 3),
                    round_to(origin.y + u.y * s + v.y * t, 3),
                )
            })
            .collect()
    };
    let kept = |to: f64, was: f64, exact: f64| match same(to, was) {
        true if turned => was,
        true => exact,
        false => to,
    };
    let width = kept(to.width, was.width, f.width);
    let depth = kept(to.depth, was.depth, f.depth);
    let plain = place(u, v, width, depth);
    let wanted = (round_to(to.width, 3), round_to(to.depth, 3));
    let reads = |c: &[Point2]| frame(c).is_some_and(|f| size(c, &f) == wanted);
    if !(turned || resized) || reads(&plain) {
        return Ok(plain);
    }
    if let Some(r) = rect {
        if !turned {
            // The first side alone gives the direction of a slot badly.
            u = direction(&r);
            v = Point2::new(-u.y, u.x);
        }
        let along = side_of_length(u, wanted.0);
        let across = side_of_length(v, wanted.1);
        let o = Point2::new(round_to(origin.x, 3), round_to(origin.y, 3));
        return Ok(r
            .unit
            .iter()
            .map(|&(a, b)| {
                Point2::new(
                    round_to(o.x + a * along.x + b * across.x, 3),
                    round_to(o.y + a * along.y + b * across.y, 3),
                )
            })
            .collect());
    }
    // Another shape: the one nearest to it whose rounded corners read as the
    // size asked for, tried in quarters of a millimetre up to 2 mm larger or
    // smaller, and turned so that its width swings by up to 4 mm. The box is
    // read along the first side as it is rounded, so the other corners are
    // laid along that: across a short side they would swing out of the size.
    let (i, j) = (f.first, (f.first + 1) % unit.len());
    let mut tries: Vec<(i32, i32, i32)> = (-8..=8)
        .flat_map(|a| (-8..=8).flat_map(move |b| (-8..=8).map(move |c| (a, b, c))))
        .collect();
    tries.sort_by_key(|&(a, b, c)| a * a + b * b + 4 * c * c);
    Ok(tries
        .into_iter()
        .take(MAX_TRIED_CORNERS / unit.len())
        .filter_map(|(a, b, c)| {
            let (sin, cos) = (f64::from(c) * 5e-4 / width).sin_cos();
            let u = Point2::new(u.x * cos + v.x * sin, u.y * cos + v.y * sin);
            let v = Point2::new(-u.y, u.x);
            let (w, d) = (width + f64::from(a) * 2.5e-4, depth + f64::from(b) * 2.5e-4);
            let at = |k: usize, o: Point2, u: Point2, v: Point2, from: (f64, f64)| {
                let (s, t) = ((unit[k].0 - from.0) * w, (unit[k].1 - from.1) * d);
                Point2::new(
                    round_to(o.x + u.x * s + v.x * t, 3),
                    round_to(o.y + u.y * s + v.y * t, 3),
                )
            };
            let start = at(i, origin, u, v, (0.0, 0.0));
            let end = at(j, origin, u, v, (0.0, 0.0));
            let len = (end.x - start.x).hypot(end.y - start.y);
            if len <= MIN_SIDE {
                return None;
            }
            let u = Point2::new((end.x - start.x) / len, (end.y - start.y) / len);
            let v = Point2::new(-u.y, u.x);
            Some(
                (0..unit.len())
                    .map(|k| match k {
                        _ if k == i => start,
                        _ if k == j => end,
                        _ => at(k, start, u, v, unit[i]),
                    })
                    .collect::<Vec<_>>(),
            )
        })
        .find(|c| reads(c))
        .unwrap_or(plain))
}

/// The direction of a rectangle's width, from both its sides.
fn direction(r: &Rect) -> Point2 {
    let (x, y) = (r.along.x + r.across.y, r.along.y - r.across.x);
    let len = x.hypot(y);
    Point2::new(x / len, y / len)
}

/// The side in whole millimetres nearest to `length` along `u` whose own
/// length rounds to `length`. There always is one, up to 1.2 mm from it: in
/// a row of the millimetre grid the lengths grow by at most 1 mm from point
/// to point, so each row nearer than `length` has one, the nearest row too.
fn side_of_length(u: Point2, length: f64) -> Point2 {
    let mm = (length * 1e3).round();
    let (x, y) = (u.x * mm, u.y * mm);
    let off = |p: &(f64, f64)| (p.0 - x).hypot(p.1 - y);
    let (px, py) = (-2..=2)
        .flat_map(|i| (-2..=2).map(move |j| (x.round() + f64::from(i), y.round() + f64::from(j))))
        .filter(|p| p.0.hypot(p.1).round() == mm)
        .min_by(|a, b| off(a).total_cmp(&off(b)))
        .unwrap_or((x.round(), y.round()));
    Point2::new(px / 1e3, py / 1e3)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit::probe::chimney_from_rect;

    fn p(x: f64, y: f64) -> Point2 {
        Point2::new(x, y)
    }

    #[test]
    fn reads_a_rotated_rectangle_at_any_angle() {
        // Corners rounded to mm used to fail the rectangle test at most
        // angles, which left the chimney without size fields.
        for deg in 0..360 {
            let c = chimney_from_rect(3.217, 1.433, 0.62, 0.45, deg as f64, 8.0);
            let b = opening_box(&c.corners).expect("box");
            assert!(
                (b.width - 0.62).abs() < 2e-3 && (b.depth - 0.45).abs() < 2e-3,
                "{deg}: {b:?}"
            );
            let r = (b.rotation_deg - deg as f64).rem_euclid(360.0);
            assert!(!(0.2..=359.8).contains(&r), "{deg}: {b:?}");
            assert!(
                (b.x - 3.217).abs() < 2e-3 && (b.y - 1.433).abs() < 2e-3,
                "{deg}: {b:?}"
            );
        }
    }

    #[test]
    fn resizes_a_clockwise_rectangle_and_keeps_its_corner_order() {
        // A mirrored chimney runs clockwise.
        let cw = vec![p(0.0, 0.0), p(0.0, 0.5), p(0.8, 0.5), p(0.8, 0.0)];
        let b = opening_box(&cw).unwrap();
        assert_eq!((b.width, b.depth), (0.5, 0.8));
        let out = reshape_opening(&cw, &OpeningBox { width: 1.0, ..b }).unwrap();
        assert_eq!(
            out,
            vec![p(0.0, 0.0), p(0.0, 1.0), p(0.8, 1.0), p(0.8, 0.0)]
        );
    }

    #[test]
    fn stretches_any_polygon_in_its_box() {
        let hex = vec![
            p(0.0, 0.0),
            p(1.0, 0.0),
            p(1.5, 0.5),
            p(1.0, 1.0),
            p(0.0, 1.0),
            p(-0.5, 0.5),
        ];
        let b = opening_box(&hex).unwrap();
        assert_eq!((b.x, b.y, b.width, b.depth), (-0.5, 0.0, 2.0, 1.0));
        let out = reshape_opening(
            &hex,
            &OpeningBox {
                depth: 2.0,
                x: 0.5,
                ..b
            },
        )
        .unwrap();
        assert_eq!(
            out,
            vec![
                p(1.0, 0.0),
                p(2.0, 0.0),
                p(2.5, 1.0),
                p(2.0, 2.0),
                p(1.0, 2.0),
                p(0.5, 1.0)
            ]
        );
    }

    #[test]
    fn an_unchanged_box_gives_the_same_corners_and_width_alone_does_not_turn() {
        let c = chimney_from_rect(4.0, 1.0, 0.6, 0.6, 20.0, 6.0).corners;
        let b = opening_box(&c).unwrap();
        assert_eq!(reshape_opening(&c, &b).unwrap(), c);
        let wide = reshape_opening(&c, &OpeningBox { width: 1.2, ..b }).unwrap();
        let nb = opening_box(&wide).unwrap();
        assert!(
            (nb.rotation_deg - b.rotation_deg).abs() < 0.1 && (nb.depth - b.depth).abs() < 2e-3
        );
        assert!((nb.width - 1.2).abs() < 2e-3);
        assert_eq!(wide[0], c[0]);
    }

    #[test]
    fn a_turn_of_more_corners_than_an_object_may_have_is_one_pass() {
        let n = MAX_TRIED_CORNERS + 1;
        let c: Vec<Point2> = (0..n)
            .map(|i| {
                let (sin, cos) = (i as f64 / n as f64 * std::f64::consts::TAU).sin_cos();
                p(1000.0 + 40.0 * cos, 40.0 * sin)
            })
            .collect();
        let b = opening_box(&c).unwrap();
        let to = OpeningBox {
            rotation_deg: 12.3,
            ..b
        };
        assert_eq!(reshape_opening(&c, &to).unwrap().len(), n);
    }

    #[test]
    fn refuses_bad_sizes_and_degenerate_polygons() {
        let c = chimney_from_rect(0.0, 0.0, 1.0, 1.0, 0.0, 0.0).corners;
        let b = opening_box(&c).unwrap();
        for bad in [0.0, -1.0, f64::NAN, 1e6] {
            assert!(reshape_opening(&c, &OpeningBox { width: bad, ..b }).is_err());
        }
        assert!(
            reshape_opening(
                &c,
                &OpeningBox {
                    x: f64::INFINITY,
                    ..b
                }
            )
            .is_err()
        );
        assert!(opening_box(&[p(0.0, 0.0), p(1.0, 0.0), p(2.0, 0.0)]).is_none());
        assert!(opening_box(&[p(0.0, 0.0), p(1.0, 0.0)]).is_none());
    }
}
