//! The outlines no building has (`INP-007`): one narrower than a hand
//! between two of its walls, and two buildings drawn in one place. Judged on
//! the walls as drawn, without a roof.

use geo::{Area, ConvexHull, Coord, LineString, MultiPoint, Point, Polygon};

use super::{MOSTLY_COVERED, clip};
use crate::geom::{Point2, signed_area};
use crate::model::{MIN_THICKNESS, MIN_WALL_LENGTH, RoofPart};

/// Walls whose directions are further than this from opposite do not run
/// against each other: the cosine of 10 degrees.
const AGAINST: f64 = 0.984_807_753;

/// The narrowest place of a building under [`MIN_THICKNESS`]: the whole of
/// it, or where two walls run against each other that near along more than
/// that length, with a piece of the building or a gap between them. Its wall
/// (none for the whole) and its width, m. Two neighbours are judged at the
/// far end of the shorter one: any corner is narrow at its point. Walls that
/// run the same way are a jog, however small. A part with a direction marker
/// or imported wall records is not judged, as by `model::crossing_walls`.
pub(crate) fn too_thin(part: &RoofPart) -> Option<(Option<usize>, f64)> {
    let n = part.edges.len();
    let odd = (part.edges.iter()).any(|e| {
        e.direction_rad.is_some()
            || e.source.is_some()
            || !(e.start.x.is_finite() && e.start.y.is_finite())
    });
    if n < 3 || odd {
        return None;
    }
    let pts = part.outline();
    let width = narrowest(&pts);
    if width < MIN_THICKNESS {
        return Some((None, width));
    }
    let walls: Vec<(usize, Point2, Point2)> = (0..n)
        .map(|i| (i, pts[i], pts[(i + 1) % n]))
        .filter(|(_, a, b)| a.distance(*b) >= MIN_WALL_LENGTH)
        .collect();
    let mut found: Option<(Option<usize>, f64)> = None;
    for (k, a) in walls.iter().enumerate() {
        for b in &walls[k + 1..] {
            if let Some(gap) = near(a, b)
                && found.is_none_or(|(_, g)| gap < g)
            {
                found = Some((Some(a.0), gap));
            }
        }
    }
    found
}

/// How near two walls that run against each other come, where that is under
/// [`MIN_THICKNESS`] along more than that length.
fn near(a: &(usize, Point2, Point2), b: &(usize, Point2, Point2)) -> Option<f64> {
    let (la, lb) = (a.1.distance(a.2), b.1.distance(b.2));
    let u = Point2::new((a.2.x - a.1.x) / la, (a.2.y - a.1.y) / la);
    let v = Point2::new((b.2.x - b.1.x) / lb, (b.2.y - b.1.y) / lb);
    if u.x * v.x + u.y * v.y > -AGAINST {
        return None;
    }
    // Wall `b` along and off wall `a`: from `(s0, h0)` to `(s1, h1)`,
    // `s0 > s1` as it runs back.
    let at = |p: Point2| {
        let (x, y) = (p.x - a.1.x, p.y - a.1.y);
        (x * u.x + y * u.y, y * u.x - x * u.y)
    };
    let ((s1, h1), (s0, h0)) = (at(b.1), at(b.2));
    let slope = (h1 - h0) / (s1 - s0);
    let off = |s: f64| h0 + (s - s0) * slope;
    let (mut lo, mut hi) = (s0.max(0.0), s1.min(la));
    if hi - lo <= MIN_THICKNESS {
        return None;
    }
    // Neighbours: the corner they share is no narrow place, its far end is.
    if a.2 == b.1 || a.1 == b.2 {
        let far = off(if a.2 == b.1 { lo } else { hi }).abs();
        return (far < MIN_THICKNESS).then_some(far);
    }
    if slope != 0.0 {
        let ends = [MIN_THICKNESS, -MIN_THICKNESS].map(|h| s0 + (h - h0) / slope);
        lo = lo.max(ends[0].min(ends[1]));
        hi = hi.min(ends[0].max(ends[1]));
    } else if h0.abs() >= MIN_THICKNESS {
        return None;
    }
    let (g, h) = (off(lo), off(hi));
    let least = if g * h <= 0.0 {
        0.0
    } else {
        g.abs().min(h.abs())
    };
    (hi - lo > MIN_THICKNESS).then_some(least)
}

/// The width of the narrowest strip that holds all `pts`.
fn narrowest(pts: &[Point2]) -> f64 {
    let hull = MultiPoint::from(pts.iter().map(|p| Point::new(p.x, p.y)).collect::<Vec<_>>())
        .convex_hull();
    let ring = &hull.exterior().0;
    ring.windows(2)
        .filter_map(|w| {
            let (dx, dy) = (w[1].x - w[0].x, w[1].y - w[0].y);
            let len = dx.hypot(dy);
            (len > 1e-9).then(|| {
                (ring.iter())
                    .map(|c| ((c.x - w[0].x) * dy - (c.y - w[0].y) * dx).abs() / len)
                    .fold(0.0, f64::max)
            })
        })
        .reduce(f64::min)
        .unwrap_or(0.0)
}

/// The share of its plan each of two buildings lies on the other with, the
/// smaller of the two; 0 where it cannot be `least`.
fn both_covered(a: &RoofPart, b: &RoofPart, least: f64) -> f64 {
    let (a, b) = (a.outline(), b.outline());
    let (sa, sb) = (signed_area(&a).abs(), signed_area(&b).abs());
    let big = sa.max(sb);
    if !(big > 0.0 && big.is_finite()) || sa.min(sb) < least * big {
        return 0.0;
    }
    let range = |pts: &[Point2], of: fn(&Point2) -> f64| {
        (pts.iter().map(of)).fold((f64::MAX, f64::MIN), |r, v| (r.0.min(v), r.1.max(v)))
    };
    let shared = |of: fn(&Point2) -> f64| {
        let (r, s) = (range(&a, of), range(&b, of));
        (r.1.min(s.1) - r.0.max(s.0)).max(0.0)
    };
    if shared(|p| p.x) * shared(|p| p.y) < least * big {
        return 0.0;
    }
    let plan = |pts: &[Point2]| {
        let ring = pts.iter().map(|p| Coord { x: p.x, y: p.y }).collect();
        clip::one(Polygon::new(LineString::new(ring), Vec::new()))
    };
    clip::intersection(&plan(&a), &plan(&b)).unsigned_area() / big
}

/// The later one of every two buildings that each cover [`MOSTLY_COVERED`] or
/// more of the other, once, with the largest share, percent.
pub(super) fn near_copies(parts: &[RoofPart]) -> Vec<(usize, f64)> {
    let mut out = Vec::new();
    for (j, b) in parts.iter().enumerate() {
        crate::work::tick(j);
        let most = (parts[..j].iter())
            .map(|a| both_covered(a, b, MOSTLY_COVERED))
            .fold(0.0, f64::max);
        if most >= MOSTLY_COVERED {
            out.push((j, 100.0 * most));
        }
    }
    out
}
