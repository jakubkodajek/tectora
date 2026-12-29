//! Plane analysis of a building's walls: parallel and merged planes, a
//! plane over an inner wall, the walls behind a coplanar error.

use super::*;
use crate::own::LEVEL_SLACK;

/// Two walls of one building whose first roof planes are parallel: same
/// direction, same pitch, not in line. Their planes never meet; between
/// them only other planes (hips, a ridge across) can end one of them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParallelPlanes {
    /// The wall further out (along the walls' outward normal).
    pub outer: usize,
    /// The wall further in.
    pub inner: usize,
    /// How much higher the outer wall's plane lies than the inner one's,
    /// at every point, m (negative: lower).
    pub rise: f64,
    /// Distance between the two walls' lines, m.
    pub depth: f64,
}

/// Directions closer than this (1 − cos of the angle) count as parallel.
/// 0.05°: a wall turned out of the axes with its corners rounded to
/// millimetres is up to 0.011° off its direction per 5 m.
pub(super) const PARALLEL_COS: f64 = 4e-7;
/// Pitches closer than this count as equal, degrees.
pub(crate) const SAME_PITCH: f64 = 1e-3;
/// Wall lines closer than this are in line, m.
pub(super) const IN_LINE: f64 = 0.01;

/// Every pair of walls of `part` (counter-clockwise, as the calculation
/// takes it) whose first roof planes are parallel. A wall's plane is
/// `z = eave + tan(pitch) · (overhang + d − m·p)` with `m` its outward
/// normal and `d = m·start`, so two such planes differ by a constant.
///
/// `d` is taken from the building's own corner of lowest x and y, not from
/// the project's origin: two walls count as parallel up to 0.05°, and
/// measured from an origin hundreds of metres away that angle is
/// centimetres of `rise` and `depth`, so the same building would be merged
/// or warned about in one place of the site plan and not in another.
pub fn parallel_planes(part: &RoofPart) -> Vec<ParallelPlanes> {
    let n = part.edges.len();
    let low = |f: fn(&crate::model::EdgeDef) -> f64| {
        let v = part.edges.iter().map(f).fold(f64::INFINITY, f64::min);
        if v.is_finite() { v } else { 0.0 }
    };
    let (rx, ry) = (low(|e| e.start.x), low(|e| e.start.y));
    let wall = |i: usize| {
        let e = &part.edges[i];
        let b = part.edges[(i + 1) % n].start;
        let (dx, dy) = (b.x - e.start.x, b.y - e.start.y);
        let len = dx.hypot(dy);
        let sloped = e.pitch_deg > 0.0 && e.pitch_deg < crate::model::GABLE_PITCH_DEG;
        (sloped && len > IN_LINE && e.direction_rad.is_none() && len.is_finite()).then(|| {
            let m = (dy / len, -dx / len);
            let d = m.0 * (e.start.x - rx) + m.1 * (e.start.y - ry);
            let c = e.eave_height + e.pitch_deg.to_radians().tan() * (e.overhang + d);
            (m, d, c, e.pitch_deg)
        })
    };
    let walls: Vec<_> = (0..n).map(wall).collect();
    let mut out = Vec::new();
    for i in 0..n {
        let Some((mi, di, ci, pi)) = walls[i] else {
            continue;
        };
        crate::work::tick(n - i);
        for (j, wj) in walls.iter().enumerate().skip(i + 1) {
            let Some((mj, dj, cj, pj)) = *wj else {
                continue;
            };
            let same_dir = mi.0 * mj.0 + mi.1 * mj.1 > 1.0 - PARALLEL_COS;
            if !same_dir || (pi - pj).abs() > SAME_PITCH || near_line(di - dj) {
                continue;
            }
            let (outer, inner, rise) = if di > dj {
                (i, j, ci - cj)
            } else {
                (j, i, cj - ci)
            };
            out.push(ParallelPlanes {
                outer,
                inner,
                rise,
                depth: (di - dj).abs(),
            });
        }
    }
    out
}

/// How far a face of the outer wall must reach past the inner wall's eave
/// line before [`WarningKind::PlaneOverWall`] is reported, m. Faces that
/// end at a hip or a ridge between the two walls stay in front of it.
pub const OVER_WALL_TOL: f64 = 0.10;
/// Rise of an outer plane below which it is the same plane as the inner
/// one, m.
pub const SAME_PLANE: f64 = 0.02;

/// [`WarningKind::PlaneOverWall`] for one calculated part: an outer
/// plane with gables on both sides, higher than a parallel inner one, whose
/// face reaches past the inner wall's eave line; not the back of a recess
/// ([`recess_back`]). One warning per outer wall, naming the inner
/// wall it passes furthest.
pub fn plane_over_wall(part: &RoofPart, geo: &RoofGeometry) -> Vec<RoofWarning> {
    if geo.error.is_some() || part.edges.len() < 4 {
        return Vec::new();
    }
    let n = part.edges.len();
    let mut best: Vec<(usize, usize, f64, f64)> = Vec::new();
    for p in wing_planes(part) {
        if p.rise < SAME_PLANE || recess_back(part, p.outer) {
            continue;
        }
        let e = &part.edges[p.inner];
        let b = part.edges[(p.inner + 1) % n].start;
        let len = (b.x - e.start.x).hypot(b.y - e.start.y);
        let m = ((b.y - e.start.y) / len, -(b.x - e.start.x) / len);
        // The inner wall's eave line, as `m·p`.
        let eave = m.0 * e.start.x + m.1 * e.start.y + e.overhang;
        crate::work::tick(geo.faces.len());
        let past = geo
            .faces
            .iter()
            .filter(|f| f.edge == p.outer)
            .flat_map(|f| f.polygon.iter())
            .map(|q| eave - (m.0 * q[0] + m.1 * q[1]))
            .fold(f64::NEG_INFINITY, f64::max);
        if past > OVER_WALL_TOL {
            match best.iter_mut().find(|b| b.0 == p.outer) {
                Some(b) if b.3 >= past - SAME_FIGURE => {}
                Some(b) => *b = (p.outer, p.inner, p.rise, past),
                None => best.push((p.outer, p.inner, p.rise, past)),
            }
        }
    }
    best.sort_by_key(|b| b.0);
    best.into_iter()
        .map(|(outer, inner, rise, _)| RoofWarning {
            edges: vec![outer, inner],
            ..RoofWarning::new(WarningKind::PlaneOverWall, rise)
        })
        .collect()
}

/// A house wall is longer than the wing in front of it by more than this in
/// any drawing, m: half the centimetre walls are drawn to (`DRAWN_EPS`).
const LONGER_BY: f64 = 5e-3;
/// A house wall is longer than the wing in front of it by more than this, m,
/// in a building whose corners are rounded to `step`: rounding moves a corner
/// by up to `√2/2` steps, so two equal walls come out up to `2·√2` steps
/// longer or shorter than each other (`MODEL-027`).
fn longer_by(step: f64) -> f64 {
    (2.0 * std::f64::consts::SQRT_2 * step).max(LONGER_BY)
}
/// Two rises, or two depths of a face behind an eave, are one within this, m:
/// the last digits of a turned building do not choose between two walls.
pub(crate) const SAME_FIGURE: f64 = 1e-6;

/// The parallel planes of `part` whose outer wall is the front of a wing
/// without a ridge of its own: gables on both sides of it, in front of a
/// longer house wall. By the front wall, each with its house walls in the
/// order they follow it round the building, so that which wall is taken
/// among equals does not depend on the corner the drawing starts from nor on
/// how it is turned.
///
/// Only gables on both sides leave the outer plane nothing to end it
/// before the inner plane: with an eave beside it, a hip or a valley ends
/// it (a hipped wing whose hip face reaches a little past the main eave,
/// or the two halves of a stepped house, are sound). And a wing stands in
/// front of a longer house wall; a short wall behind a long one is a notch
/// cut into the house, whose own plane the long wall's plane rightly runs
/// over (a gable roof with a corner cut out).
pub fn wing_planes(part: &RoofPart) -> Vec<ParallelPlanes> {
    let n = part.edges.len();
    if n < 4 {
        return Vec::new();
    }
    let wall_len = |k: usize| {
        let a = part.edges[k].start;
        let b = part.edges[(k + 1) % n].start;
        (b.x - a.x).hypot(b.y - a.y)
    };
    let mut wings: Vec<ParallelPlanes> = parallel_planes(part)
        .into_iter()
        .filter(|p| {
            let gable_beside = [p.outer + n - 1, p.outer + 1]
                .iter()
                .all(|&k| part.edges[k % n].is_gable());
            // Before the walls behind are looked for: every pair of a comb's
            // teeth is parallel, and few walls stand between gables.
            if !gable_beside {
                return false;
            }
            let same_line = |k: usize| {
                let (ek, ei) = (&part.edges[k], &part.edges[p.inner]);
                k == p.inner
                    || ((ek.pitch_deg - ei.pitch_deg).abs() <= SAME_PITCH
                        && (ek.eave_height - ei.eave_height).abs() < 1e-6
                        && (ek.overhang - ei.overhang).abs() < 1e-6
                        && collinear(part, k, p.inner))
            };
            crate::work::tick(n);
            let behind: f64 = (0..n).filter(|&k| same_line(k)).map(wall_len).sum();
            wall_len(p.outer) < behind - longer_by(part.drawn_to)
        })
        .collect();
    wings.sort_by_key(|p| (p.outer, (p.inner + n - p.outer) % n));
    wings
}

/// Rise of a front plane over (or under) a parallel back plane up to which
/// the two count as one plane, m. DACAD stops on these within -4 to +2 cm
/// (the measured T) and keeps steps of a few centimetres above; under the
/// back plane the house's overhang would lie a few centimetres over the
/// wing's roof. Neither is built; 10 cm is a roofer's "the same plane".
pub const MERGE_TOL: f64 = 0.10;

/// One front wall and the back wall whose plane it continues.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Pair {
    pub(crate) outer: usize,
    pub(crate) inner: usize,
    pub(crate) rise: f64,
}

/// The pairs of `part` whose planes count as one (one per front wall,
/// the back wall with the smallest rise, of equal ones the first round the
/// building). Only a front wall between two
/// gables, in front of a longer house wall ([`wing_planes`]): beside an
/// eave a hip or a valley ends the front plane, and the roof
/// there is sound (a hipped house with a jog, a hipped wing). Nor the back
/// of a recess ([`recess_back`]).
pub(crate) fn pairs(part: &RoofPart) -> Vec<Pair> {
    let mut out: Vec<Pair> = Vec::new();
    for p in wing_planes(part) {
        if p.rise.abs() >= MERGE_TOL || recess_back(part, p.outer) {
            continue;
        }
        let pair = Pair {
            outer: p.outer,
            inner: p.inner,
            rise: p.rise,
        };
        match out.iter_mut().find(|q| q.outer == p.outer) {
            Some(q) if q.rise.abs() <= p.rise.abs() + SAME_FIGURE => {}
            Some(q) => *q = pair,
            None => out.push(pair),
        }
    }
    // A wall both in front of one plane and behind another would move
    // twice; such buildings are left as drawn.
    if out.iter().any(|p| out.iter().any(|q| q.inner == p.outer)) {
        return Vec::new();
    }
    out
}

/// Whether wall `k` of `part` (counter-clockwise) is the back of a recess: an
/// inside corner at both its ends. It is no front of a wing (`MODEL-027`): the
/// gables beside it are those of what stands out on both sides, and with its
/// eave put lower its plane would run on under their verges.
fn recess_back(part: &RoofPart, k: usize) -> bool {
    let n = part.edges.len();
    let at = |i: usize| part.edges[i % n].start;
    let inside = |i: usize| {
        let (a, b, c) = (at(i + n - 1), at(i), at(i + 1));
        (b.x - a.x) * (c.y - b.y) - (b.y - a.y) * (c.x - b.x) < 0.0
    };
    inside(k) && inside(k + 1)
}

/// Plan area of `part` that the front of a wing (between two gables) and a
/// wall of the house of its pitch and direction both roof, nowhere
/// [`MERGE_TOL`] apart. Parallel planes that near are made one before the
/// calculation; a front drawn too askew to the house for that is built as
/// drawn, and its roof runs on under the house's overhang as a lower one
/// would, though nobody means a roof a few centimetres under another
/// (`MODEL-027`). What passes through is measured already ([`Measures`]).
pub(super) fn askew_front_overlap(part: &RoofPart, found: &FacePlans<'_>) -> f64 {
    let n = part.edges.len();
    let side = |k: usize| {
        let (a, b) = (part.edges[k].start, part.edges[(k + 1) % n].start);
        (b.x - a.x, b.y - a.y)
    };
    let front = |k: usize| {
        !part.edges[k].is_gable()
            && part.edges[(k + n - 1) % n].is_gable()
            && part.edges[(k + 1) % n].is_gable()
    };
    let one_way = |k: usize, w: usize| {
        let ((ax, ay), (bx, by)) = (side(k), side(w));
        let pitch = |e: usize| part.edges[e].pitch_deg;
        ax * bx + ay * by > 0.0 && (pitch(k) - pitch(w)).abs() <= SAME_PITCH
    };
    let mut sum = 0.0;
    for (i, j, piece, area) in &found.shared {
        let (k, w) = (found.faces[*i].edge, found.faces[*j].edge);
        let (Some(a), Some(b)) = (found.planes[*i], found.planes[*j]) else {
            continue;
        };
        if k.max(w) >= n || !(front(k) || front(w)) || !one_way(k, w) || crossing(piece, a, b) {
            continue;
        }
        let apart = |p: &Coord<f64>| (a[0] - b[0]) * p.x + (a[1] - b[1]) * p.y + a[2] - b[2];
        if (piece.exterior().0.iter()).all(|p| apart(p).abs() < MERGE_TOL) {
            sum += area;
        }
    }
    sum
}

/// [`WarningKind::MergedMaterials`] for one calculated part: neighbouring
/// walls in line, with equal eave height, overhang and cladding, of
/// different materials, where the roof has faces of one of them only (the
/// calculation joined them; DACAD's collinear merge compares eave height,
/// overhang and the clad flag, not the material).
/// Such a plane is normally split per wall (`material_split.rs`); this is
/// the fallback where that split could not be made exactly.
pub fn merged_materials(part: &RoofPart, geo: &RoofGeometry) -> Vec<RoofWarning> {
    if geo.error.is_some() || geo.faces.is_empty() {
        return Vec::new();
    }
    let n = part.edges.len();
    let has_faces = |e: usize| {
        crate::work::tick(geo.faces.len());
        geo.faces.iter().any(|f| f.edge == e)
    };
    let mut out = Vec::new();
    for j in 0..n {
        let k = (j + 1) % n;
        if j == k {
            continue;
        }
        let (a, b) = (&part.edges[j], &part.edges[k]);
        if crate::result::counted_material(a.material)
            == crate::result::counted_material(b.material)
            || !one_plane(part, j, k)
        {
            continue;
        }
        let (kept, lost) = match (has_faces(j), has_faces(k)) {
            (true, false) => (j, k),
            (false, true) => (k, j),
            _ => continue,
        };
        out.push(RoofWarning {
            edges: vec![kept, lost],
            ..RoofWarning::new(WarningKind::MergedMaterials, 0.0)
        });
    }
    out
}

/// Whether walls `j` and `k` of `part` (neighbours) are roofed as one
/// plane by the core's merge of walls in line: both eaves, on one line,
/// with the same eave height, overhang and cladding (pitch and material
/// are not compared). Heights and overhangs are typed and no turn changes
/// their digits, so they need no slack as [`near_line`] does; eaves a whole
/// centimetre apart are two planes in the core (`DRAWN_EPS`), not one.
pub(crate) fn one_plane(part: &RoofPart, j: usize, k: usize) -> bool {
    let (Some(a), Some(b)) = (part.edges.get(j), part.edges.get(k)) else {
        return false;
    };
    j != k
        && !a.is_gable()
        && !b.is_gable()
        && (a.eave_height - b.eave_height).abs() < IN_LINE
        && (a.overhang - b.overhang).abs() < IN_LINE
        && a.clad == b.clad
        && collinear(part, j, k)
        && collinear(part, k, j)
}

/// Whether walls `i` and `j` of `part` lie on one line.
pub(super) fn collinear(part: &RoofPart, i: usize, j: usize) -> bool {
    let n = part.edges.len();
    let (a, b) = (part.edges[j].start, part.edges[(j + 1) % n].start);
    let (c, d) = (part.edges[i].start, part.edges[(i + 1) % n].start);
    let len = (b.x - a.x).hypot(b.y - a.y);
    if len < IN_LINE {
        return false;
    }
    let off = |p: Point2| ((b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x)) / len;
    near_line(off(c)) && near_line(off(d))
}

/// Whether what lies `off` a wall's line is in line with it. A step of a whole
/// centimetre lies on the limit: whatever digits a turned drawing leaves it, it
/// is on one side (`MODEL-013`).
fn near_line(off: f64) -> bool {
    off.abs() < IN_LINE + LEVEL_SLACK
}

/// How far an outer plane may lie below a parallel inner one for the two
/// to be named as the likely cause of an error, m: further apart, raising
/// an eave "a little" is no advice.
pub const ERROR_WALLS_RISE: f64 = 0.5;

/// For a part the calculation stops on with `kind`: the outer and inner
/// wall of the parallel planes most likely at fault, where an outer plane
/// lies in, or up to [`ERROR_WALLS_RISE`] below, a parallel inner one.
/// Such planes never meet, so nothing closes the roof between them (a
/// wing whose front eave was lowered until its plane reached the main
/// roof's, with gables or hips beside it). Empty when the
/// part has no such planes, and for the kinds parallel planes cannot
/// cause (a non-convex chimney, an invalid wall).
pub fn coplanar_error_walls(part: &RoofPart, kind: crate::result::CalcErrorKind) -> Vec<usize> {
    use crate::result::CalcErrorKind as K;
    if !matches!(kind, K::OpenFaces | K::Cut | K::NoEnd | K::NoSolution) {
        return Vec::new();
    }
    parallel_planes(part)
        .into_iter()
        .filter(|p| p.rise < MERGE_TOL && p.rise > -ERROR_WALLS_RISE)
        .min_by(|a, b| a.rise.abs().total_cmp(&b.rise.abs()))
        .map(|p| vec![p.outer, p.inner])
        .unwrap_or_default()
}
