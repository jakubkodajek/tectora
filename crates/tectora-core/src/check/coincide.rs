//! The outlines no building has (`INP-007`): one narrower than a hand
//! between two of its walls, and two buildings drawn in one place. Judged on
//! the walls as drawn, without a roof.

use geo::{Area, ConvexHull, Coord, LineString, MultiPoint, Point, Polygon};

use super::{MOSTLY_COVERED, clip};
use crate::geom::{Point2, signed_area};
use crate::model::{MIN_THICKNESS, MIN_WALL_LENGTH, RoofPart, taken_outline};

/// Walls whose directions are further than this from opposite do not run
/// against each other: the cosine of 10 degrees.
const AGAINST: f64 = 0.984_807_753;

/// What the arithmetic leaves on a width of a turned building anywhere in
/// the range of coordinates, m, and far more: [`MIN_THICKNESS`] is enough in
/// every pose.
pub(crate) const WIDTH_NOISE: f64 = 1e-6;

/// The narrowest place of a building under [`MIN_THICKNESS`]: the whole of
/// it, or where two walls run against each other that near along more than
/// that length, with a piece of the building or a gap between them. Its wall
/// (none for the whole) and its width, m. Two neighbours are judged at the
/// far end of the shorter one: any corner is narrow at its point. Walls that
/// run the same way are a jog, however small. Judged on the outline the
/// calculation takes, so a direction change is no wall, and pieces of one
/// straight wall are one. A width counts, and a length does not, up to
/// `slack` beyond the limit: [`WIDTH_NOISE`], or what rounding moved corners
/// may take off it.
pub(crate) fn too_thin(part: &RoofPart, slack: f64) -> Option<(Option<usize>, f64)> {
    let n = part.edges.len();
    if n < 3
        || !part
            .edges
            .iter()
            .all(|e| e.start.x.is_finite() && e.start.y.is_finite())
    {
        return None;
    }
    let width = narrowest(&taken_outline(part));
    if width < MIN_THICKNESS - slack {
        return Some((None, width));
    }
    let walls = straight_walls(part);
    let mut found: Option<(Option<usize>, f64)> = None;
    for (k, a) in walls.iter().enumerate() {
        for b in &walls[k + 1..] {
            if let Some(gap) = near(a, b, slack)
                && found.is_none_or(|(_, g)| gap < g)
            {
                found = Some((Some(a.edge), gap));
            }
        }
    }
    found
}

/// A straight wall of an outline and the first edge it is of.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Side {
    pub edge: usize,
    pub a: Point2,
    pub b: Point2,
}

/// A corner this near the line of its neighbours is none, m: corners are
/// rounded to millimetres.
const IN_LINE: f64 = 1e-3;

/// The walls of `part` as the calculation takes its outline (a direction
/// change is no wall), those of no length left out and those that go on in
/// one line as one.
pub(crate) fn straight_walls(part: &RoofPart) -> Vec<Side> {
    let pts = taken_outline(part);
    let n = pts.len();
    let mut walls: Vec<Side> = (0..n)
        .map(|i| Side {
            edge: i,
            a: pts[i],
            b: pts[(i + 1) % n],
        })
        .filter(|w| w.a.distance(w.b) >= MIN_WALL_LENGTH)
        .collect();
    // Whether the corners `mid` between `a` and `b` lie on that line.
    let straight = |a: Point2, mid: &[Side], b: Point2| {
        let len = a.distance(b);
        len >= MIN_WALL_LENGTH
            && mid.iter().all(|w| {
                let (x, y) = (w.a.x - a.x, w.a.y - a.y);
                let (u, v) = ((b.x - a.x) / len, (b.y - a.y) / len);
                (x * v - y * u).abs() <= IN_LINE && (0.0..=len).contains(&(x * u + y * v))
            })
    };
    // From a corner that is one, or a wall would be cut where the list ends.
    let m = walls.len();
    let corner = (0..m).find(|&i| {
        let before = walls[(i + m - 1) % m];
        before.b != walls[i].a || !straight(before.a, &walls[i..=i], walls[i].b)
    });
    walls.rotate_left(corner.unwrap_or(0));
    let mut out: Vec<Side> = Vec::with_capacity(m);
    let mut from = 0;
    for k in 0..m {
        if k > from
            && walls[k - 1].b == walls[k].a
            && straight(walls[from].a, &walls[from + 1..=k], walls[k].b)
            && let Some(last) = out.last_mut()
        {
            last.b = walls[k].b;
        } else {
            from = k;
            out.push(walls[k]);
        }
    }
    out
}

/// How near two walls that run against each other come, where that is under
/// [`MIN_THICKNESS`] along more than that length, by `slack` ([`too_thin`]).
fn near(a: &Side, b: &Side, slack: f64) -> Option<f64> {
    let (narrow, long) = (MIN_THICKNESS - slack, MIN_THICKNESS + slack);
    let (a, b) = ((a.edge, a.a, a.b), (b.edge, b.a, b.b));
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
    if hi - lo <= long {
        return None;
    }
    // Neighbours: the corner they share is no narrow place, its far end is.
    if a.2 == b.1 || a.1 == b.2 {
        let far = off(if a.2 == b.1 { lo } else { hi }).abs();
        return (far < narrow).then_some(far);
    }
    if slope != 0.0 {
        let ends = [narrow, -narrow].map(|h| s0 + (h - h0) / slope);
        lo = lo.max(ends[0].min(ends[1]));
        hi = hi.min(ends[0].max(ends[1]));
    } else if h0.abs() >= narrow {
        return None;
    }
    let (g, h) = (off(lo), off(hi));
    let least = if g * h <= 0.0 {
        0.0
    } else {
        g.abs().min(h.abs())
    };
    (hi - lo > long).then_some(least)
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
