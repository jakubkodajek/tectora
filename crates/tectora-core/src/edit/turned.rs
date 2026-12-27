//! Whether an edit pushed a wall through its building, so that it lies turned
//! over (`wall_past_opposite`, `INP-007`). Judged on the two outlines, as the
//! calculation takes them, however many corners were put in, deleted or
//! turned into direction changes on the way.

use crate::check::coincide::{Side, straight_walls};
use crate::geom::{Point2, signed_area};
use crate::model::{Project, RoofPart};

/// Two walls within this sine of each other's direction lie along one line:
/// corners rounded to millimetres turn a wall of a metre by as much.
const PARALLEL: f64 = 5e-3;

/// Corners and lines this near are one, m: corners are rounded to millimetres.
const SAME: f64 = 2e-3;

struct Shape {
    walls: Vec<Side>,
    area: f64,
}

impl Shape {
    fn of(part: &RoofPart) -> Option<Shape> {
        let walls = straight_walls(part);
        let area = signed_area(&walls.iter().map(|w| w.a).collect::<Vec<_>>());
        (walls.len() >= 3 && area.is_finite() && area != 0.0).then_some(Shape { walls, area })
    }

    /// Whether `other` is this one moved, turned or mirrored.
    fn congruent(&self, other: &Shape) -> bool {
        let lengths = |s: &Shape| {
            let mut l: Vec<f64> = s.walls.iter().map(|w| w.a.distance(w.b)).collect();
            l.sort_by(f64::total_cmp);
            l
        };
        let (a, b) = (lengths(self), lengths(other));
        a.len() == b.len() && a.iter().zip(&b).all(|(a, b)| (a - b).abs() <= SAME)
    }
}

/// Whether `b` is `a` moved, turned or mirrored, but for what rounding its
/// corners to millimetres does to the walls' lengths.
pub(super) fn congruent(a: &RoofPart, b: &RoofPart) -> bool {
    (Shape::of(a).zip(Shape::of(b))).is_some_and(|(a, b)| a.congruent(&b))
}

/// How wall `b` runs to wall `a`: 1 the same way, -1 against it, 0 neither.
fn way(a: &Side, b: &Side) -> i8 {
    let unit = |w: &Side| {
        let len = w.a.distance(w.b);
        Point2::new((w.b.x - w.a.x) / len, (w.b.y - w.a.y) / len)
    };
    let (u, v) = (unit(a), unit(b));
    match u.x * v.x + u.y * v.y {
        _ if (u.x * v.y - u.y * v.x).abs() > PARALLEL => 0,
        d if d < 0.0 => -1,
        _ => 1,
    }
}

/// Whether wall `b` starts or ends on the line of wall `a`.
fn on_line(a: &Side, b: &Side) -> bool {
    let len = a.a.distance(a.b);
    let off =
        |p: Point2| ((a.b.x - a.a.x) * (p.y - a.a.y) - (a.b.y - a.a.y) * (p.x - a.a.x)).abs() / len;
    off(b.a).min(off(b.b)) <= SAME
}

/// The wall of `now` that was moved: the one farthest from the line it had
/// where the walls are as many, else one parallel to an old wall and on the
/// line of none. Its neighbours are only longer or shorter.
fn moved(was: &Shape, now: &Shape) -> Option<usize> {
    if (was.walls.iter().map(|w| w.edge)).eq(now.walls.iter().map(|w| w.edge)) {
        let far = |(w, n): (&Side, &Side)| {
            (way(w, n) != 0 && !on_line(w, n)).then(|| (n.edge, w.a.distance(n.a)))
        };
        return (was.walls.iter().zip(&now.walls))
            .filter_map(far)
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(edge, _)| edge);
    }
    let along = |n: &&Side| was.walls.iter().any(|w| way(w, n) != 0);
    let old = |n: &Side| was.walls.iter().any(|w| way(w, n) != 0 && on_line(w, n));
    (now.walls.iter())
        .filter(along)
        .filter(|n| !old(n))
        .map(|n| n.edge)
        .min()
}

/// Whether the building `was` lies turned over as `now`, with the wall of
/// `now` that was moved, or else one that tells it.
///
/// Every tool stores its corners counter-clockwise, so an outline that comes
/// out clockwise had a wall pushed past the opposite one. One stored
/// clockwise is not judged: it may be the turned one that is put right. A
/// triangle whose wall goes past the opposite corner
/// keeps its sense: there the neighbours run back along their own lines. Its
/// corner dragged over the opposite wall is a triangle like any other. Pushed
/// through by just its height it is the triangle turned about that corner:
/// `shifted` says that its walls were shifted, not the building turned.
/// An outline that crosses itself runs round neither way, whatever the sign
/// of its area: putting it right is no wall pushed through.
pub(super) fn through(was: &RoofPart, now: &RoofPart, shifted: bool) -> Option<Option<usize>> {
    if !crate::model::crossing_walls(was).is_empty() {
        return None;
    }
    let (was, now) = (Shape::of(was)?, Shape::of(now)?);
    crate::work::tick(was.walls.len() * (was.walls.len() + now.walls.len()));
    // The lines of the old walls the new ones run back along, or as before;
    // a line with walls both ways tells nothing.
    let (mut back, mut same) = (Vec::new(), 0);
    for w in &was.walls {
        if was.walls.iter().any(|o| way(w, o) < 0 && on_line(w, o)) {
            continue;
        }
        let on: Vec<(&Side, i8)> = (now.walls.iter())
            .map(|n| (n, way(w, n)))
            .filter(|(n, way)| *way != 0 && on_line(w, n))
            .collect();
        if on.iter().any(|(_, way)| *way > 0) {
            same += 1;
        } else if let Some((n, _)) = on.first() {
            back.push(n.edge);
        }
    }
    let triangle = now.walls.len() == 3;
    let against = (now.walls.iter()).filter(|n| was.walls.iter().any(|w| way(w, n) < 0));
    let turned = if (was.area > 0.0) != (now.area > 0.0) {
        if triangle && (was.walls.len() == 3 || back.is_empty()) {
            false
        } else {
            was.area > 0.0
        }
    } else {
        let corner = |n: &Side| was.walls.iter().any(|w| w.a.distance(n.a) <= SAME);
        triangle
            && same == 0
            && !back.is_empty()
            && against.clone().count() >= 2
            && now.walls.iter().any(corner)
            && (shifted || !was.congruent(&now))
    };
    let edge = moved(&was, &now)
        .or(back.into_iter().min())
        .or(against.map(|w| w.edge).min());
    turned.then_some(edge)
}

/// The building of `state` that building `index` of `after` was: the one of
/// its number, or where buildings were added or deleted the changed one it
/// shares the most walls with. None for a new building.
pub(super) fn before<'a>(
    state: &'a Project,
    after: &Project,
    index: usize,
) -> Option<&'a RoofPart> {
    let now = after.parts.get(index)?;
    let gone = |p: &&RoofPart| !after.parts.contains(p);
    if state.parts.len() == after.parts.len()
        && let Some(p) = state.parts.get(index).filter(gone)
    {
        return Some(p);
    }
    let shared = |p: &RoofPart| {
        crate::work::tick(p.edges.len() * now.edges.len());
        (now.edges.iter()).filter(|e| p.edges.contains(e)).count()
    };
    let known: Vec<(&RoofPart, usize)> = (state.parts.iter().filter(gone))
        .map(|p| (p, shared(p)))
        .collect();
    let most = known.iter().map(|k| k.1).max()?;
    let clockwise = |p: &RoofPart| signed_area(&p.outline()) < 0.0;
    if most == 0 && clockwise(now) && known.iter().any(|(p, _)| clockwise(p)) {
        return None;
    }
    known.into_iter().find(|k| k.1 == most).map(|k| k.0)
}
