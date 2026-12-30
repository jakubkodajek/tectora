//! Whether two objects were moved as one (`INP-005`): by one move, turn or
//! mirror image of both, whose corners were then rounded to millimetres. Two
//! objects moved so may come up to a rounding deeper into each other; two
//! moved one by one may not, however little.

use std::f64::consts::PI;

use super::round_to;
use super::transform::{ItemKind, ItemRef};
use crate::check::same_place::Places;
use crate::geom::Point2;
use crate::model::Project;
use crate::tower::TowerShape;

/// The grid moved corners are rounded to, m: two points moved as one end less
/// than one step of it apart from where they stood to each other.
const GRID: f64 = 1e-3;

/// How much of a step two rounded points may be apart: a hair less than all
/// of it, for a turn too small to see takes a millionth off a full step.
const WITHIN: f64 = 0.995;

/// Float rounding of a coordinate, m.
const FLOAT: f64 = 1e-7;

/// How far a tower's stored angle may be from the one it was turned by,
/// rad: three decimals of a degree.
const TOWER_ANGLE: f64 = 0.000_51 * PI / 180.0;

/// The same for the eave a window hangs from, rad: its wall's ends are rounded
/// to millimetres.
const EAVE_ANGLE: f64 = 2e-3;

/// The halvings of the search for the angle: far below the float rounding.
const STEPS: usize = 64;

/// An object as a motion takes it along: its points in one order before and
/// after, and how far it was turned where one point does not say it.
struct Body {
    points: Vec<(Point2, Point2)>,
    turned: Option<Turned>,
}

/// An angle, rad, and how far it may be off.
struct Turned {
    by: f64,
    give: f64,
}

impl Body {
    /// Whether its own points or its angle show a turn.
    fn turns(&self) -> bool {
        let shift = |(p, q): &(Point2, Point2)| (q.x - p.x, q.y - p.y);
        let first = self.points.first().map(shift).unwrap_or_default();
        (self.points.iter().map(shift))
            .any(|(x, y)| (x - first.0).abs() > FLOAT || (y - first.1).abs() > FLOAT)
            || (self.turned.as_ref()).is_some_and(|t| t.by.sin().abs() > FLOAT || t.by.cos() < 0.0)
    }

    fn stood(&self) -> bool {
        self.points.iter().all(|(p, q)| p == q) && !self.turns()
    }
}

/// `was` and `now` point by point, `None` when they are not as many.
fn paired(was: Vec<Point2>, mut now: Vec<Point2>, mirrored: bool) -> Option<Vec<(Point2, Point2)>> {
    if mirrored {
        // A mirror image runs the other way round.
        now.reverse();
    }
    (was.len() == now.len()).then(|| was.into_iter().zip(now).collect())
}

/// Object `a` of `before` and `b` of `after`; `None` when it was changed
/// besides being moved. A height is no change in plan here: a building's
/// height lifts all that stands on it.
fn body(
    (before, a): (&Places, ItemRef),
    (now_at, b): (&Places, ItemRef),
    mirrored: bool,
) -> Option<Body> {
    let (p, after) = (before.project(), now_at.project());
    match a.kind {
        ItemKind::Chimney | ItemKind::RoofOpening | ItemKind::Dormer => {
            plan_body((p, a), (after, b), mirrored)
        }
        ItemKind::Window => {
            let (was, now) = (p.windows.get(a.index)?, after.windows.get(b.index)?);
            if (was.width, was.height) != (now.width, now.height) {
                return None;
            }
            // Its corner and the way its eave runs; a mirror image starts at
            // the other end.
            let eave = |places: &Places, it| {
                let o = places.outline(it)?;
                Some((*o.first()?, *o.get(1)?))
            };
            let ((s0, e0), (s1, e1)) = (eave(before, a)?, eave(now_at, b)?);
            let along = |s: Point2, e: Point2| (e.y - s.y).atan2(e.x - s.x);
            let (r0, r1) = (along(s0, e0), along(s1, e1));
            let (from, by) = if mirrored {
                (e0, r1 + r0 + PI)
            } else {
                (Point2::new(was.x, was.y), r1 - r0)
            };
            Some(Body {
                points: vec![(from, Point2::new(now.x, now.y))],
                turned: Some(Turned {
                    by,
                    give: EAVE_ANGLE,
                }),
            })
        }
        ItemKind::Tower => {
            let (was, now) = (p.towers.get(a.index)?, after.towers.get(b.index)?);
            let mut same = now.clone();
            same.center = was.center;
            same.rotation_deg = was.rotation_deg;
            if same.footprint() != was.footprint() {
                return None;
            }
            // A mirror image of an odd polygon stands half a turn round.
            let odd = mirrored && was.shape == TowerShape::Polygon && was.sides % 2 == 1;
            let (r0, r1) = (was.rotation_deg.to_radians(), now.rotation_deg.to_radians());
            Some(Body {
                points: vec![(was.center, now.center)],
                turned: Some(Turned {
                    by: if mirrored { r1 + r0 } else { r1 - r0 } + if odd { PI } else { 0.0 },
                    give: TOWER_ANGLE,
                }),
            })
        }
        ItemKind::ManualLine | ItemKind::ManualFace => None,
    }
}

/// [`body`] of an object whose plan is its own corners, which needs no roof.
fn plan_body(
    (p, a): (&Project, ItemRef),
    (after, b): (&Project, ItemRef),
    mirrored: bool,
) -> Option<Body> {
    let still = |points| Body {
        points,
        turned: None,
    };
    match a.kind {
        ItemKind::Chimney | ItemKind::RoofOpening => {
            let of = |p: &Project, it: ItemRef| {
                let list = if it.kind == ItemKind::Chimney {
                    &p.chimneys
                } else {
                    &p.roof_openings
                };
                list.get(it.index).map(|c| c.corners.clone())
            };
            paired(of(p, a)?, of(after, b)?, mirrored).map(still)
        }
        ItemKind::Dormer => {
            let (was, now) = (p.dormers.get(a.index)?, after.dormers.get(b.index)?);
            let walls = |d: &crate::model::Dormer| {
                d.edges
                    .iter()
                    .map(|e| (e.pitch_deg, e.overhang))
                    .collect::<Vec<_>>()
            };
            let mut now_walls = walls(now);
            if mirrored {
                now_walls.reverse();
            }
            if walls(was) != now_walls {
                return None;
            }
            let corners =
                |d: &crate::model::Dormer| d.edges.iter().map(|e| e.start).chain([d.end]).collect();
            paired(corners(was), corners(now), mirrored).map(still)
        }
        _ => None,
    }
}

/// Building `i` of `p` as a motion takes it along to be building `j` of
/// `after`, corner by corner; its mirror image keeps its first corner first
/// and runs the other way round.
fn building_body(
    (p, i): (&Project, usize),
    (after, j): (&Project, usize),
    mirrored: bool,
) -> Option<Body> {
    let (was, mut now) = (p.parts.get(i)?.outline(), after.parts.get(j)?.outline());
    if mirrored && let Some(rest) = now.get_mut(1..) {
        rest.reverse();
    }
    paired(was, now, false).map(|points| Body {
        points,
        turned: None,
    })
}

/// Whether the chimney, opening or dormer `a` of `before` was taken to where
/// `b` stands in `after` by one motion with one of the buildings `on`, moved
/// or copied: then nothing about it and its building is new.
pub(super) fn moved_with_building(
    (before, a, on): (&Project, ItemRef, &[usize]),
    (after, b): (&Project, ItemRef),
) -> bool {
    with_building((before, on), after, |mirrored| {
        plan_body((before, a), (after, b), mirrored)
    })
}

/// [`moved_with_building`] of a roof window, whose eave runs `along` in
/// `before` (`edit::transform::window_alongs_on`). Only its place is stored:
/// the face it lands on turns it, and on no sloped face its sides stay along
/// the axes. So one point says whether it went along: its corner or, in a
/// mirror image, the other end of its eave or, level, its middle.
pub(super) fn window_with_building(
    (before, a, on): (&Project, usize, &[usize]),
    (after, b): (&Project, usize),
    along: Option<Point2>,
) -> bool {
    let (Some(was), Some(now)) = (before.windows.get(a), after.windows.get(b)) else {
        return false;
    };
    let went = |body: &dyn Fn(bool) -> Option<Body>| with_building((before, on), after, body);
    let point = |from, to| {
        Some(Body {
            points: vec![(from, to)],
            turned: None,
        })
    };
    let to = Point2::new(now.x, now.y);
    let (w, h) = (was.width, was.height);
    if (w, h) != (now.width, now.height) {
        return false;
    }
    if went(&|mirrored| match (mirrored, along) {
        (false, _) => point(Point2::new(was.x, was.y), to),
        (true, Some(u)) => point(Point2::new(was.x + w * u.x, was.y + w * u.y), to),
        (true, None) => None,
    }) {
        return true;
    }
    // Its middle may lie half a step off the grid its corner was rounded to.
    let mid = Point2::new(was.x + w / 2.0, was.y + h / 2.0);
    let near = |v: f64, side: f64| round_to(v + side * GRID / 4.0, 3);
    along.is_none()
        && [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)]
            .into_iter()
            .any(|(sx, sy)| {
                let to = Point2::new(near(to.x + w / 2.0, sx), near(to.y + h / 2.0, sy));
                went(&|mirrored| mirrored.then(|| point(mid, to)).flatten())
            })
}

/// Whether the object `body` gives, as it is or mirrored, went by one motion
/// with one of the buildings `on` of `before`.
fn with_building(
    (before, on): (&Project, &[usize]),
    after: &Project,
    body: impl Fn(bool) -> Option<Body>,
) -> bool {
    let first = |o: &Body| o.points.first().copied();
    // A building that stands where one stood is not the one moved there.
    crate::work::tick(before.parts.len() * after.parts.len());
    let moved: Vec<usize> = (0..after.parts.len())
        .filter(|&j| {
            let now = after.parts[j].outline();
            before.parts.iter().all(|p| p.outline() != now)
        })
        .collect();
    [false, true].into_iter().any(|mirrored| {
        let Some((from, to)) = body(mirrored).as_ref().and_then(first) else {
            return false;
        };
        crate::work::tick(on.len() * after.parts.len());
        on.iter().any(|&i| {
            moved.iter().any(|&j| {
                let (Some(was), Some(now)) = (before.parts.get(i), after.parts.get(j)) else {
                    return false;
                };
                if was.edges.len() != now.edges.len() {
                    return false;
                }
                let Some(house) = building_body((before, i), (after, j), mirrored) else {
                    return false;
                };
                // A motion keeps how far they are apart: most are none.
                let near = first(&house)
                    .is_some_and(|(p, q)| (from.distance(p) - to.distance(q)).abs() < 4.0 * GRID);
                near && as_one([body(mirrored), Some(house)], mirrored)
            })
        })
    })
}

fn on_grid(p: Point2) -> bool {
    let off = |v: f64| (v - (v / GRID).round() * GRID).abs();
    off(p.x) < FLOAT && off(p.y) < FLOAT
}

/// How far the shifts of the points lie apart when all are turned by `turn`
/// first, along x or y, whichever is more: 0 for an exact motion.
fn spread(points: &[(Point2, Point2)], turn: f64) -> f64 {
    let (sin, cos) = turn.sin_cos();
    let mut b = [
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
    ];
    for (p, q) in points {
        let x = q.x - (p.x * cos - p.y * sin);
        let y = q.y - (p.x * sin + p.y * cos);
        b = [b[0].min(x), b[1].max(x), b[2].min(y), b[3].max(y)];
    }
    (b[1] - b[0]).max(b[3] - b[2])
}

/// Whether one turn and one shift take every point to where it now stands,
/// rounded to the grid or exactly.
fn one_motion(bodies: &[Body]) -> bool {
    let all = || bodies.iter().flat_map(|b| &b.points);
    let n = all().count().max(1) as f64;
    // From their middles, so that far from the origin nothing is lost.
    let sum = all().fold([0.0; 4], |s, (p, q)| {
        [s[0] + p.x, s[1] + p.y, s[2] + q.x, s[3] + q.y]
    });
    let [px, py, qx, qy] = sum.map(|v| v / n);
    let points: Vec<_> = all()
        .map(|(p, q)| {
            (
                Point2::new(p.x - px, p.y - py),
                Point2::new(q.x - qx, q.y - qy),
            )
        })
        .collect();
    crate::work::tick(points.len() * STEPS);
    let reach = points
        .iter()
        .map(|(p, _)| p.x.hypot(p.y))
        .fold(0.0, f64::max);
    let (dot, cross) = points.iter().fold((0.0, 0.0), |(d, c), (p, q)| {
        (d + p.x * q.x + p.y * q.y, c + p.x * q.y - p.y * q.x)
    });
    let best = cross.atan2(dot);
    // The points say the angle to a rounding at the farthest of them.
    let give = if reach > GRID {
        (4.0 * GRID / reach).min(PI)
    } else {
        PI
    };
    let (mut lo, mut hi) = (best - give, best + give);
    for turned in bodies.iter().filter_map(|b| b.turned.as_ref()) {
        // The same angle in the turn of the circle the search is in.
        let t = best + (turned.by - best + PI).rem_euclid(2.0 * PI) - PI;
        lo = lo.max(t - turned.give);
        hi = hi.min(t + turned.give);
    }
    if lo > hi {
        return false;
    }
    let limit = if all().all(|(_, q)| on_grid(*q)) {
        WITHIN * GRID
    } else {
        FLOAT
    };
    // The spread has one lowest place in so small a range.
    for _ in 0..STEPS {
        let (a, b) = (lo + (hi - lo) / 3.0, hi - (hi - lo) / 3.0);
        if spread(&points, a) <= spread(&points, b) {
            hi = b;
        } else {
            lo = a;
        }
    }
    spread(&points, (lo + hi) / 2.0) < limit
}

/// Whether the objects `was` of `before` were taken to where `now` stand in
/// `after` by one motion of both. Where one of them stands as it stood, only
/// the other was moved. Where neither shows a turn, both have to be shifted by
/// the same: a millimetre between them could else pass for a turn too small to
/// show.
pub(super) fn moved_as_one(
    (before, was): (&Places, [ItemRef; 2]),
    (after, now): (&Places, [ItemRef; 2]),
) -> bool {
    [false, true].into_iter().any(|mirrored| {
        as_one(
            [0, 1].map(|i| body((before, was[i]), (after, now[i]), mirrored)),
            mirrored,
        )
    })
}

/// Whether the plans of `was` in `before` stand to each other as those of `now`
/// do in `after`, corner by corner: all stand as they stood or went by one
/// shift, exactly. Two such objects share what they shared. Not for dormers,
/// whose plan the roof under them makes.
pub(super) fn stand_alike(
    (before, was): (&Places, [ItemRef; 2]),
    (after, now): (&Places, [ItemRef; 2]),
) -> bool {
    let mut all = Vec::new();
    for (a, b) in was.into_iter().zip(now) {
        let (Some(o), Some(n)) = (before.outline(a), after.outline(b)) else {
            return false;
        };
        let Some(points) = paired(o, n, false) else {
            return false;
        };
        all.extend(points);
    }
    crate::work::tick(all.len());
    spread(&all, 0.0) < FLOAT
}

/// [`moved_as_one`] of two bodies.
fn as_one(both: [Option<Body>; 2], mirrored: bool) -> bool {
    let [Some(a), Some(b)] = both else {
        return false;
    };
    let mut both = [a, b];
    if mirrored {
        // The mirror image at the x axis; a motion takes it on.
        let points = both.iter_mut().flat_map(|o| &mut o.points);
        points.for_each(|(p, _)| p.y = -p.y);
    } else if both.iter().any(Body::stood) {
        return false;
    } else if !both.iter().any(Body::turns) {
        let shift = |o: &Body| o.points.first().map(|(p, q)| (q.x - p.x, q.y - p.y));
        let (Some(a), Some(b)) = (shift(&both[0]), shift(&both[1])) else {
            return false;
        };
        return (a.0 - b.0).abs() < FLOAT && (a.1 - b.1).abs() < FLOAT;
    }
    one_motion(&both)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moved(points: &[(f64, f64)], shift: impl Fn(usize) -> (f64, f64)) -> Body {
        let points = (points.iter().enumerate())
            .map(|(i, &(x, y))| {
                let (dx, dy) = shift(i);
                (Point2::new(x, y), Point2::new(x + dx, y + dy))
            })
            .collect();
        Body {
            points,
            turned: None,
        }
    }

    /// Millimetres of a difference are no rounding of one motion; the
    /// rounding of a true turn is, for every angle.
    #[test]
    fn a_millimetre_between_two_moves_is_seen_and_a_rounded_turn_is_none() {
        let a = [(4.0, 1.0), (5.0, 1.0), (5.0, 2.0), (4.0, 2.0)];
        let b = a.map(|(x, y)| (x + 1.0, y));
        for (da, db) in [
            ((0.002, 0.0), (0.001, 0.0)),
            ((0.0, 0.001), (-0.001, 0.0)),
            ((0.0, 0.0), (0.001, 0.0)),
        ] {
            assert!(
                !one_motion(&[moved(&a, |_| da), moved(&b, |_| db)]),
                "{da:?} {db:?}"
            );
        }
        assert!(one_motion(&[
            moved(&a, |_| (0.3, 0.1)),
            moved(&b, |_| (0.3, 0.1))
        ]));
        for k in 1..720 {
            let deg = f64::from(k) * 0.5 + 0.013;
            let turn = super::super::transform::PlanMap::Rotate {
                centre: Point2::new(6.0, 4.0),
                deg,
            };
            let of = |c: &[(f64, f64)]| Body {
                points: (c.iter().map(|&(x, y)| Point2::new(x, y)))
                    .map(|p| (p, turn.apply(p)))
                    .collect(),
                turned: None,
            };
            assert!(one_motion(&[of(&a), of(&b)]), "{deg}");
        }
    }
}
