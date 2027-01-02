//! Reading the calculated roof at plan points: heights for placing dormers,
//! roof points to snap hand-drawn lines to (editor: `dormers.ts`,
//! `manual.ts`).

use crate::geom::Point2;
use crate::model::{Chimney, ManualFace, ManualLine};
use crate::result::{LineKind, RoofFace, RoofGeometry};

use super::round_to;

fn inside(poly: &[[f64; 3]], p: Point2) -> bool {
    let mut c = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let ([xi, yi, _], [xj, yj, _]) = (poly[i], poly[j]);
        if (yi > p.y) != (yj > p.y) && p.x < (xj - xi) * (p.y - yi) / (yj - yi) + xi {
            c = !c;
        }
        j = i;
    }
    c
}

/// Whether plan point `p` lies on the face `poly`, its outline included: a
/// point within [`SEAM`] of a side is on it. Two faces of a roof that meet
/// on a line are computed apart in double precision, so their sides there
/// can stand a last bit from each other, and a point on the line (a
/// dormer's ridge) would else lie in neither.
fn over(poly: &[[f64; 3]], p: Point2) -> bool {
    if poly.len() < 3 {
        return false;
    }
    inside(poly, p)
        || (0..poly.len()).any(|i| {
            let ([ax, ay, _], [bx, by, _]) = (poly[i], poly[(i + 1) % poly.len()]);
            let (dx, dy) = (bx - ax, by - ay);
            let len2 = dx * dx + dy * dy;
            let t = if len2 > 0.0 {
                (((p.x - ax) * dx + (p.y - ay) * dy) / len2).clamp(0.0, 1.0)
            } else {
                0.0
            };
            (ax + t * dx - p.x).hypot(ay + t * dy - p.y) <= SEAM
        })
}

/// How near a point may be to a face's outline in plan to lie on it, m:
/// far below anything drawn, far above double precision at the limits of
/// the plan.
const SEAM: f64 = 1e-9;

/// Height at `p` of the plane of a roof face, from the face's Newell normal
/// over all its corners; `None` for a vertical or degenerate face.
///
/// Never from the first corners alone: a face cut by a neighbouring
/// building starts with several corners on one line (the join), whose
/// cross product is float noise and tilted the plane by kilometres (a
/// dormer next to a wing was refused with a front wall of -132268 m).
fn plane_z(poly: &[[f64; 3]], p: Point2) -> Option<f64> {
    let n = poly.len();
    if n < 3 {
        return None;
    }
    let mut nv = [0.0f64; 3];
    let mut c = [0.0f64; 3];
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        nv[0] += (a[1] - b[1]) * (a[2] + b[2]);
        nv[1] += (a[2] - b[2]) * (a[0] + b[0]);
        nv[2] += (a[0] - b[0]) * (a[1] + b[1]);
        for k in 0..3 {
            c[k] += a[k] / n as f64;
        }
    }
    let len = (nv[0] * nv[0] + nv[1] * nv[1] + nv[2] * nv[2]).sqrt();
    if !len.is_finite() || len == 0.0 || nv[2].abs() < PLANE_MIN_NZ * len {
        return None;
    }
    let z = c[2] - (nv[0] * (p.x - c[0]) + nv[1] * (p.y - c[1])) / nv[2];
    z.is_finite().then_some(z)
}

/// Faces steeper than this (the z share of their unit normal, about 89.9°)
/// count as vertical and have no height at a plan point.
const PLANE_MIN_NZ: f64 = 1e-3;

/// Height of the calculated roof at a plan point (the highest face over
/// it), or `None` off the roof.
pub fn roof_height_at(geos: &[RoofGeometry], p: Point2) -> Option<f64> {
    geos.iter()
        .flat_map(|g| g.faces.iter().filter(|f| over(&f.polygon, p)))
        .filter_map(|f| plane_z(&f.polygon, p))
        .reduce(f64::max)
}

/// The face of the calculated roof seen from above at a plan point, the
/// dormers' own included.
pub(crate) fn top_face_at(geos: &[RoofGeometry], p: Point2) -> Option<&crate::result::RoofFace> {
    geos.iter()
        .flat_map(|g| g.faces.iter().filter(|f| over(&f.polygon, p)))
        .filter_map(|f| Some((f, plane_z(&f.polygon, p)?)))
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(f, _)| f)
}

/// How far the point `q` lies over or under the calculated roof, m; `None`
/// where no roof lies under it. Any roof at its plan point counts, not the
/// highest alone, and so do an upright face and the lines of the roof, which
/// bound faces of more than one height there.
pub fn height_off_roof(geos: &[RoofGeometry], q: [f64; 3]) -> Option<f64> {
    roof_height_at(geos, Point2::new(q[0], q[1]))?;
    height_off_faces(geos, q)
}

/// [`height_off_roof`], for a point a rounding beside the outermost side of a
/// face too.
pub fn height_off_faces(geos: &[RoofGeometry], q: [f64; 3]) -> Option<f64> {
    (heights_near(geos, q).into_iter())
        .map(|z| (z - q[2]).abs())
        .reduce(f64::min)
}

/// For each calculated face at the plan point of `q`, a rounding beside its
/// sides included, the heights of it there that are nearest to `q`: its plane's
/// and that of its sides.
pub(crate) fn heights_near(geos: &[RoofGeometry], q: [f64; 3]) -> Vec<f64> {
    /// In plan, m: the rounding of a corner to millimetres.
    const BESIDE: f64 = 5e-3;
    let p = Point2::new(q[0], q[1]);
    let mut out = Vec::new();
    for f in geos.iter().flat_map(|g| &g.faces) {
        if over(&f.polygon, p)
            && let Some(z) = plane_z(&f.polygon, p)
        {
            out.push(z);
        }
        // The heights a side of the face runs through at that point.
        let n = f.polygon.len();
        let mut span: Option<(f64, f64)> = None;
        for i in 0..n {
            let (a, b) = (f.polygon[i], f.polygon[(i + 1) % n]);
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let len2 = dx * dx + dy * dy;
            let upright = len2.sqrt() <= BESIDE;
            let t = if upright {
                0.0
            } else {
                (((p.x - a[0]) * dx + (p.y - a[1]) * dy) / len2).clamp(0.0, 1.0)
            };
            if (a[0] + t * dx - p.x).hypot(a[1] + t * dy - p.y) > BESIDE {
                continue;
            }
            let z = a[2] + t * (b[2] - a[2]);
            let (low, high) = if upright {
                (a[2].min(b[2]), a[2].max(b[2]))
            } else {
                (z, z)
            };
            let seen = span.get_or_insert((low, high));
            *seen = (seen.0.min(low), seen.1.max(high));
        }
        if let Some((low, high)) = span {
            out.push(q[2].max(low).min(high));
        }
    }
    out
}

/// The shafts of the project's towers in plan, with the tower's index:
/// where there is no roof to read a height from, however the buildings'
/// faces run under it ([`tower_at`]).
pub fn tower_shafts(project: &crate::model::Project) -> Vec<(usize, Vec<Point2>)> {
    project
        .towers
        .iter()
        .enumerate()
        .map(|(i, t)| (i, t.footprint()))
        .filter(|(_, fp)| fp.len() >= 3)
        .collect()
}

/// The tower whose shaft holds plan point `p`, among `shafts`
/// ([`tower_shafts`]): the point is inside the tower, not on a roof.
pub fn tower_at(shafts: &[(usize, Vec<Point2>)], p: Point2) -> Option<usize> {
    shafts.iter().find_map(|(i, fp)| {
        let mut c = false;
        let mut j = fp.len() - 1;
        for k in 0..fp.len() {
            let (a, b) = (fp[k], fp[j]);
            if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
                c = !c;
            }
            j = k;
        }
        c.then_some(*i)
    })
}

/// Height of the roof a dormer or chimney stands on at a plan point: as
/// [`roof_height_at`] without the dormers' own faces.
pub fn host_height_at(geos: &[RoofGeometry], p: Point2) -> Option<f64> {
    geos.iter()
        .flat_map(|g| g.faces.iter().filter(|f| over(&f.polygon, p)))
        .filter(|f| f.edge != usize::MAX)
        .filter_map(|f| plane_z(&f.polygon, p))
        .reduce(f64::max)
}

/// The face a dormer or chimney stands on at a plan point (as
/// [`host_height_at`]): its height there and its gradient (dz/dx, dz/dy).
pub fn host_plane_at(geos: &[RoofGeometry], p: Point2) -> Option<(f64, [f64; 2])> {
    geos.iter()
        .flat_map(|g| g.faces.iter().filter(|f| over(&f.polygon, p)))
        .filter(|f| f.edge != usize::MAX)
        .filter_map(|f| {
            let z = plane_z(&f.polygon, p)?;
            let zx = plane_z(&f.polygon, Point2::new(p.x + 1.0, p.y))? - z;
            let zy = plane_z(&f.polygon, Point2::new(p.x, p.y + 1.0))? - z;
            Some((z, [zx, zy]))
        })
        .reduce(|a, b| if b.0 > a.0 { b } else { a })
}

fn key(q: &[f64; 3]) -> [i64; 3] {
    q.map(|v| (v * 1000.0).round() as i64)
}

/// Roof points to snap to: the ends of the calculated lines and face corners.
pub fn roof_point_list(geos: &[RoofGeometry]) -> Vec<[f64; 3]> {
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for g in geos {
        let pts = g
            .lines
            .iter()
            .flat_map(|l| [l.a, l.b])
            .chain(g.faces.iter().flat_map(|f| f.polygon.iter().copied()));
        for q in pts {
            if seen.insert(key(&q)) {
                out.push(q);
            }
        }
    }
    out
}

/// The roof point within `tol` of `p` in plan, else `p` at height 0 (as DACAD).
pub fn snap_to_roof(geos: &[RoofGeometry], p: Point2, tol: f64) -> [f64; 3] {
    let mut best = None;
    let mut bd = tol;
    for q in roof_point_list(geos) {
        let d = (q[0] - p.x).hypot(q[1] - p.y);
        if d <= bd {
            bd = d;
            best = Some(q);
        }
    }
    best.unwrap_or([p.x, p.y, 0.0])
}

/// How near a click must be to a roof point to take it, m (the editor's and
/// MCP `set_manual`'s hand-drawn lines). [no source: picked to match a few
/// pixels at the usual plan zoom]
pub const ROOF_SNAP: f64 = 0.25;

/// Two roof heights this near are one, m: the roof seen from above at a line
/// two faces share.
const SAME_ROOF: f64 = 0.01;

/// Whether the roof point `q` is seen from above: no roof lies over it.
fn seen(geos: &[RoofGeometry], q: [f64; 3]) -> bool {
    roof_height_at(geos, Point2::new(q[0], q[1])).is_none_or(|z| z <= q[2] + SAME_ROOF)
}

/// The nearest of `points` to `p` in plan within [`ROOF_SNAP`] that is seen
/// from above.
fn nearest_seen(
    geos: &[RoofGeometry],
    points: impl Iterator<Item = [f64; 3]>,
    p: Point2,
) -> Option<[f64; 3]> {
    let off = |q: &[f64; 3]| (q[0] - p.x).hypot(q[1] - p.y);
    points
        .filter(|q| off(q) <= ROOF_SNAP && seen(geos, *q))
        .min_by(|a, b| off(a).total_cmp(&off(b)))
}

/// The roof corner (an end of a calculated line, a corner of a face) `p`
/// lies at.
fn corner_near(geos: &[RoofGeometry], p: Point2) -> Option<[f64; 3]> {
    nearest_seen(geos, roof_point_list(geos).into_iter(), p)
}

/// The plan of a point laid on a line, to a nanometre: one that lay on it
/// keeps its number (4, not 3.999999999999999).
fn on_nanometre(q: [f64; 3]) -> [f64; 3] {
    let plan = |v| super::round_to(v, 9);
    [plan(q[0]), plan(q[1]), q[2]]
}

/// The point nearest to `p` on a side of a roof face (an eave, a verge, a
/// ridge, a hip, a valley), along its whole length.
fn side_near(geos: &[RoofGeometry], p: Point2) -> Option<[f64; 3]> {
    let sides = (geos.iter().flat_map(|g| &g.faces)).flat_map(|f| {
        let n = f.polygon.len();
        (0..n).map(move |i| (f.polygon[i], f.polygon[(i + 1) % n]))
    });
    let points = sides.map(|(a, b)| {
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let len2 = dx * dx + dy * dy;
        if len2 <= 0.0 {
            return if a[2] > b[2] { a } else { b };
        }
        let t = (((p.x - a[0]) * dx + (p.y - a[1]) * dy) / len2).clamp(0.0, 1.0);
        [a[0] + t * dx, a[1] + t * dy, a[2] + t * (b[2] - a[2])]
    });
    nearest_seen(geos, points, p).map(on_nanometre)
}

/// Where a hand-drawn line's end given by a plan point lies (`GEO-012`): on
/// the roof corner within [`ROOF_SNAP`], else on the calculated roof under it
/// ([`roof_height_at`]), else, beside the roofs, on the roof edge within
/// [`ROOF_SNAP`], and at height 0 farther from every roof. The plan is seen
/// from above, so where roofs lie over each other it is the highest.
pub fn line_end_at(geos: &[RoofGeometry], p: Point2) -> [f64; 3] {
    corner_near(geos, p)
        .or_else(|| roof_height_at(geos, p).map(|z| [p.x, p.y, z]))
        .or_else(|| side_near(geos, p))
        .unwrap_or([p.x, p.y, 0.0])
}

/// [`line_end_at`] for a click (a line's end, a face's corner) at `clicked` that the plan's grid draws at
/// `drawn`: a roof corner or a line of the roof within [`ROOF_SNAP`] of the
/// click wins over the grid, and the grid pulls no end off the roof it was
/// clicked on, nor onto one.
pub fn clicked_line_end(geos: &[RoofGeometry], clicked: Point2, drawn: Point2) -> [f64; 3] {
    if let Some(q) = corner_near(geos, clicked).or_else(|| side_near(geos, clicked)) {
        return q;
    }
    let height = |p| roof_height_at(geos, p);
    match (height(clicked), height(drawn)) {
        (Some(_), Some(z)) => [drawn.x, drawn.y, z],
        (Some(z), None) => [clicked.x, clicked.y, z],
        (None, Some(_)) => [clicked.x, clicked.y, 0.0],
        (None, None) => [drawn.x, drawn.y, 0.0],
    }
}

/// A hand-drawn face given by its corners as it lies on the roof (`GEO-012`):
/// each corner within [`ROOF_SNAP`] of a roof corner or a line of the roof
/// moves onto it, as a click there does ([`clicked_line_end`]). A corner of
/// one of the `stored` faces stays as it is stored, and a face the move would
/// fold ([`folds`]) is kept as given.
pub fn face_on_roof(geos: &[RoofGeometry], face: ManualFace, stored: &[ManualFace]) -> ManualFace {
    let kept = |p: &Point2| stored.iter().any(|f| f.points.contains(p));
    let laid = |&p: &Point2| {
        if kept(&p) {
            return p;
        }
        let [x, y, _] = clicked_line_end(geos, p, p);
        Point2::new(x, y)
    };
    let mut on = face.clone();
    on.points = face.points.iter().map(laid).collect();
    if folds(&face, &on) { face } else { on }
}

/// The corners of a face drawn at `points`, `clicked` where the pointer was
/// (`None` for one placed without the grid), as they lie on the roof
/// ([`clicked_line_end`], [`line_end_at`]); as drawn where that would fold the
/// face ([`folds`]).
pub fn face_corners_at(
    geos: &[RoofGeometry],
    points: &[Point2],
    clicked: &[Option<Point2>],
) -> Vec<Point2> {
    let laid = points.iter().enumerate().map(|(i, &p)| {
        let [x, y, _] = match clicked.get(i).copied().flatten() {
            Some(c) => clicked_line_end(geos, c, p),
            None => line_end_at(geos, p),
        };
        Point2::new(x, y)
    });
    let face = |points: Vec<Point2>| ManualFace {
        points,
        pitch_deg: 0.0,
        label: String::new(),
        material: 1,
    };
    let (drawn, on) = (face(points.to_vec()), face(laid.collect()));
    if folds(&drawn, &on) {
        drawn.points
    } else {
        on.points
    }
}

/// Whether laying the corners of `given` on the roof, at `on`, makes another
/// face of it: none at all, two corners on one point, or less than three
/// quarters or more than twice its plan area. A strip narrower than
/// [`ROOF_SNAP`] does so where one of its two sides, or an end of it, moves
/// and the rest does not.
fn folds(given: &ManualFace, on: &ManualFace) -> bool {
    if super::check_manual_face(on).is_err() {
        // One that was no face before is refused as it was given.
        return true;
    }
    let near = |a: &Point2, b: &Point2| a.distance(*b) < crate::model::MIN_WALL_LENGTH;
    let n = given.points.len();
    let merged = (0..n).any(|i| {
        (i + 1..n).any(|j| {
            near(&on.points[i], &on.points[j]) && !near(&given.points[i], &given.points[j])
        })
    });
    let area = |f: &ManualFace| crate::geom::signed_area(&f.points).abs();
    let (was, is) = (area(given), area(on));
    merged || is < 0.75 * was || is > 2.0 * was
}

/// How near an exact end must be to a calculated line to lie along it, m: a
/// step of the plan's grid, with the rounding of both to millimetres.
pub const ON_LINE: f64 = 0.05 + 1e-3;

/// A calculated line: its code and its ends.
pub type CalculatedLine = (&'static str, ([f64; 3], [f64; 3]));

/// The roof surfaces of the towers of `project`, one roof per tower: the
/// sides of its roof tiers with the overhang and its flat top, no lines.
/// Their corners are those the towers are drawn with.
pub fn tower_roofs(project: &crate::model::Project) -> Vec<RoofGeometry> {
    let face = |polygon: Vec<[f64; 3]>, material: u8| RoofFace {
        edge: usize::MAX,
        pitch_deg: 0.0,
        polygon,
        area: 0.0,
        deducted: 0.0,
        material,
    };
    let roof = |r: crate::tower::TowerResult| {
        let mut faces = Vec::new();
        for t in &r.tiers {
            if t.kind != crate::tower::TierKind::Roof {
                continue;
            }
            for w in t.rings.windows(2) {
                let n = w[0].len().min(w[1].len());
                faces.extend((0..n).map(|i| {
                    let j = (i + 1) % n;
                    face(vec![w[0][i], w[0][j], w[1][j], w[1][i]], t.material)
                }));
            }
        }
        faces.extend(r.cap.map(|c| face(c.ring, c.material)));
        crate::work::tick(faces.len());
        RoofGeometry {
            faces,
            ..RoofGeometry::default()
        }
    };
    (crate::tower::results(project).into_iter().flatten())
        .map(roof)
        .collect()
}

/// Every line of the calculated roofs and of the towers of `project`.
pub fn calculated_lines(
    project: &crate::model::Project,
    geos: &[RoofGeometry],
) -> Vec<CalculatedLine> {
    let mut out: Vec<CalculatedLine> = (geos.iter().filter(|g| g.error.is_none()))
        .flat_map(|g| &g.lines)
        .map(|l| (l.dacad_code(), (l.a, l.b)))
        .collect();
    let towers = crate::tower::results(project);
    for l in towers.iter().flatten().flat_map(|r| &r.lines) {
        let n = l.points.len();
        let sides = if l.closed { n } else { n.saturating_sub(1) };
        out.extend((0..sides).map(|i| (l.code, (l.points[i], l.points[(i + 1) % n]))));
    }
    out
}

/// How well a calculated line of code `line` fits a hand-drawn one of code
/// `drawn` where both lie in one place in plan (`GEO-012`, its table): 2 for
/// the same code, 1 for the same kind of line, 0 for another one.
fn fits(drawn: &str, line: &str) -> u8 {
    const KINDS: [&[&str]; 6] = [
        &["T", "c"],
        &["F", "P"],
        &["G"],
        &["K", "S"],
        &["O", "OL", "OR", "OS"],
        &["W", "WV", "WH", "WS"],
    ];
    if drawn == line {
        return 2;
    }
    u8::from((KINDS.iter()).any(|k| k.contains(&drawn) && k.contains(&line)))
}

/// The two ends of a hand-drawn line of code `code` given by the plan points `points`
/// (`GEO-012`), `clicked` where the pointer was (`None` for an end given
/// exactly, over MCP or without the grid): along one of `lines`
/// ([`calculated_lines`]) both ends lie on it, also where it runs under a
/// higher roof or over the roof (a tower's); else each lies where
/// [`line_end_at`] or [`clicked_line_end`] lays it.
pub fn line_ends_at(
    geos: &[RoofGeometry],
    lines: &[CalculatedLine],
    points: [Point2; 2],
    clicked: [Option<Point2>; 2],
    code: &str,
) -> [[f64; 3]; 2] {
    let beside = clicked.map(|c| if c.is_some() { ROOF_SNAP } else { ON_LINE });
    let at = [0, 1].map(|i| clicked[i].unwrap_or(points[i]));
    // Along a line the grid moves no end: the foot and the eave of a tower are
    // no side of a face, on which a click lies before the grid.
    let on_line = plan_points_along(lines, at, beside);
    let ends = [0, 1].map(|i| match clicked[i] {
        Some(c) => clicked_line_end(geos, c, on_line.map_or(points[i], |q| q[i])),
        None => line_end_at(geos, points[i]),
    });
    let mut along = ends_along(lines, at, beside);
    // Nor does it go to a line farther off than the one it runs along, which
    // may bend.
    if let Some(on) = on_line.filter(|_| clicked.iter().all(Option::is_some)) {
        let off = at[0].distance(on[0]).max(at[1].distance(on[1]));
        along.retain(|a| a.off <= off + SAME_ROOF);
    }
    // A line of the drawn kind that bends there (the foot of a tower over a
    // ridge) is no one line: its ends lie on the roof, as the four steps say.
    let along = best_along(&along, code)
        .filter(|a| fits(code, a.code) > 0 || !on_kind(lines, ends, code))
        .map(|a| a.ends);
    // Where the ends lie on that line already the corner rules above hold.
    let off = |a: &[[f64; 3]; 2], q: [f64; 3]| {
        let (dx, dy) = (a[1][0] - a[0][0], a[1][1] - a[0][1]);
        ((q[1] - a[0][1]) * dx - (q[0] - a[0][0]) * dy).abs() / dx.hypot(dy)
    };
    along
        .filter(|a| {
            (0..2).any(|i| (a[i][2] - ends[i][2]).abs() > SAME_ROOF || off(a, ends[i]) > SAME_ROOF)
        })
        .map_or(ends, |a| a.map(on_nanometre))
}

/// Where in plan the two points `at` lie on the line that both run along, each
/// at most its `beside` off it, whatever its heights (the foot of a tower over a
/// ridge bends): on an end of one of its pieces within [`ROOF_SNAP`], else at
/// the point nearest to it. `None` where they run along no line.
fn plan_points_along(
    lines: &[CalculatedLine],
    at: [Point2; 2],
    beside: [f64; 2],
) -> Option<[Point2; 2]> {
    if at[0].distance(at[1]) <= 2.0 * beside[0].max(beside[1]) {
        return None;
    }
    let plan = |q: [f64; 3]| Point2::new(q[0], q[1]);
    let drawn: Vec<[Point2; 2]> = (lines.iter())
        .map(|(_, (a, b))| [plan(*a), plan(*b)])
        .filter(|[a, b]| a.distance(*b) > SAME_ROOF)
        .collect();
    crate::work::tick(drawn.len());
    let off = |[a, b]: [Point2; 2], p: Point2| {
        ((p.y - a.y) * (b.x - a.x) - (p.x - a.x) * (b.y - a.y)).abs() / a.distance(b)
    };
    let nearest = |[a, b]: [Point2; 2], p: Point2| {
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let t = ((p.x - a.x) * dx + (p.y - a.y) * dy) / (dx * dx + dy * dy);
        let t = t.clamp(0.0, 1.0);
        Point2::new(a.x + t * dx, a.y + t * dy)
    };
    let by_distance =
        |p: Point2| move |a: &Point2, b: &Point2| p.distance(*a).total_cmp(&p.distance(*b));
    let mut along: Vec<_> = (drawn.iter())
        .map(|l| ([0, 1].map(|i| off(*l, at[i])), l))
        .filter(|(o, _)| o[0] <= beside[0] && o[1] <= beside[1])
        .collect();
    along.sort_by(|(a, _), (b, _)| a[0].max(a[1]).total_cmp(&b[0].max(b[1])));
    // The nearest that lies there, not one that only points this way.
    along.into_iter().find_map(|(_, l)| {
        crate::work::tick(drawn.len());
        let pieces = || {
            drawn
                .iter()
                .filter(|o| o.iter().all(|q| off(*l, *q) <= SAME_ROOF))
        };
        let [a, b] = at.map(|p| {
            let corner = (pieces().flatten().copied())
                .filter(|q| p.distance(*q) <= ROOF_SNAP)
                .min_by(by_distance(p));
            let on = || pieces().map(|o| nearest(*o, p)).min_by(by_distance(p));
            (corner.or_else(on)).filter(|q| p.distance(*q) <= ROOF_SNAP * std::f64::consts::SQRT_2)
        });
        Some([a?, b?].map(|q| Point2::new(round_to(q.x, 9), round_to(q.y, 9))))
    })
}

/// The ends of a hand-drawn line where they lie on a calculated one.
struct Along {
    /// The code of the calculated line.
    code: &'static str,
    /// How far off it in plan the farther end was, m.
    off: f64,
    ends: [[f64; 3]; 2],
}

/// Of the lines in `along` the nearest in plan; of those in one place the one
/// whose kind fits `code` best ([`fits`]), then the higher, as the plan is
/// seen from above.
fn best_along<'a>(along: &'a [Along], code: &str) -> Option<&'a Along> {
    let nearest = along.iter().map(|a| a.off).fold(f64::INFINITY, f64::min);
    let height = |a: &Along| a.ends[0][2] + a.ends[1][2];
    (along.iter())
        .filter(|a| a.off <= nearest + SAME_ROOF)
        .max_by(|a, b| {
            let fit = fits(code, a.code).cmp(&fits(code, b.code));
            fit.then(height(a).total_cmp(&height(b)))
        })
}

/// Whether each of `ends` lies on one of `lines` that fits `code` and runs, in
/// plan, through both of them.
fn on_kind(lines: &[CalculatedLine], ends: [[f64; 3]; 2], code: &str) -> bool {
    crate::work::tick(2 * lines.len());
    ends.iter().all(|q| {
        lines.iter().any(|&(kind, (a, b))| {
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let long = dx.hypot(dy);
            let off = |q: &[f64; 3]| ((q[1] - a[1]) * dx - (q[0] - a[0]) * dy).abs() / long;
            let s = ((q[0] - a[0]) * dx + (q[1] - a[1]) * dy) / long;
            fits(code, kind) > 0
                && long > SAME_ROOF
                && ends.iter().all(|e| off(e) <= SAME_ROOF)
                && (-SAME_ROOF..=long + SAME_ROOF).contains(&s)
                && (a[2] + s / long * (b[2] - a[2]) - q[2]).abs() <= SAME_ROOF
        })
    })
}

/// The ends of `line` once it is given the code `code` (the editor asks for
/// the type after the line is drawn): one that lies on a calculated line moves
/// onto the one of `lines` in the same place in plan that fits the code
/// better. `None` where it stays: no better one there, or a line at heights
/// of its own.
pub fn ends_for_code(
    geos: &[RoofGeometry],
    lines: &[CalculatedLine],
    line: &ManualLine,
    code: &str,
) -> Option<[[f64; 3]; 2]> {
    let points = [line.a, line.b].map(|q| Point2::new(q[0], q[1]));
    let along = ends_along(lines, points, [SAME_ROOF; 2]);
    let on = |a: &&Along| {
        (a.ends.iter().zip([line.a, line.b])).all(|(e, q)| (e[2] - q[2]).abs() <= SAME_ROOF)
    };
    let now = (along.iter().filter(on))
        .map(|a| fits(code, a.code))
        .max()?;
    if let Some(best) = best_along(&along, code).filter(|a| fits(code, a.code) > now) {
        return Some(best.ends.map(on_nanometre));
    }
    let laid = points.map(|p| line_end_at(geos, p));
    (now == 0 && on_kind(lines, laid, code)).then_some(laid)
}

/// Both ends on each calculated line that `points` run along, each at most its
/// `beside` off it and [`ROOF_SNAP`] past its ends. A line in several pieces is
/// one.
fn ends_along(lines: &[CalculatedLine], points: [Point2; 2], beside: [f64; 2]) -> Vec<Along> {
    let widest = beside[0].max(beside[1]);
    let run = points[0].distance(points[1]);
    if run.is_nan() || run <= 2.0 * widest {
        return Vec::new();
    }
    // Where on the line through `l`, given by its plan length and ends, `p`
    // lies: the point there, how far off it is, and how far past its ends.
    let on = |(a, b): ([f64; 3], [f64; 3]), p: Point2| {
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let long = dx.hypot(dy);
        let (ux, uy) = (dx / long, dy / long);
        let (x, y) = (p.x - a[0], p.y - a[1]);
        let s = x * ux + y * uy;
        let at = |s: f64| {
            let t = s / long;
            [a[0] + t * dx, a[1] + t * dy, a[2] + t * (b[2] - a[2])]
        };
        let within = s.clamp(0.0, long);
        (
            at(s),
            at(within),
            (y * ux - x * uy).abs(),
            (s - within).abs(),
        )
    };
    let drawn: Vec<_> = (lines.iter().copied())
        .filter(|(_, (a, b))| (b[0] - a[0]).hypot(b[1] - a[1]) > widest)
        .collect();
    crate::work::tick(2 * drawn.len());
    let mut along = Vec::new();
    for &(code, l) in &drawn {
        let mut off = 0.0f64;
        let ends = [0, 1].map(|i| {
            let p = points[i];
            let (through, end, beside_it, past) = on(l, p);
            off = off.max(beside_it);
            if beside_it > beside[i] {
                return None;
            }
            if past <= ROOF_SNAP {
                return Some(end);
            }
            // On another piece of the same line.
            drawn.iter().find_map(|&(_, o)| {
                let (_, end, beside_it, past) = on(o, p);
                let (goes_on, _, _, _) = on(l, Point2::new(end[0], end[1]));
                let same = (goes_on[2] - end[2]).abs() <= SAME_ROOF
                    && (goes_on[0] - end[0]).hypot(goes_on[1] - end[1]) <= SAME_ROOF
                    && (through[2] - end[2]).abs() <= ROOF_SNAP;
                (beside_it <= beside[i] && past <= ROOF_SNAP && same).then_some(end)
            })
        });
        let [Some(a), Some(b)] = ends else { continue };
        if (a[0] - b[0]).hypot(a[1] - b[1]) < run / 2.0 {
            continue;
        }
        along.push(Along {
            code,
            off,
            ends: [a, b],
        });
    }
    along
}

/// End points of the roof lines other than eaves (ridge, hip and valley
/// corners), highest first: the points the "point in space" helper offers.
pub fn roof_corner_points(geos: &[RoofGeometry]) -> Vec<[f64; 3]> {
    roof_corner_points_kinded(geos)
        .into_iter()
        .map(|(q, _)| q)
        .collect()
}

/// [`roof_corner_points`] with the kind of the line that first reached each.
pub fn roof_corner_points_kinded(geos: &[RoofGeometry]) -> Vec<([f64; 3], LineKind)> {
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for l in geos.iter().flat_map(|g| &g.lines) {
        if l.kind == LineKind::Eave {
            continue;
        }
        for q in [l.a, l.b] {
            if seen.insert(key(&q)) {
                out.push((q, l.kind));
            }
        }
    }
    out.sort_by(|a, b| b.0[2].total_cmp(&a.0[2]));
    out
}

/// The roof height a new chimney's top is set 1 m above: the roof at the
/// middle of its corners (the editor's and MCP `add_object`'s default).
pub fn chimney_default_base(geos: &[RoofGeometry], corners: &[Point2]) -> Option<f64> {
    if corners.is_empty() {
        return None;
    }
    let n = corners.len() as f64;
    let c = Point2::new(
        corners.iter().map(|p| p.x).sum::<f64>() / n,
        corners.iter().map(|p| p.y).sum::<f64>() / n,
    );
    roof_height_at(geos, c)
}

/// Refuses the size and turn of a rectangle a chimney or opening is to be
/// made of where [`chimney_from_rect`] would make another one: a negative
/// side turns it over onto the other side of its corner (OBJ-10), a turn of
/// billions of degrees loses its digits, and a side a little under
/// [`MIN_OBJECT_SIDE`](crate::model::MIN_OBJECT_SIDE) cannot be told from it
/// once the corners of a turned one are rounded (CUT-06). One as small as
/// `held`, the objects of its kind in the job, has is left to the write's own
/// check (`INP-007`), and a side of 0 has no plan area, which the callers
/// say.
pub fn check_rect(
    width: f64,
    depth: f64,
    rotation_deg: f64,
    held: &[Chimney],
) -> Result<(), String> {
    let least = crate::model::MIN_OBJECT_SIDE;
    for (name, v) in [("width", width), ("depth", depth)] {
        let small = v != 0.0 && v < least;
        let as_held = || v > 0.0 && super::values::holds_as_small(held, v);
        if !v.is_finite() || (small && !as_held()) {
            return Err(format!(
                "{name} {v} must be a positive number of metres, at least {least} m (object_too_small)"
            ));
        }
    }
    if !(rotation_deg.is_finite() && rotation_deg.abs() < crate::model::MAX_COORD) {
        return Err("rotation_deg must be a finite number in range".into());
    }
    Ok(())
}

/// A rectangular chimney from a corner, size and rotation in degrees. The
/// corners are in millimetres, the other three measured from the first as it is
/// rounded: so its sides are the same wherever it stands, and a typed 0.05 m
/// on a half millimetre is not 0.049 (CUT-06).
pub fn chimney_from_rect(
    x: f64,
    y: f64,
    width: f64,
    depth: f64,
    rotation_deg: f64,
    height: f64,
) -> Chimney {
    let (sin, cos) = rotation_deg.to_radians().sin_cos();
    let (x, y) = (round_to(x, 3), round_to(y, 3));
    let p = |s: f64, t: f64| {
        Point2::new(
            round_to(x + cos * s - sin * t, 3),
            round_to(y + sin * s + cos * t, 3),
        )
    };
    Chimney {
        corners: vec![p(0.0, 0.0), p(width, 0.0), p(width, depth), p(0.0, depth)],
        height,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calc::generate_project;
    use crate::edit::dormers::{DormerKind, build_dormer, default_params};
    use crate::edit::plain_edge;
    use crate::model::{Project, RoofPart};

    /// A 12 x 8 m hip roof, 35 deg on every wall, eave 3 m, no overhang.
    fn hip_house() -> Project {
        let mut p = Project::new("probe");
        let w = |x: f64, y: f64| plain_edge(Point2::new(x, y), 35.0, 3.0, 0.0);
        p.parts.push(RoofPart {
            height: None,
            drawn_to: 0.0,
            name: "A".into(),
            edges: vec![w(0.0, 0.0), w(12.0, 0.0), w(12.0, 8.0), w(0.0, 8.0)],
        });
        p
    }

    fn tan35() -> f64 {
        35f64.to_radians().tan()
    }

    /// The house with a 2 m gable dormer on the front slope (eave and
    /// ridge heights from the section dialog, as the editor sets them).
    fn house_with_dormer() -> Project {
        use crate::edit::dormers::{SectionTarget, eave_for, host_slope};
        let mut p = hip_house();
        let mut d = default_params(DormerKind::Gable, Point2::new(5.0, 1.0), 0.0, 3.0);
        d.width = 2.0;
        p.dormers.push(build_dormer(&d));
        let host = host_slope(&p, 0).unwrap();
        d.eave_height = eave_for(&d, host, SectionTarget::WallHeight(0.9)).unwrap();
        p.dormers[0] = build_dormer(&d);
        p
    }

    fn near(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-4, "{a} vs {b}");
    }

    /// The north face of a house whose east gable meets a lower wing, as the
    /// core gives it: it starts with three corners on the join (x = 11),
    /// nearly on one 3D line. The plane comes from the whole face, never
    /// from those first corners, whose cross product is float noise (a
    /// shed dormer beside the wing was refused with a front wall of
    /// -132268 m; Vacková job, 2026-11-29).
    #[test]
    fn a_face_starting_with_corners_on_one_line_keeps_its_plane() {
        // As the core gives it (f32 corners read back as f64): the first
        // corner is 0.25 µm east of the next ones.
        let face = [
            [11.0, 5.249999882653356, 8.439999973401427],
            [10.99999975413084, 6.141903345804382, 7.696242882140439],
            [10.99999975413084, 11.249999748542905, 3.410000296830251],
            [-0.49999998882412905, 11.249999748542905, 3.410000296830251],
            [-0.49999998882412905, 5.249999882653356, 8.444645672217321],
        ];
        let tan40 = 40f64.to_radians().tan();
        for p in [
            Point2::new(4.0, 10.49),
            Point2::new(9.25, 10.49),
            Point2::new(1.0, 6.0),
        ] {
            let z = plane_z(&face, p).expect("a sloped face");
            let want = 3.41 + (11.25 - p.y) * tan40;
            assert!((z - want).abs() < 0.01, "{p:?}: {z} vs {want}");
        }
        // A vertical face has no height at a plan point.
        let wall = [
            [0.0, 0.0, 0.0],
            [5.0, 0.0, 0.0],
            [5.0, 0.0, 3.0],
            [0.0, 0.0, 3.0],
        ];
        assert_eq!(plane_z(&wall, Point2::new(2.0, 0.0)), None);
    }

    #[test]
    fn the_roof_height_follows_the_faces_of_a_hip_roof() {
        // Faces: the long front/back slopes rise 35 deg from y = 0 and
        // y = 8 to the ridge at y = 4 (height 3 + 4 tan35); the end hips
        // rise from x = 0 and x = 12 to the ridge ends at x = 4 and 8.
        let geos = generate_project(&hip_house());
        near(
            roof_height_at(&geos, Point2::new(6.0, 4.0)).unwrap(),
            3.0 + 4.0 * tan35(),
        );
        near(
            roof_height_at(&geos, Point2::new(6.0, 0.5)).unwrap(),
            3.0 + 0.5 * tan35(),
        );
        near(
            roof_height_at(&geos, Point2::new(1.0, 4.0)).unwrap(),
            3.0 + tan35(),
        );
        assert_eq!(roof_height_at(&geos, Point2::new(-1.0, -1.0)), None);
        assert_eq!(roof_height_at(&geos, Point2::new(13.0, 4.0)), None);
        assert_eq!(roof_height_at(&[], Point2::new(6.0, 4.0)), None);
    }

    /// A flat roof lies level at its highest eave over the walls pushed out
    /// by their overhangs, 11 x 9 m here: its outline is on it, on every
    /// side alike, and nothing a millimetre outside is.
    #[test]
    fn every_side_of_a_flat_roof_is_on_the_roof() {
        let mut p = hip_house();
        p.flat_roof = true;
        let corners = [(0.0, 0.0), (10.0, 0.0), (10.0, 8.0), (0.0, 8.0)];
        for (e, (x, y)) in p.parts[0].edges.iter_mut().zip(corners) {
            e.start = Point2::new(x, y);
            e.overhang = 0.5;
            e.eave_height = 3.0;
        }
        p.parts[0].edges[1].eave_height = 3.25;
        let geos = generate_project(&p);
        let at = |x: f64, y: f64| roof_height_at(&geos, Point2::new(x, y));
        let (x0, x1, y0, y1) = (-0.5, 10.5, -0.5, 8.5);
        for x in [x0, 0.0, 5.0, 10.0, x1] {
            for y in [y0, 0.0, 4.0, 8.0, y1] {
                assert_eq!(at(x, y), Some(3.25), "({x}, {y})");
            }
        }
        for (x, y) in [
            (5.0, y0 - 0.001),
            (x1 + 0.001, 4.0),
            (5.0, y1 + 0.001),
            (x0 - 0.001, 4.0),
        ] {
            assert_eq!(at(x, y), None, "({x}, {y})");
        }
    }

    #[test]
    fn a_point_inside_a_towers_shaft_is_in_the_tower() {
        let mut p = hip_house();
        p.towers.push(crate::tower::Tower::pyramid(
            Point2::new(6.0, 2.0),
            2.0,
            4.0,
            2.0,
        ));
        let shafts = tower_shafts(&p);
        assert_eq!(tower_at(&shafts, Point2::new(6.0, 2.0)), Some(0));
        assert_eq!(tower_at(&shafts, Point2::new(6.9, 2.9)), Some(0));
        assert_eq!(tower_at(&shafts, Point2::new(7.2, 2.0)), None);
        assert_eq!(
            tower_at(&tower_shafts(&hip_house()), Point2::new(6.0, 2.0)),
            None
        );
    }

    #[test]
    fn the_roof_height_over_a_dormer_is_the_highest_face_not_the_lowest() {
        // At (6, 1.8) the front slope (3 + 1.8 tan35 = 4.2604) lies under
        // the dormer's roof; the dormer has its eave at 4.6 m on x = 5 and
        // 7 and a 45 deg roof, so its ridge on x = 6 is 5.6 m.
        let geos = generate_project(&house_with_dormer());
        let q = Point2::new(6.0, 1.8);
        near(roof_height_at(&geos, q).unwrap(), 5.6);
        // Beside the dormer there is only the host.
        near(
            roof_height_at(&geos, Point2::new(10.0, 1.8)).unwrap(),
            3.0 + 1.8 * tan35(),
        );
    }

    #[test]
    fn the_host_height_ignores_the_dormers_own_faces() {
        let geos = generate_project(&house_with_dormer());
        let q = Point2::new(6.0, 1.8);
        let host = 3.0 + 1.8 * tan35();
        near(host_height_at(&geos, q).unwrap(), host);
        // The same height the bare roof gives.
        let bare = crate::edit::position::bare_roof(&house_with_dormer());
        near(host_height_at(&bare, q).unwrap(), host);
        near(roof_height_at(&bare, q).unwrap(), host);
        assert_eq!(host_height_at(&geos, Point2::new(-1.0, -1.0)), None);
    }

    #[test]
    fn the_host_plane_is_the_slope_under_the_point_with_its_gradient() {
        let geos = generate_project(&house_with_dormer());
        let (z, [zx, zy]) = host_plane_at(&geos, Point2::new(6.0, 1.8)).unwrap();
        near(z, 3.0 + 1.8 * tan35());
        near(zx, 0.0);
        near(zy, tan35());
    }

    #[test]
    fn a_point_near_a_roof_corner_snaps_to_it_with_its_height() {
        let geos = generate_project(&hip_house());
        let on = |p: Point2, tol: f64| snap_to_roof(&geos, p, tol);
        // The eave corner (0, 0) at 3 m, 5 cm away.
        let q = on(Point2::new(0.03, 0.04), 0.1);
        near(q[0], 0.0);
        near(q[1], 0.0);
        near(q[2], 3.0);
        // The ridge end (4, 4) at 3 + 4 tan35.
        let q = on(Point2::new(4.02, 3.97), 0.1);
        near(q[0], 4.0);
        near(q[1], 4.0);
        near(q[2], 3.0 + 4.0 * tan35());
    }

    #[test]
    fn a_point_clear_of_the_roof_points_stays_where_it_is_at_height_0() {
        let geos = generate_project(&hip_house());
        let q = snap_to_roof(&geos, Point2::new(1.0, 0.5), 0.1);
        assert_eq!(q, [1.0, 0.5, 0.0]);
        // Nothing to snap to.
        assert_eq!(
            snap_to_roof(&[], Point2::new(2.0, 3.0), 0.1),
            [2.0, 3.0, 0.0]
        );
        // A corner just outside the tolerance is not taken.
        let q = snap_to_roof(&geos, Point2::new(0.2, 0.0), 0.1);
        assert_eq!(q, [0.2, 0.0, 0.0]);
    }

    #[test]
    fn the_roof_points_are_listed_once_each() {
        let geos = generate_project(&hip_house());
        let pts = roof_point_list(&geos);
        // 4 eave corners and 2 ridge ends.
        assert_eq!(pts.len(), 6, "{pts:?}");
    }

    #[test]
    fn the_corner_points_have_no_eave_lines_and_start_with_the_highest() {
        let geos = generate_project(&hip_house());
        let kinded = roof_corner_points_kinded(&geos);
        assert!(
            kinded.iter().all(|(_, k)| *k != LineKind::Eave),
            "{kinded:?}"
        );
        let pts = roof_corner_points(&geos);
        assert_eq!(pts.len(), 6, "{pts:?}");
        assert!(pts.windows(2).all(|w| w[0][2] >= w[1][2]), "{pts:?}");
        // The ridge ends come first.
        for q in &pts[..2] {
            near(q[2], 3.0 + 4.0 * tan35());
        }
        for q in &pts[2..] {
            near(q[2], 3.0);
        }
    }

    #[test]
    fn a_roof_line_that_is_only_an_eave_gives_no_corner_point() {
        // A gable roof: the eave lines run along y = 0 and y = 8 and the
        // gable ends are verge lines, so only the ends of the non-eave
        // lines are offered: every point is on a verge or the ridge.
        let mut p = hip_house();
        for (i, e) in p.parts[0].edges.iter_mut().enumerate() {
            e.pitch_deg = if i % 2 == 1 { 90.0 } else { 35.0 };
        }
        let geos = generate_project(&p);
        let eave_ends: Vec<[f64; 3]> = geos
            .iter()
            .flat_map(|g| &g.lines)
            .filter(|l| l.kind == LineKind::Eave)
            .flat_map(|l| [l.a, l.b])
            .collect();
        assert!(!eave_ends.is_empty());
        let kinded = roof_corner_points_kinded(&geos);
        assert!(kinded.iter().all(|(_, k)| *k != LineKind::Eave));
        assert!(!kinded.is_empty());
    }
}
