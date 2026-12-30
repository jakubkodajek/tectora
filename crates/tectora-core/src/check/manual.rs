//! Checks of the hand-drawn faces and lines: overlaps, faces over a calculated
//! roof, faces crossing a wall, odd values, faces without a building, lines of
//! another covering than their face.

use std::collections::BTreeMap;

use geo::BooleanOps;

use super::*;

/// A hand-drawn face's plan for the overlap checks: polygon, box and plan
/// area. `None` for a face with fewer than three corners, a corner that is
/// not a number, or an outline that crosses itself (it has its own
/// warning, and its plan is no polygon to intersect).
pub(super) type ManualPlan = Option<(Polygon<f64>, [f64; 4], f64)>;

/// `crossing`: [`crate::model::ManualFace::crosses`] of each face.
pub(super) fn manual_plans(project: &crate::Project, crossing: &[bool]) -> Vec<ManualPlan> {
    project
        .manual_faces
        .iter()
        .enumerate()
        .map(|(i, f)| {
            let finite = f.points.iter().all(|p| p.x.is_finite() && p.y.is_finite());
            if f.points.len() < 3 || !finite || crossing.get(i).copied().unwrap_or(true) {
                return None;
            }
            let area = signed_area(&f.points).abs();
            (area > 0.0).then(|| (to_geo(&f.points), bbox(&f.points), area))
        })
        .collect()
}

/// How much clipping the hand-drawn face checks may do per calculation, in
/// corner pairs compared: far beyond any real job (500 faces of 4 corners
/// on each other are 2 million). A file built to exhaust it (hundreds of
/// stacked faces of hundreds of corners) gets the overlaps found so far,
/// never a refused calculation for the sake of a warning (HUNT-2002).
pub(super) const MANUAL_CLIP_BUDGET: usize = 50_000_000;

/// Corner pairs one clip of `a` with `b` costs against the budget.
pub(super) fn clip_cost(a: &Polygon<f64>, b: &MultiPolygon<f64>) -> usize {
    let m: usize = b.0.iter().map(|p| p.exterior().0.len()).sum();
    a.exterior().0.len().saturating_mul(m.max(1))
}

/// Plan area of `a` ∩ `b`; 0 when the clipper fails on the input.
pub(super) fn shared_plan(a: &Polygon<f64>, b: &MultiPolygon<f64>) -> f64 {
    crate::model::guarded(|| a.intersection(b).unsigned_area())
        .ok()
        .filter(|v| v.is_finite())
        .unwrap_or(0.0)
}

/// Whether a shared plan area is more than rounding for faces of plan
/// areas `a` and `b`.
pub(super) fn overlaps(shared: f64, a: f64, b: f64) -> bool {
    shared > MANUAL_OVERLAP_TOL && shared > MANUAL_OVERLAP_SHARE * a.min(b)
}

/// [`WarningKind::ManualFacesOverlap`]: one warning per pair of hand-drawn
/// faces lying on each other in plan, on the first face of the pair.
pub(super) fn manual_faces_overlap(plans: &[ManualPlan]) -> Vec<RoofWarning> {
    let mut out = Vec::new();
    let mut budget = MANUAL_CLIP_BUDGET;
    for (i, a) in plans.iter().enumerate() {
        let Some((pa, ba, aa)) = a else { continue };
        for (j, b) in plans.iter().enumerate().skip(i + 1) {
            let Some((pb, bb, ab)) = b else { continue };
            if !boxes_meet(*ba, *bb) {
                continue;
            }
            let other = MultiPolygon::new(vec![pb.clone()]);
            let Some(left) = budget.checked_sub(clip_cost(pa, &other)) else {
                return out;
            };
            budget = left;
            let shared = shared_plan(pa, &other);
            if overlaps(shared, *aa, *ab) {
                out.push(RoofWarning {
                    face: Some(i),
                    other_face: Some(j),
                    ..RoofWarning::new(WarningKind::ManualFacesOverlap, shared)
                });
            }
        }
    }
    out
}

/// [`WarningKind::ManualFaceOverRoof`]: the hand-drawn faces lying in plan
/// over the roof faces of the calculated buildings (their own sloped
/// faces, not dormers, of buildings that calculated).
pub(super) fn manual_faces_over_roof(
    plans: &[ManualPlan],
    geos: &[RoofGeometry],
) -> Vec<RoofWarning> {
    let roof: Vec<(Polygon<f64>, [f64; 4], f64)> = geos
        .iter()
        .filter(|g| g.error.is_none())
        .flat_map(roof_faces)
        .map(|f| {
            let pts = plan(f);
            (to_geo(&pts), bbox(&pts), signed_area(&pts).abs())
        })
        .filter(|(_, _, a)| *a > 0.0 && a.is_finite())
        .collect();
    if roof.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut budget = MANUAL_CLIP_BUDGET;
    for (i, m) in plans.iter().enumerate() {
        let Some((pm, bm, am)) = m else { continue };
        let under: Vec<Polygon<f64>> = roof
            .iter()
            .filter(|(_, b, _)| boxes_meet(*bm, *b))
            .map(|(p, _, _)| p.clone())
            .collect();
        if under.is_empty() {
            continue;
        }
        // The roof faces under it joined first: faces of joined buildings
        // (and a dormer's host) may lie on each other.
        let mut joined = MultiPolygon::new(Vec::new());
        for p in under {
            let Some(left) = budget.checked_sub(clip_cost(&p, &joined)) else {
                return out;
            };
            budget = left;
            let one = MultiPolygon::new(vec![p]);
            if let Ok(u) = crate::model::guarded(|| joined.union(&one)) {
                joined = u;
            }
        }
        let Some(left) = budget.checked_sub(clip_cost(pm, &joined)) else {
            return out;
        };
        budget = left;
        let shared = shared_plan(pm, &joined);
        if overlaps(shared, *am, *am) {
            out.push(RoofWarning {
                face: Some(i),
                ..RoofWarning::new(WarningKind::ManualFaceOverRoof, shared)
            });
        }
    }
    out
}

/// [`WarningKind::ManualFaceCrosses`] of `project`, each on the part
/// nearest to the face's first corner (none without a part).
pub(super) fn manual_faces_crossing(
    project: &crate::Project,
    geos: &[RoofGeometry],
    crossing: &[bool],
) -> Vec<(usize, RoofWarning)> {
    let parts = project.parts.len().min(geos.len());
    project
        .manual_faces
        .iter()
        .enumerate()
        .filter(|(i, _)| crossing.get(*i).copied().unwrap_or(false))
        .filter_map(|(i, f)| {
            let at = f.points[0];
            let part = nearest_of(&project.parts[..parts], at)?;
            Some((
                part,
                RoofWarning {
                    face: Some(i),
                    ..RoofWarning::new(WarningKind::ManualFaceCrosses, 0.0)
                },
            ))
        })
        .collect()
}

/// [`WarningKind::ManualFaceTooFewCorners`] of `project`: each hand-drawn
/// face with fewer than three corners, with the building nearest to its
/// first corner (the first building without a corner; `None` without a
/// building).
pub(super) fn manual_faces_too_few(project: &crate::Project) -> Vec<(Option<usize>, RoofWarning)> {
    (project.manual_faces.iter().enumerate())
        .filter(|(_, f)| f.points.len() < 3)
        .map(|(i, f)| {
            let part = match f.points.first() {
                Some(&at) if at.x.is_finite() && at.y.is_finite() => nearest_of(&project.parts, at),
                _ => (!project.parts.is_empty()).then_some(0),
            };
            (
                part,
                RoofWarning {
                    face: Some(i),
                    ..RoofWarning::new(WarningKind::ManualFaceTooFewCorners, f.points.len() as f64)
                },
            )
        })
        .collect()
}

/// The largest area a hand-drawn face has without a notice, m².
pub const UNUSUAL_FACE_AREA: f64 = 10_000.0;
/// From this distance to every building a hand-drawn face is told, m.
pub const FAR_FACE: f64 = 1_000.0;
/// `code` of a [`WarningKind::UnusualFaceSize`] about a face far from every
/// building, not a large one.
pub const FAR: &str = "distance";
/// An eave or ridge drawn by hand is level up to this rise per metre: a ridge
/// between walls that are not parallel runs a little askew.
const LEVEL_SLOPE: f64 = 0.1;
/// And up to this rise, m: an end clicked beside a ridge lies on the slope
/// under it (`GEO-012`), as far off as a click may be.
const LEVEL_RISE: f64 = 0.5;
/// `code` of a [`WarningKind::LineNotLevel`] about a line, of any code, from
/// the roof down to an end at height 0: its length counts the height of the
/// building (`GEO-012`).
pub const ON_GROUND: &str = "on_ground";
/// A height is below the ground from this on, m.
const BELOW_GROUND: f64 = 0.005;
/// A typed length this many times the drawn one is told.
const TYPED_TIMES: f64 = 10.0;
/// How far beside another line a hand-drawn one may lie in plan and be the
/// same, m: a step of the plan's grid, on which the roof's own lines need not
/// lie, with the rounding of both to millimetres.
const SAME_LINE: f64 = 0.05 + 1e-3;
/// Height a hand-drawn line may lie off another one and be the same, m.
const SAME_HEIGHT: f64 = 0.1;

/// Whether two heights are one, for every check of this module: what is no
/// more on a line for one of them is off it for the others.
fn same_height(a: f64, b: f64) -> bool {
    (a - b).abs() <= SAME_HEIGHT
}

/// From this far above a calculated line a hand-drawn one is another line, m.
const OWN_HEIGHT: f64 = 1.0;
/// From this far beyond its shaft a tower's roof is told, m.
const UNUSUAL_REACH: f64 = 3.0;
/// From this many times the width of its shaft a tower's roof is told.
const UNUSUAL_TIMES: f64 = 3.0;
/// Pairs of lines compared for [`WarningKind::DoubledLine`] at most, as
/// [`MANUAL_CLIP_BUDGET`].
const LINE_PAIRS: usize = 50_000_000;

/// What is odd about the hand-drawn faces and lines and the towers of
/// `project` by themselves (`INP-007`), each with the plan point it is at: a
/// face of unusual size, place or pitch, a line that is not level, under the
/// ground or typed far longer than drawn, one that is counted twice, and a
/// tower of unusual height or with a wide tier on the point of the one under it.
fn odd_items(project: &crate::Project, geos: &[RoofGeometry]) -> Vec<(Point2, RoofWarning)> {
    let mut out = Vec::new();
    let boxes: Vec<[f64; 4]> = project.parts.iter().map(|p| bbox(&p.outline())).collect();
    for (i, f) in project.manual_faces.iter().enumerate() {
        let finite = f.points.iter().all(|p| p.x.is_finite() && p.y.is_finite());
        let Some(&at) = f.points.first().filter(|_| finite && f.points.len() >= 3) else {
            continue;
        };
        let mut say = |kind, value, code: Option<&str>| {
            let w = RoofWarning {
                face: Some(i),
                code: code.map(str::to_string),
                ..RoofWarning::new(kind, value)
            };
            out.push((at, w));
        };
        let area = f.area();
        if area > UNUSUAL_FACE_AREA {
            say(WarningKind::UnusualFaceSize, area, None);
        }
        // Between the boxes: never more than the distance itself.
        let own = bbox(&f.points);
        let away = (boxes.iter())
            .map(|b| boxes_away(b, &own))
            .fold(f64::INFINITY, f64::min);
        if away.is_finite() && away > FAR_FACE {
            say(WarningKind::UnusualFaceSize, away, Some(FAR));
        }
        if f.pitch_deg > crate::model::UNUSUAL_PITCH_DEG {
            say(WarningKind::UnusualFacePitch, f.pitch_deg, None);
        }
    }
    let doubled = doubled_by_hand(project, geos);
    for (i, l) in project.manual_lines.iter().enumerate() {
        if !(l.counted() && l.a.iter().chain(&l.b).all(|v| v.is_finite())) {
            continue;
        }
        let at = Point2::new((l.a[0] + l.b[0]) / 2.0, (l.a[1] + l.b[1]) / 2.0);
        let mut say = |kind, value, code: Option<&str>| {
            let w = RoofWarning {
                line: Some(i),
                code: code.map(str::to_string),
                ..RoofWarning::new(kind, value)
            };
            out.push((at, w));
        };
        let run = (l.b[0] - l.a[0]).hypot(l.b[1] - l.a[1]);
        let rise = (l.b[2] - l.a[2]).abs();
        // One that lies on the roof's own eave or ridge is as level as that.
        let on_roof = doubled[i] > 0.9 * l.length();
        let askew = rise > LEVEL_RISE && rise > LEVEL_SLOPE * run;
        if rise > LEVEL_RISE && down_from_roof(l, geos) {
            say(WarningKind::LineNotLevel, rise, Some(ON_GROUND));
        } else if matches!(l.code.as_str(), "T" | "F") && askew && !on_roof {
            say(WarningKind::LineNotLevel, rise, None);
        }
        let low = l.a[2].min(l.b[2]);
        if low < -BELOW_GROUND {
            say(WarningKind::LineBelowGround, low, None);
        }
        // Over `UNUSUAL_LENGTH` it has its notice already.
        if let Some(typed) = l.length
            && typed > TYPED_TIMES * run.hypot(rise)
            && typed <= crate::notices::UNUSUAL_LENGTH
        {
            say(WarningKind::LineTypedLength, typed, None);
        }
        if doubled[i] > DOUBLED_TOL {
            say(WarningKind::DoubledLine, doubled[i], None);
        }
    }
    for (k, t) in project.towers.iter().enumerate() {
        // Of the base, as an eave, or of the roof from there up.
        let high = t.base_height.max(t.top_height() - t.base_height);
        if high > crate::notices::UNUSUAL_HEIGHT && t.problems().is_empty() {
            let w = RoofWarning {
                towers: vec![k],
                ..RoofWarning::new(WarningKind::UnusualTowerHeight, high)
            };
            out.push((t.center, w));
        }
        // Wider than any tower's roof by a slip of the point or by meaning:
        // the overhang too, which carries the roof out as a tier does.
        let out_by = t.reach().max(t.overhang);
        if (out_by > UNUSUAL_REACH + 1e-9 || t.widest() > UNUSUAL_TIMES * t.width + 1e-9)
            && t.problems().is_empty()
        {
            let w = RoofWarning {
                towers: vec![k],
                ..RoofWarning::new(WarningKind::UnusualTowerSize, out_by)
            };
            out.push((t.center, w));
        }
        if let Some(wide) = t.wide_on_a_point().filter(|_| t.problems().is_empty()) {
            let w = RoofWarning {
                towers: vec![k],
                ..RoofWarning::new(WarningKind::TowerTierOnPoint, wide)
            };
            out.push((t.center, w));
        }
    }
    out
}

/// Whether one end of `l` lies on the roof and the other at height 0 where the
/// roof is not: an end drawn beside every roof, or over one before `GEO-012`.
fn down_from_roof(l: &crate::model::ManualLine, geos: &[RoofGeometry]) -> bool {
    let off_roof = |q: [f64; 3]| {
        let on = crate::edit::probe::line_end_at(geos, Point2::new(q[0], q[1]));
        (on[2] - q[2]).abs()
    };
    let down = |low: [f64; 3], high: [f64; 3]| {
        // A line given a typed length counts that.
        low[2] == 0.0 && l.length.is_none() && high[2] > SAME_HEIGHT && {
            let point = Point2::new(low[0], low[1]);
            let roof = crate::edit::probe::roof_height_at(geos, point);
            off_roof(high) <= SAME_HEIGHT && roof.is_none_or(|z| z > SAME_HEIGHT)
        }
    };
    down(l.a, l.b) || down(l.b, l.a)
}

/// [`odd_items`], each on the building nearest to it.
pub(super) fn odd_items_by_part(
    project: &crate::Project,
    geos: &[RoofGeometry],
) -> Vec<(usize, RoofWarning)> {
    (odd_items(project, geos).into_iter())
        .filter_map(|(at, w)| Some((nearest_part(project, geos, at)?, w)))
        .collect()
}

/// [`odd_items`] of a job without a building.
pub(super) fn odd_items_alone(project: &crate::Project) -> Vec<RoofWarning> {
    let all = odd_items(project, &[]);
    all.into_iter().map(|(_, w)| w).collect()
}

/// For each hand-drawn line, how much of its counted length lies on a
/// calculated line of its code, of a roof or a tower, or on a hand-drawn line
/// before it, m
/// ([`WarningKind::DoubledLine`] with `line`).
fn doubled_by_hand(project: &crate::Project, geos: &[RoofGeometry]) -> Vec<f64> {
    type Line = ([f64; 3], [f64; 3]);
    let hand = &project.manual_lines;
    let mut out = vec![0.0; hand.len()];
    if hand.is_empty() {
        return out;
    }
    let roof = crate::edit::probe::calculated_lines(project, geos);
    let towers = crate::edit::probe::tower_roofs(project);
    let mut left = LINE_PAIRS;
    for (i, l) in hand.iter().enumerate() {
        let run = (l.b[0] - l.a[0]).hypot(l.b[1] - l.a[1]);
        let counted = l.length();
        if !(l.counted() && counted > 0.0 && run > DOUBLED_TOL) {
            continue;
        }
        let Some(rest) = left.checked_sub(roof.len() + i) else {
            break;
        };
        left = rest;
        let on_roof = || roof.iter().filter(|(code, _)| *code == l.code).map(|r| r.1);
        // One at the heights of the roof under it is drawn in plan: it doubles
        // a line over or under that roof too. One in the air or inside the roof
        // was left there by a roof that changed under it.
        let in_plan = |l: Line| {
            let flat = |q: [f64; 3]| [q[0], q[1], 0.0];
            (flat(l.0), flat(l.1))
        };
        let mut laid = None;
        let on_roof = on_roof().filter_map(|o| {
            let own = (l.a, l.b);
            shared_share(own, run, o).or_else(|| {
                let part = shared_share(in_plan(own), run, in_plan(o))?;
                let laid = *laid.get_or_insert_with(|| laid_on_roof(l, geos));
                // One from the roof down to height 0 is told as [`ON_GROUND`].
                let left =
                    || !down_from_roof(l, geos) && left_by_roof(own, part, o, [geos, &towers]);
                (laid || left()).then_some(part)
            })
        });
        let on_roof: Vec<(f64, f64)> = on_roof.collect();
        let by_hand = (hand[..i].iter())
            .filter(|o| o.counted() && o.length() > 0.0)
            .map(|o| (o.a, o.b));
        // The pieces of the line others lie on, as shares of it.
        let by_hand = by_hand.filter_map(|o| shared_share((l.a, l.b), run, o));
        let mut on: Vec<(f64, f64)> = on_roof.into_iter().chain(by_hand).collect();
        on.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (mut sum, mut end) = (0.0, 0.0f64);
        for (from, to) in on {
            sum += (to - from.max(end)).max(0.0);
            end = end.max(to);
        }
        out[i] = sum * counted;
    }
    out
}

/// Whether both ends of `l` lie at the heights a line given by its plan
/// points gets on a roof (`GEO-012`), not at heights of their own. One with an
/// end beside every roof, at height 0, is told as [`ON_GROUND`].
fn laid_on_roof(l: &crate::model::ManualLine, geos: &[RoofGeometry]) -> bool {
    [l.a, l.b].iter().all(|q| {
        let at = crate::edit::probe::line_end_at(geos, Point2::new(q[0], q[1]));
        q[2] != 0.0 && same_height(at[2], q[2])
    })
}

/// Whether the piece `part` ([`shared_share`]) of the line `l`, along the
/// calculated line `o` in plan, is that line where it was before the roof
/// changed: at its heights lies no other roof of `roofs`, on which it would be
/// a line of its own, nor is it [`OWN_HEIGHT`] or more above `o`, where it was
/// given its heights.
fn left_by_roof(
    l: ([f64; 3], [f64; 3]),
    part: (f64, f64),
    o: ([f64; 3], [f64; 3]),
    roofs: [&[RoofGeometry]; 2],
) -> bool {
    let at = |t: f64| [0, 1, 2].map(|k| l.0[k] + t * (l.1[k] - l.0[k]));
    let (dx, dy) = (o.1[0] - o.0[0], o.1[1] - o.0[1]);
    // The point of `o` at a point of the line, which may lie a step of the grid
    // beside it, where a sloped roof has another height.
    let foot = |q: [f64; 3]| {
        let t = ((q[0] - o.0[0]) * dx + (q[1] - o.0[1]) * dy) / (dx * dx + dy * dy);
        [0, 1, 2].map(|k| o.0[k] + t * (o.1[k] - o.0[k]))
    };
    // The roof that `o` is a line of is no other one, however near.
    let on_another = |&(q, on): &([f64; 3], [f64; 3])| {
        roofs.iter().any(|r| {
            (crate::edit::probe::heights_near(r, [on[0], on[1], q[2]]).into_iter())
                .any(|z| same_height(z, q[2]) && !same_height(z, on[2]))
        })
    };
    let points = [part.0, (part.0 + part.1) / 2.0, part.1].map(|t| (at(t), foot(at(t))));
    // To the millimetre.
    !points.iter().all(on_another)
        && (points.iter().map(|(q, on)| q[2] - on[2])).fold(f64::MIN, f64::max) < OWN_HEIGHT - 1e-3
}

/// The piece of the line `l` of plan length `run` that lies on `o`, as the
/// shares of `l` where it starts and ends. In plan where one of the two has
/// no height (drawn at 0 m), else in space.
fn shared_share(l: ([f64; 3], [f64; 3]), run: f64, o: ([f64; 3], [f64; 3])) -> Option<(f64, f64)> {
    let (a, b) = l;
    let u = [(b[0] - a[0]) / run, (b[1] - a[1]) / run];
    // Along `l` and off it, m.
    let at = |p: [f64; 3]| {
        let (x, y) = (p[0] - a[0], p[1] - a[1]);
        (x * u[0] + y * u[1], y * u[0] - x * u[1])
    };
    let ((c, off_c), (d, off_d)) = (at(o.0), at(o.1));
    let (from, to) = (c.min(d).max(0.0), c.max(d).min(run));
    let shared = to - from;
    if shared <= DOUBLED_TOL || shared.is_nan() {
        return None;
    }
    // Beside each other where both run, not where one goes on alone.
    let off = |s: f64| (off_c + (off_d - off_c) * (s - c) / (d - c)).abs();
    if !(off(from) <= SAME_LINE && off(to) <= SAME_LINE) {
        return None;
    }
    let flat = |l: ([f64; 3], [f64; 3])| l.0[2] == 0.0 && l.1[2] == 0.0;
    let apart = |s: f64| {
        let own = a[2] + (b[2] - a[2]) * s / run;
        let its = o.0[2] + (o.1[2] - o.0[2]) * (s - c) / (d - c);
        !same_height(own, its)
    };
    if !flat(l) && !flat(o) && (apart(from) || apart(to)) {
        return None;
    }
    Some((from / run, to / run))
}

/// Whether `f` adds an area to the result.
fn adds_area(f: &crate::model::ManualFace) -> bool {
    let area = f.area();
    area > 0.0 && area.is_finite()
}

/// [`WarningKind::ManualOnly`] of a job without a building (`PROD-011`).
pub(super) fn manual_only(project: &crate::Project) -> Option<(Point2, RoofWarning)> {
    if !project.parts.is_empty() {
        return None;
    }
    let faces = project.manual_faces.iter().enumerate();
    let mut faces = faces.filter(|(_, f)| adds_area(f));
    let (first, face) = faces.next()?;
    let w = RoofWarning {
        face: Some(first),
        ..RoofWarning::new(WarningKind::ManualOnly, 1.0 + faces.count() as f64)
    };
    Some((*face.points.first()?, w))
}

/// A line or edge in plan, at height 0, for [`shared_share`].
type Flat = ([f64; 3], [f64; 3]);

/// The sides of a plan outline.
fn sides(points: impl Iterator<Item = [f64; 2]>) -> Vec<Flat> {
    let flat: Vec<[f64; 3]> = points.map(|[x, y]| [x, y, 0.0]).collect();
    let next = flat.iter().cycle().skip(1);
    flat.iter().copied().zip(next.copied()).collect()
}

/// Where a line runs along edges of one covering: the first hand-drawn face
/// among them, and the pieces of the line ([`shared_share`]).
type Along = (Option<usize>, Vec<(f64, f64)>);

/// Whether `pieces` of a line of plan length `run` cover all of it, gaps up to
/// [`SAME_LINE`] aside.
fn cover(mut pieces: Vec<(f64, f64)>, run: f64) -> bool {
    pieces.sort_by(|a, b| a.0.total_cmp(&b.0));
    let gap = SAME_LINE / run;
    let mut end = 0.0f64;
    for (from, to) in &pieces {
        if *from > end + gap {
            return false;
        }
        end = end.max(*to);
    }
    !pieces.is_empty() && end >= 1.0 - gap
}

/// [`WarningKind::ManualLineMaterial`] (`PROD-012`), each at the first end of
/// its first line: the counted lines that edges of hand-drawn faces of another
/// covering cover together, and that no edges of their own cover, of hand-drawn
/// faces or of the calculated roofs. A job over [`LINE_PAIRS`] is not told:
/// a list cut short would read as a whole one.
pub(super) fn manual_line_material(
    project: &crate::Project,
    geos: &[RoofGeometry],
) -> Vec<(Point2, RoofWarning)> {
    use crate::result::counted_material;
    let lines: Vec<(usize, u8, Flat, f64)> = (project.manual_lines.iter().enumerate())
        .filter(|(_, l)| l.counted() && l.length() > 0.0)
        .map(|(i, l)| {
            let flat = ([l.a[0], l.a[1], 0.0], [l.b[0], l.b[1], 0.0]);
            let run = (l.b[0] - l.a[0]).hypot(l.b[1] - l.a[1]);
            (i, counted_material(l.material), flat, run)
        })
        // One that stands upright runs along no edge.
        .filter(|(.., run)| run.is_finite() && *run > DOUBLED_TOL)
        .collect();
    // Without a face of another covering there is nothing to tell.
    let other = |f: &crate::model::ManualFace| {
        adds_area(f) && (lines.iter()).any(|(_, own, ..)| *own != counted_material(f.material))
    };
    if !project.manual_faces.iter().any(other) {
        return Vec::new();
    }
    // The edges by covering, those drawn by hand with their face.
    let mut edges: Vec<(u8, Option<usize>, Flat)> = Vec::new();
    for (i, f) in project.manual_faces.iter().enumerate() {
        if adds_area(f) {
            let own = sides(f.points.iter().map(|p| [p.x, p.y]));
            edges.extend(
                own.into_iter()
                    .map(|e| (counted_material(f.material), Some(i), e)),
            );
        }
    }
    let towers = crate::edit::probe::tower_roofs(project);
    for f in geos.iter().chain(&towers).flat_map(|g| &g.faces) {
        let own = sides(f.polygon.iter().map(|p| [p[0], p[1]]));
        edges.extend(
            own.into_iter()
                .map(|e| (counted_material(f.material), None, e)),
        );
    }
    if lines.len().saturating_mul(edges.len()) > LINE_PAIRS {
        return Vec::new();
    }
    let mut told: BTreeMap<(usize, u8, u8), Vec<usize>> = BTreeMap::new();
    for (i, own, line, run) in lines {
        let mut along: BTreeMap<u8, Along> = BTreeMap::new();
        for (material, face, edge) in &edges {
            // Of the calculated roofs only the line's own covering counts.
            if face.is_none() && *material != own {
                continue;
            }
            if let Some(piece) = shared_share(line, run, *edge) {
                let (first, pieces) = along.entry(*material).or_default();
                *first = first.or(*face);
                pieces.push(piece);
            }
        }
        along.retain(|_, (_, pieces)| cover(std::mem::take(pieces), run));
        if along.contains_key(&own) {
            continue;
        }
        let first = (along.iter()).filter_map(|(m, (face, _))| Some(((*face)?, *m)));
        if let Some((face, material)) = first.min() {
            told.entry((face, own, material)).or_default().push(i);
        }
    }
    (told.into_iter())
        .filter_map(|((face, own, material), lines)| {
            let first = *lines.first()?;
            let a = project.manual_lines.get(first)?.a;
            let w = RoofWarning {
                face: Some(face),
                line: Some(first),
                materials: vec![own, material],
                ..RoofWarning::new(WarningKind::ManualLineMaterial, lines.len() as f64)
            };
            Some((Point2::new(a[0], a[1]), RoofWarning { lines, ..w }))
        })
        .collect()
}
