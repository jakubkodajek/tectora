//! The rules for a dormer's end lines after the join (MODEL-018,
//! MODEL-020): where an end stands above the roof under it and the
//! upright face under it, gutters where ends face each other, abutments
//! on another dormer's walls and on upright faces, with the tolerances
//! and plane helpers they share with the dormers of `tectora-core`.

use crate::predicates::V2;
use crate::roof::{LineKind as K, Roof};

/// Walls shorter than this have no length (the kernel's point tolerance).
pub const MARKER_EPS: f64 = 1e-7;
/// Two lines are parallel where the cross product of their directions is
/// no more than this against the lengths it comes from; a quadratic whose
/// leading coefficient is that small against the others is linear
/// (relative, MODEL-013).
pub const CROSS_EPS: f64 = 1e-12;
/// Float noise: two breaks along a line, or two points of a ring, this
/// close are one; a crossing this far past a side's end is on it; a face
/// with no more plan than this is upright (m, a fraction or m², MODEL-013).
pub const NOISE_EPS: f64 = 1e-12;
/// A crossing this fraction of a side past its end lies on it; a dormer's
/// run is followed to this fraction short of where it leaves its walls
/// (MODEL-013, MODEL-020).
pub const ALONG_EPS: f64 = 1e-9;

/// A hair beside a point or a line of a dormer, where the face under it
/// is looked for: before and behind the point its host is looked for,
/// either side of its end lines for its own face and the roof under them,
/// m (MODEL-020, MODEL-013).
pub const SIDE_PROBE: f64 = 1e-4;

/// A stretch of a dormer's end line is read no farther beside it than this
/// share of its length, so that a line of the roof that crosses the end at an
/// end of the stretch is not passed: one at more than 3 degrees to it is not
/// (its place along the end is off by the distance over the tangent, less than
/// half the stretch).
const SHORT_SHARE: f64 = 0.025;

/// How far a corner of what geo cuts may lie from the corner it is put
/// back on, m; a piece of a face no wider than this is no piece.
pub const SNAP_EPS: f64 = 1e-6;

/// The name of a line where a face of plane gradient `g` ends on the
/// border from `a` to `b` of the plan it is kept in, the face on the
/// line's left: as a side of an opening is named (MODEL-019), level an
/// eave where it is the lowest edge of the face (the plane rises from it)
/// and a shed top where it is the highest (the plane falls away from it),
/// else a verge.
pub fn edge_kind(g: V2, a: [f64; 3], b: [f64; 3]) -> K {
    let u = V2::new(b[0] - a[0], b[1] - a[1]);
    let into = u.left();
    let level = crate::predicates::flat(b[2] - a[2], u.len());
    let up = g.unit();
    let u = u.unit().unwrap_or(V2::new(1.0, 0.0));
    if level && g.dot(into) > 0.0 {
        K::Eave
    } else if level {
        K::ShedTop
    } else if up.is_some_and(|up| u.cross(up).abs() > crate::predicates::PARALLEL_EPS) {
        K::VergeOblique
    } else if up.is_some_and(|up| into.dot(up.left()) < 0.0) {
        K::VergeLeft
    } else {
        K::VergeRight
    }
}

/// The plane through a piece of roof, as `[gx, gy, c]`.
pub fn piece_plane(polygon: &[[f64; 3]]) -> Option<[f64; 3]> {
    let n = polygon.len();
    let (mut nx, mut ny, mut nz) = (0.0, 0.0, 0.0);
    for i in 0..n {
        let (a, b) = (polygon[i], polygon[(i + 1) % n]);
        nx += (a[1] - b[1]) * (a[2] + b[2]);
        ny += (a[2] - b[2]) * (a[0] + b[0]);
        nz += (a[0] - b[0]) * (a[1] + b[1]);
    }
    if nz.abs() <= NOISE_EPS {
        return None;
    }
    let (gx, gy) = (-nx / nz, -ny / nz);
    let c = polygon
        .iter()
        .map(|p| p[2] - gx * p[0] - gy * p[1])
        .sum::<f64>()
        / n as f64;
    (gx.is_finite() && gy.is_finite() && c.is_finite()).then_some([gx, gy, c])
}

/// Whether `p` lies inside `polygon` in plan (even-odd rule).
pub fn inside_plan(polygon: &[[f64; 3]], p: V2) -> bool {
    let n = polygon.len();
    let mut inside = false;
    for i in 0..n {
        let (a, b) = (polygon[i], polygon[(i + 1) % n]);
        if (a[1] > p.y) != (b[1] > p.y) && a[0] + (p.y - a[1]) / (b[1] - a[1]) * (b[0] - a[0]) > p.x
        {
            inside = !inside;
        }
    }
    inside
}

/// A face of the roof under a dormer's line: its part, outline and plane.
pub type Under<'a> = (usize, &'a [[f64; 3]], [f64; 3]);
/// A dormer's solid: its part, its walls in plan (z unused), its roof taken
/// alone and its host plane.
pub type Solid<'a> = (usize, Vec<[f64; 3]>, &'a Roof, [f64; 3]);
/// The roof under a dormer's line: the faces as built, the dormers'
/// solids and the buildings' faces without dormers.
pub type Roofs<'a, 'b> = (&'b [Under<'a>], &'b [Solid<'a>], &'b [Under<'a>]);
/// The faces `above_roof` visits for the breaks of a line (`under`, then
/// `bare`, then each solid's walls, as it chains them), each as its box in
/// plan (lowest and highest x, then y) grown by twice the farthest beyond
/// it a break can be found (`2 * SIDE_PROBE` beside a corner, the slack
/// of a side's crossing) and by 1e-3 of its diagonal for the rounding of
/// a crossing: found once for every line asked of the same roof.
pub fn face_reach(roofs: Roofs<'_, '_>) -> Vec<[f64; 4]> {
    let (under, solids, bare) = roofs;
    let sides = under
        .iter()
        .chain(bare)
        .map(|(_, polygon, _)| *polygon)
        .chain(solids.iter().map(|(_, walls, _, _)| walls.as_slice()));
    sides
        .map(|polygon| {
            let n = polygon.len();
            crate::work::tick(n);
            let mut m = [
                f64::INFINITY,
                f64::NEG_INFINITY,
                f64::INFINITY,
                f64::NEG_INFINITY,
            ];
            let mut slack = 2.0 * SIDE_PROBE;
            for i in 0..n {
                let (c, e) = (polygon[i], polygon[(i + 1) % n]);
                m = [
                    m[0].min(c[0]),
                    m[1].max(c[0]),
                    m[2].min(c[1]),
                    m[3].max(c[1]),
                ];
                let l = (e[0] - c[0]).hypot(e[1] - c[1]);
                if l > 0.0 {
                    slack = slack.max((ALONG_EPS * l).max(MARKER_EPS));
                }
            }
            let grow = 2.0 * slack + 1e-3 * (m[1] - m[0]).hypot(m[3] - m[2]);
            [m[0] - grow, m[1] + grow, m[2] - grow, m[3] + grow]
        })
        .collect()
}

/// A stretch of a dormer's end line, the upright face under it where it
/// lies above the roof, and how far above, m.
pub type EndPiece = (crate::Line, Option<Vec<[f64; 3]>>, f64, Vec<Raised>);
/// A stretch of a raised end over one plane: its ends and its heights
/// above that plane there, m.
pub type Raised = ([f64; 3], [f64; 3], f64, f64);

/// A dormer's end line on its host plane put together from the pieces the
/// join gave (each with its own kind), with those pieces.
pub type WholeLine = (usize, crate::Line, Vec<crate::Line>);

/// The lines `lines` (each with its dormer) with every two of one dormer
/// that continue each other in one straight line joined into one: what
/// the join parted where other lines meet it (and named valley, break or
/// gutter piece by piece) whole again, whichever way round and in
/// whichever order the pieces come; each with its pieces.
pub fn whole_lines(lines: Vec<(usize, crate::Line)>) -> Vec<WholeLine> {
    let near =
        |p: [f64; 3], q: [f64; 3]| (p[0] - q[0]).hypot(p[1] - q[1]).hypot(p[2] - q[2]) <= SNAP_EPS;
    let dir = |l: &crate::Line| {
        let d = [l.b[0] - l.a[0], l.b[1] - l.a[1], l.b[2] - l.a[2]];
        let n = d[0].hypot(d[1]).hypot(d[2]);
        (n > 0.0).then(|| [d[0] / n, d[1] / n, d[2] / n])
    };
    let in_line = |x: &crate::Line, y: &crate::Line| match (dir(x), dir(y)) {
        (Some(u), Some(v)) => {
            let c = [
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ];
            c[0].hypot(c[1]).hypot(c[2]) <= crate::predicates::PARALLEL_EPS.sqrt()
        }
        _ => false,
    };
    let mut lines: Vec<WholeLine> = lines
        .into_iter()
        .map(|(d, l)| (d, l.clone(), vec![l]))
        .collect();
    let mut i = 0;
    while i < lines.len() {
        crate::work::tick(lines.len());
        let found = (i + 1..lines.len()).find_map(|j| {
            let ((d0, x, _), (d1, y, _)) = (&lines[i], &lines[j]);
            if d0 != d1 || !in_line(x, y) {
                return None;
            }
            // The ends the two do not share.
            [
                (x.a, x.b, y.a, y.b),
                (x.a, x.b, y.b, y.a),
                (x.b, x.a, y.a, y.b),
                (x.b, x.a, y.b, y.a),
            ]
            .into_iter()
            .find(|&(_, xs, ys, _)| near(xs, ys))
            .map(|(xa, _, _, yb)| (j, xa, yb))
        });
        match found {
            Some((j, a, b)) => {
                let (_, y, more) = lines.swap_remove(j);
                let (_, x, of) = &mut lines[i];
                // The same line whichever way round: from its lower-sorted end.
                let (a, b) = if (a[0], a[1], a[2]) <= (b[0], b[1], b[2]) {
                    (a, b)
                } else {
                    (b, a)
                };
                x.a = a;
                x.b = b;
                if x.walls[0].is_none() {
                    x.walls = y.walls;
                }
                of.extend(more);
            }
            None => i += 1,
        }
    }
    lines
}

/// The line `line` of the dormer `part` where its roof ends on its host
/// plane, in its stretches (MODEL-020): where it lies on the roof under it
/// or no more than `DRAWN_EPS` above it (`under`: part, outline and plane
/// of each face, the dormer's own left out) the line as it is; where
/// higher, past the edge of its host face, no valley but the end of the
/// dormer's face (in `pieces`) named as at the eave outline
/// ([`edge_kind`]), with the upright face that closes the dormer from it
/// down to that roof. Each with how far it rises above the roof there.
pub fn above_roof(
    line: &crate::Line,
    of: &[crate::Line],
    part: usize,
    roofs: Roofs<'_, '_>,
    reach_of: &[[f64; 4]],
    pieces: &[crate::Piece],
) -> Vec<EndPiece> {
    above_roof_with(line, of, part, roofs, reach_of, pieces, false)
}

/// As [`above_roof`]; with `all_near`, the roof beside the line is read on
/// every face, not only on those that come near it.
fn above_roof_with(
    line: &crate::Line,
    of: &[crate::Line],
    part: usize,
    roofs: Roofs<'_, '_>,
    reach_of: &[[f64; 4]],
    pieces: &[crate::Piece],
    all_near: bool,
) -> Vec<EndPiece> {
    use crate::predicates::{DRAWN_EPS, SURFACE_EPS};
    let (under, solids, bare) = roofs;
    let (a, b) = (line.a, line.b);
    let (p, q) = (V2::new(a[0], a[1]), V2::new(b[0], b[1]));
    let as_is = || {
        if of.is_empty() {
            vec![(line.clone(), None, 0.0, Vec::new())]
        } else {
            of.iter()
                .map(|l| (l.clone(), None, 0.0, Vec::new()))
                .collect()
        }
    };
    let len = (q - p).len();
    if len.is_nan() || len <= MARKER_EPS {
        return as_is();
    }
    let at = |u: f64| -> [f64; 3] {
        [
            a[0] + (b[0] - a[0]) * u,
            a[1] + (b[1] - a[1]) * u,
            a[2] + (b[2] - a[2]) * u,
        ]
    };
    // The dormer's face beside the line, and the side it lies on.
    let dir = (q - p).unit().unwrap_or(V2::new(1.0, 0.0));
    let mid = at(0.5);
    let off = dir.left() * SIDE_PROBE;
    let mut face: Option<([f64; 3], bool)> = None;
    for (side, sign) in [(true, 1.0), (false, -1.0)] {
        crate::work::tick(pieces.len());
        let pt = V2::new(mid[0] + off.x * sign, mid[1] + off.y * sign);
        if let Some(pl) = pieces
            .iter()
            .filter(|pc| pc.part == part && inside_plan(&pc.polygon, pt))
            .find_map(|pc| piece_plane(&pc.polygon))
        {
            face = Some((pl, side));
            break;
        }
    }
    let Some((g, left)) = face else {
        return as_is();
    };
    // The roof under the line is the roof beside it away from the dormer's
    // face: a face that ends on the line is under it where it lies on that
    // side, and never where it lies on the dormer's, whatever the rounding
    // of a point on the line says.
    let away = if left { -off } else { off };
    let e = EndLine {
        a,
        b,
        p,
        q,
        len,
        away,
        part,
        under,
        solids,
        bare,
    };
    let (breaks, near) = breaks_of(&e, reach_of);
    let near = if all_near {
        vec![true; near.len()]
    } else {
        near
    };
    let (near_under, near_bare) = near.split_at(under.len());
    // A face that is not near the line (above) holds no point read
    // beside it: those points lie within `reach` less `DRAWN_EPS` of it.
    let near_count = near_under.iter().filter(|n| **n).count();
    let nf = NearFaces {
        under: near_under,
        bare: near_bare,
        count: near_count,
    };
    let mut cut = stretches(&e, &nf, &breaks);
    // A stretch above the roof counts where it rises more than
    // `DRAWN_EPS` above it somewhere (else it lies on it as drawn).
    let mut i = 0;
    while i < cut.len() {
        let mut j = i;
        while j + 1 < cut.len() && cut[j + 1].3 == cut[i].3 {
            j += 1;
        }
        if cut[i].3 {
            let high = cut[i..=j]
                .iter()
                .filter_map(|&(c0, c1, pl, _)| {
                    let pl = pl?;
                    Some(
                        (at(c0)[2] - roof_at(&e, pl, c0)[2])
                            .max(at(c1)[2] - roof_at(&e, pl, c1)[2]),
                    )
                })
                .fold(0.0f64, f64::max);
            if high <= DRAWN_EPS + SURFACE_EPS {
                for c in &mut cut[i..=j] {
                    c.3 = false;
                }
            }
        }
        i = j + 1;
    }
    if !cut.iter().any(|c| c.3) {
        return as_is();
    }
    end_pieces(&e, line, of, &cut, g, left)
}

/// A dormer's end line as [`above_roof`] reads the roof beside it.
#[derive(Clone, Copy)]
struct EndLine<'a, 'b> {
    a: [f64; 3],
    b: [f64; 3],
    /// Its ends in plan, and its length there.
    p: V2,
    q: V2,
    len: f64,
    /// `SIDE_PROBE` square to it, away from the dormer's face.
    away: V2,
    /// The dormer.
    part: usize,
    under: &'b [Under<'a>],
    solids: &'b [Solid<'a>],
    bare: &'b [Under<'a>],
}

impl EndLine<'_, '_> {
    /// The point `u` (0 to 1) along the line.
    fn at(&self, u: f64) -> [f64; 3] {
        let (a, b) = (self.a, self.b);
        [
            a[0] + (b[0] - a[0]) * u,
            a[1] + (b[1] - a[1]) * u,
            a[2] + (b[2] - a[2]) * u,
        ]
    }
}

/// Which faces of `under`, and of `bare`, come near the end line, and how
/// many of `under`.
#[derive(Clone, Copy)]
struct NearFaces<'n> {
    under: &'n [bool],
    bare: &'n [bool],
    count: usize,
}

/// A stretch of an end line: from, to, the plane under it, raised.
type Stretch = (f64, f64, Option<[f64; 3]>, bool);

/// Where along the end line `e` the roof under it may change (0 to 1,
/// sorted), and which faces of `under`, then of `bare`, come near it.
fn breaks_of(e: &EndLine<'_, '_>, reach_of: &[[f64; 4]]) -> (Vec<f64>, Vec<bool>) {
    use crate::predicates::DRAWN_EPS;
    let EndLine {
        a,
        b,
        p,
        q,
        len,
        away,
        part,
        under,
        solids,
        bare,
    } = *e;
    let at = |u: f64| e.at(u);
    // Where the line crosses a side of a face under it in plan, and where
    // a corner of such a face lies on it within the band beside it where
    // the roof under it is read: a face the join cut along the line has
    // its corners there, where a crossing is a matter of rounding (a
    // stretch over another dormer's face was read on the house's plane in
    // one pose).
    let mut breaks = vec![0.0, 1.0];
    // Which faces of `under`, then of `bare`, come within `reach` of the
    // line in plan (by their bounds, read on the corners visited here):
    // only those can lie beside it where the roof under it is read, so
    // only those are asked for a face's extent along it, not every piece
    // of the roof (500 dormers on one roof, INP-004).
    let steps = (DRAWN_EPS / SIDE_PROBE / 5.0).ceil().max(1.0);
    let reach = SIDE_PROBE * (1.0 + 5.0 * steps) + DRAWN_EPS;
    let (lo_x, hi_x) = (p.x.min(q.x) - reach, p.x.max(q.x) + reach);
    let (lo_y, hi_y) = (p.y.min(q.y) - reach, p.y.max(q.y) + reach);
    let mut near = vec![false; under.len() + bare.len()];
    let sides = under
        .iter()
        .chain(bare)
        .map(|(k, polygon, _)| (*k, *polygon))
        .chain(solids.iter().map(|(k, walls, _, _)| (*k, walls.as_slice())));
    // A face whose grown box (`face_reach`) lies farther than twice
    // `reach` and 1e-3 of the line's length from the line's box has no
    // break on it and is not near it.
    let beyond = 2.0 * reach + 1e-3 * len;
    for (i, (k, polygon)) in sides.enumerate() {
        if k == part {
            continue;
        }
        crate::work::tick(1);
        if reach_of.get(i).is_some_and(|m| {
            m[0] > p.x.max(q.x) + beyond
                || m[1] < p.x.min(q.x) - beyond
                || m[2] > p.y.max(q.y) + beyond
                || m[3] < p.y.min(q.y) - beyond
        }) {
            continue;
        }
        let n = polygon.len();
        crate::work::tick(n);
        let mut bounds = [
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
        ];
        for c in polygon.iter() {
            bounds = [
                bounds[0].min(c[0]),
                bounds[1].max(c[0]),
                bounds[2].min(c[1]),
                bounds[3].max(c[1]),
            ];
            let c = V2::new(c[0], c[1]) - p;
            let r = q - p;
            let u = c.dot(r) / (len * len);
            if u > 0.0 && u < 1.0 && r.cross(c).abs() <= 2.0 * SIDE_PROBE * len {
                breaks.push(u);
            }
        }
        for i in 0..n {
            let (c, e) = (polygon[i], polygon[(i + 1) % n]);
            let (c, e) = (V2::new(c[0], c[1]), V2::new(e[0], e[1]));
            let (r, sd) = (q - p, e - c);
            let den = r.cross(sd);
            if den.abs() <= CROSS_EPS * (r.len() * sd.len()).max(1e-300) {
                continue;
            }
            let u = (c - p).cross(sd) / den;
            let v = (c - p).cross(r) / den;
            // Where the line passes a corner of the face, the crossing is
            // on the side within a length, not within a share of the side:
            // a short side was missed in one pose and found in another
            // (harness seed 6133).
            let slack = ALONG_EPS.max(MARKER_EPS / sd.len());
            if u > 0.0 && u < 1.0 && (-slack..=1.0 + slack).contains(&v) {
                breaks.push(u);
            }
        }
        if let Some(near) = near.get_mut(i) {
            *near =
                bounds[0] <= hi_x && bounds[1] >= lo_x && bounds[2] <= hi_y && bounds[3] >= lo_y;
        }
    }
    // Where the line passes through the plane of a face beside it, so that
    // on each stretch every face lies wholly above or wholly below it.
    for (k, polygon, pl) in under.iter().chain(bare) {
        if *k == part {
            continue;
        }
        crate::work::tick(1);
        let g = |v: [f64; 3]| v[2] - (pl[0] * v[0] + pl[1] * v[1] + pl[2]);
        let (g0, g1) = (g(a), g(b));
        if (g0 > 0.0) == (g1 > 0.0) || g0 == g1 {
            continue;
        }
        let u = g0 / (g0 - g1);
        let m = at(u);
        if u > 0.0 && u < 1.0 && inside_plan(polygon, V2::new(m[0] + away.x, m[1] + away.y)) {
            breaks.push(u);
        }
    }
    breaks.sort_by(f64::total_cmp);
    breaks.dedup_by(|x, y| (*x - *y).abs() <= NOISE_EPS);
    (breaks, near)
}

/// Whether the planes `a` and `b`, or none, are one under `e` from `u0` to `u1`: one
/// gradient, and one height at both ends (MODEL-011, MODEL-013). Two that only meet
/// in the line, as on a hip under it, are not.
fn one_plane_along(
    e: &EndLine<'_, '_>,
    (a, b): (Option<[f64; 3]>, Option<[f64; 3]>),
    u0: f64,
    u1: f64,
) -> bool {
    use crate::predicates::{PARALLEL_EPS, SURFACE_EPS};
    let (Some(a), Some(b)) = (a, b) else {
        return a.is_none() && b.is_none();
    };
    let as_high = |u: f64| (roof_at(e, a, u)[2] - roof_at(e, b, u)[2]).abs() <= SURFACE_EPS;
    (a[0] - b[0]).hypot(a[1] - b[1]) <= PARALLEL_EPS && as_high(u0) && as_high(u1)
}

/// The stretches of the end line `e` between its `breaks`, each with the
/// plane under it and whether it lies above it.
fn stretches(e: &EndLine<'_, '_>, nf: &NearFaces<'_>, breaks: &[f64]) -> Vec<Stretch> {
    let at = |u: f64| e.at(u);
    // Between two breaks over one plane nothing changes: a line that lies in the
    // plane of a face beside it "passes through" that one wherever rounding says.
    let mut over: Vec<(f64, f64, Option<[f64; 3]>)> = Vec::new();
    for w in breaks.windows(2) {
        let pl = plane_under(e, nf, w[0], w[1]);
        match over.last_mut() {
            Some(last) if one_plane_along(e, (last.2, pl), last.0, w[1]) => last.1 = w[1],
            _ => over.push((w[0], w[1], pl)),
        }
    }
    // Stretches: (from, to, plane under, raised).
    let mut cut: Vec<(f64, f64, Option<[f64; 3]>, bool)> = Vec::new();
    for (u0, u1, pl) in over {
        let h = |u: f64| pl.map_or(f64::NEG_INFINITY, |pl| at(u)[2] - roof_at(e, pl, u)[2]);
        let (h0, h1) = (h(u0), h(u1));
        if h0.is_finite() && h1.is_finite() && (h0 > SNAP_EPS) != (h1 > SNAP_EPS) {
            // Where it comes off the roof: the height through 0.
            let um = (u0 + (u1 - u0) * (-h0 / (h1 - h0)).clamp(0.0, 1.0)).clamp(u0, u1);
            cut.push((u0, um, pl, h0 > SNAP_EPS));
            cut.push((um, u1, pl, h1 > SNAP_EPS));
        } else {
            let hm = h((u0 + u1) / 2.0);
            cut.push((u0, u1, pl, hm > SNAP_EPS));
        }
    }
    cut
}

/// The stretches of the end line `e` (`line`, in the join's pieces `of`)
/// as [`above_roof`] gives them: on the roof the join's pieces, raised the
/// end of the dormer's face (plane `g`, on the `left` side of the line) with
/// its upright face.
fn end_pieces(
    el: &EndLine<'_, '_>,
    line: &crate::Line,
    of: &[crate::Line],
    cut: &[Stretch],
    g: [f64; 3],
    left: bool,
) -> Vec<EndPiece> {
    let EndLine { a, b, len, .. } = *el;
    let at = |u: f64| el.at(u);
    let mut out = Vec::new();
    let mut i = 0;
    while i < cut.len() {
        let raised = cut[i].3;
        let mut j = i;
        while j + 1 < cut.len() && cut[j + 1].3 == raised {
            j += 1;
        }
        let (u0, u1) = (cut[i].0, cut[j].1);
        let (s, e) = (at(u0), at(u1));
        if !raised {
            // On the roof: the join's pieces there, each as it named it.
            let r = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let rr = r[0] * r[0] + r[1] * r[1] + r[2] * r[2];
            let u_of = |v: [f64; 3]| {
                ((v[0] - a[0]) * r[0] + (v[1] - a[1]) * r[1] + (v[2] - a[2]) * r[2]) / rr
            };
            if of.is_empty() {
                out.push((
                    crate::Line {
                        a: s,
                        b: e,
                        ..line.clone()
                    },
                    None,
                    0.0,
                    Vec::new(),
                ));
            }
            for l in of {
                let (p0, p1) = (u_of(l.a), u_of(l.b));
                let (lo, hi) = (p0.min(p1).max(u0), p0.max(p1).min(u1));
                if (hi - lo) * len > crate::predicates::POINT_EPS {
                    let (x, y) = if p0 <= p1 { (lo, hi) } else { (hi, lo) };
                    out.push((
                        crate::Line {
                            a: at(x),
                            b: at(y),
                            ..l.clone()
                        },
                        None,
                        0.0,
                        Vec::new(),
                    ));
                }
            }
        } else {
            let (fa, fb) = if left { (s, e) } else { (e, s) };
            let kind = edge_kind(V2::new(g[0], g[1]), fa, fb);
            // The upright face from the line down to the roof, along the
            // breaks between.
            let mut gable = vec![s, e];
            let mut high = 0.0f64;
            let mut over: Vec<Raised> = Vec::new();
            for k in (i..=j).rev() {
                let (c0, c1, pl, _) = cut[k];
                if let Some(pl) = pl {
                    let (r1, r0) = (roof_at(el, pl, c1), roof_at(el, pl, c0));
                    high = high.max(at(c1)[2] - r1[2]).max(at(c0)[2] - r0[2]);
                    over.push((at(c0), at(c1), at(c0)[2] - r0[2], at(c1)[2] - r1[2]));
                    for r in [r1, r0] {
                        if gable.last().is_none_or(|x: &[f64; 3]| {
                            (x[0] - r[0]).hypot(x[1] - r[1]).hypot(x[2] - r[2]) > MARKER_EPS
                        }) {
                            gable.push(r);
                        }
                    }
                }
            }
            out.push((
                crate::Line {
                    kind,
                    a: fa,
                    b: fb,
                    walls: [line.walls[0], None],
                },
                (gable.len() >= 3).then_some(gable),
                high,
                over,
            ));
        }
        i = j + 1;
    }
    out
}

// The extent along the line of the face of part `k` in the plane `pl`
// among `faces`: where it lies beside the line, on the line `far`
// times `SIDE_PROBE` beside it, in the run through `um`, every piece
// of that face together (the join cuts a face into pieces by the
// pose); not the projection of the whole face, which reaches where
// another face lies beside the line. `of`: the faces and which of
// them come near the line (above); the others lie nowhere beside it.
fn extent(
    e: &EndLine<'_, '_>,
    of: (&[Under<'_>], &[bool]),
    k: usize,
    pl: &[f64; 3],
    far: f64,
    um: f64,
) -> (f64, f64) {
    use crate::predicates::SURFACE_EPS;
    let EndLine {
        a,
        b,
        p,
        q,
        len,
        away,
        ..
    } = *e;
    let (faces, near) = of;
    let (p0, r) = (p + away * far, q - p);
    let same = |o: &[f64; 3]| {
        [a, b].iter().all(|v| {
            ((o[0] - pl[0]) * v[0] + (o[1] - pl[1]) * v[1] + o[2] - pl[2]).abs() <= SURFACE_EPS
        })
    };
    let mut runs: Vec<(f64, f64)> = Vec::new();
    for ((kk, polygon, opl), _) in faces.iter().zip(near).filter(|(_, n)| **n) {
        if *kk != k || !same(opl) {
            continue;
        }
        let n = polygon.len();
        crate::work::tick(n);
        let mut us = Vec::new();
        for i in 0..n {
            let (c, e) = (polygon[i], polygon[(i + 1) % n]);
            let (c, sd) = (V2::new(c[0], c[1]), V2::new(e[0] - c[0], e[1] - c[1]));
            let den = r.cross(sd);
            if den.abs() <= CROSS_EPS * (r.len() * sd.len()).max(1e-300) {
                continue;
            }
            let v = (c - p0).cross(r) / den;
            if (0.0..=1.0).contains(&v) {
                us.push((c - p0).cross(sd) / den);
            }
        }
        us.sort_by(f64::total_cmp);
        for w in us.windows(2) {
            let m = p0 + r * ((w[0] + w[1]) / 2.0);
            if w[1] > w[0] && inside_plan(polygon, V2::new(m.x, m.y)) {
                runs.push((w[0], w[1]));
            }
        }
    }
    // The run through `um`, pieces meeting within `MARKER_EPS` one.
    let gap = MARKER_EPS / len;
    let (mut lo, mut hi) = (um, um);
    let mut grown = true;
    while grown {
        grown = false;
        runs.retain(|&(r0, r1)| {
            let joins = r0 <= hi + gap && r1 >= lo - gap;
            if joins {
                (lo, hi) = (lo.min(r0), hi.max(r1));
                grown = true;
            }
            !joins
        });
    }
    (lo.max(0.0), hi.min(1.0))
}

// How far the plane `pl` rises above the line over the whole of the
// stretch it lies above it in a row, within its face's extent `ext`
// along the line (0 to 1; the plane is linear along the line, so
// greatest at one of its ends), where it lies above the stretch from
// `u0` to `u1`; else how far above it there (0 or less).
fn over_by(e: &EndLine<'_, '_>, pl: &[f64; 3], u0: f64, u1: f64, ext: (f64, f64)) -> f64 {
    use crate::predicates::SURFACE_EPS;
    let at = |u: f64| e.at(u);
    let g = |u: f64| {
        let v = at(u);
        pl[0] * v[0] + pl[1] * v[1] + pl[2] - v[2]
    };
    let (g0, g1) = (g(u0), g(u1));
    if g0.max(g1) <= SURFACE_EPS {
        return g0.max(g1);
    }
    let (e0, e1) = (g(0.0), g(1.0));
    // Where it passes through the line, if it does.
    let c = if (e0 > 0.0) != (e1 > 0.0) {
        e0 / (e0 - e1)
    } else {
        f64::NAN
    };
    let (lo, hi) = if c.is_nan() {
        (0.0, 1.0)
    } else if e0 > 0.0 {
        (0.0, c)
    } else {
        (c, 1.0)
    };
    // Within the face's extent along the line.
    let (lo, hi) = (lo.max(ext.0).min(u0), hi.min(ext.1).max(u1));
    g(lo).max(g(hi)).max(g0).max(g1)
}

// The plane of the highest face of `faces` (with which of them come near
// the line) under the stretch from `u0` to `u1`, read `far` times
// `SIDE_PROBE` beside its middle ([`read`]).
fn highest_on(
    e: &EndLine<'_, '_>,
    (faces, near): (&[Under<'_>], &[bool]),
    u0: f64,
    u1: f64,
    far: f64,
) -> Option<[f64; 3]> {
    use crate::predicates::{DRAWN_EPS, SURFACE_EPS};
    let m = e.at((u0 + u1) / 2.0);
    let pt = V2::new(m[0] + e.away.x * far, m[1] + e.away.y * far);
    let z = |pl: &[f64; 3]| pl[0] * m[0] + pl[1] * m[1] + pl[2];
    faces
        .iter()
        .zip(near)
        .filter(|(_, n)| **n)
        .map(|(f, _)| f)
        .filter(|(k, polygon, pl)| {
            *k != e.part && inside_plan(polygon, pt) && {
                let ext = extent(e, (faces, near), *k, pl, far, (u0 + u1) / 2.0);
                over_by(e, pl, u0, u1, ext) <= DRAWN_EPS + SURFACE_EPS
            }
        })
        .map(|(_, _, pl)| *pl)
        .max_by(|x, y| z(x).total_cmp(&z(y)))
}

// The height above the roof along each stretch between breaks, linear
// in the plane of the highest face under it. A face is under the
// stretch where it lies below it or no more than `DRAWN_EPS` above it
// at both its ends (the roof the end lies on); one that rises more
// than `DRAWN_EPS` above it (another dormer's overhang or face over
// it) is no roof under it (MODEL-020; decided: asked at the stretch's
// outermost points, never its middle). At `far` times `SIDE_PROBE`
// beside the stretch from `u0` to `u1`: `None` where nothing is there
// at all (a slot taken out), else the plane read.
fn read(
    e: &EndLine<'_, '_>,
    nf: &NearFaces<'_>,
    u0: f64,
    u1: f64,
    far: f64,
) -> Option<Option<[f64; 3]>> {
    use crate::predicates::{DRAWN_EPS, SURFACE_EPS};
    let EndLine {
        away,
        part,
        under,
        solids,
        bare,
        ..
    } = *e;
    let NearFaces {
        under: near_under,
        bare: near_bare,
        count: near_count,
    } = *nf;
    let at = |u: f64| e.at(u);
    crate::work::tick(1 + near_count);
    let m = at((u0 + u1) / 2.0);
    let pt = V2::new(m[0] + away.x * far, m[1] + away.y * far);
    let z = |pl: &[f64; 3]| pl[0] * m[0] + pl[1] * m[1] + pl[2];
    let below = |pl: &[f64; 3]| over_by(e, pl, u0, u1, (0.0, 1.0)) <= DRAWN_EPS + SURFACE_EPS;
    let highest = |x: &[f64; 3], y: &[f64; 3]| z(x).total_cmp(&z(y));
    if let Some(pl) = highest_on(e, (under, near_under), u0, u1, far) {
        return Some(Some(pl));
    }
    // Nothing built there: inside another dormer's solid, where its
    // roof (taken alone, above its host) stands over the end by more
    // than `DRAWN_EPS`, the plane that dormer stands on; where its roof
    // is one surface with the end (the dormers share it), what lies
    // under that roof: the other dormers' roofs taken alone and the
    // buildings' faces without dormers; elsewhere (a slot taken out)
    // the buildings' faces.
    crate::work::tick(solids.len());
    let alone = |k: usize, roof: &Roof, plane: &[f64; 3]| {
        roof.faces
            .iter()
            .filter(|f| inside_plan(&f.polygon, pt))
            .filter_map(|f| piece_plane(&f.polygon))
            .filter(|fp| z(fp) > z(plane) + SURFACE_EPS)
            .map(|fp| (k, fp))
            .collect::<Vec<_>>()
    };
    let (mut over, mut shared) = (false, Vec::new());
    let mut host: Option<[f64; 3]> = None;
    for (k, walls, roof, plane) in solids {
        if *k == part || !inside_plan(walls, pt) {
            continue;
        }
        let Some(top) = alone(*k, roof, plane)
            .into_iter()
            .map(|(_, fp)| z(&fp))
            .max_by(f64::total_cmp)
        else {
            continue;
        };
        if top > m[2] + DRAWN_EPS + SURFACE_EPS {
            over = true;
            if below(plane) && host.is_none_or(|h| highest(plane, &h).is_gt()) {
                host = Some(*plane);
            }
        } else if top >= m[2] - DRAWN_EPS - SURFACE_EPS {
            shared.push(*k);
        }
    }
    if over {
        return Some(host);
    }
    if shared.is_empty() {
        return None;
    }
    let pl = solids
        .iter()
        .filter(|(k, walls, _, _)| *k != part && !shared.contains(k) && inside_plan(walls, pt))
        .flat_map(|(k, _, roof, plane)| alone(*k, roof, plane))
        .map(|(_, fp)| fp)
        .filter(below)
        .chain(highest_on(e, (bare, near_bare), u0, u1, far))
        .max_by(highest);
    Some(pl)
}

// The roof under the end: beside it, or across a slot narrower than
// `DRAWN_EPS` taken out beside it, the roof beyond (a slot is no
// roof); nothing where nothing is there. A hip, valley or ridge under the
// end lies elsewhere along it beside the line than on it, so a short
// stretch next to one is read nearer to the line than `SIDE_PROBE` first,
// by its own length: which stretches there are depends on how the join cut
// the faces and so on the pose (MODEL-012).
fn plane_under(e: &EndLine<'_, '_>, nf: &NearFaces<'_>, u0: f64, u1: f64) -> Option<[f64; 3]> {
    use crate::predicates::DRAWN_EPS;
    let long = (u1 - u0) * e.len;
    let nearer = long * SHORT_SHARE / SIDE_PROBE;
    if nearer < 1.0 && long > MARKER_EPS {
        crate::work::tick(1 + nf.count);
        let there = highest_on(e, (e.under, nf.under), u0, u1, nearer);
        if there.is_some() {
            return there;
        }
    }
    let steps = (DRAWN_EPS / SIDE_PROBE / 5.0).ceil().max(1.0) as usize;
    (0..=steps)
        .map(|k| 1.0 + 5.0 * k as f64)
        .find_map(|far| read(e, nf, u0, u1, far))
        .flatten()
}

/// The point `u` along the end line `e` on the plane `pl`.
fn roof_at(e: &EndLine<'_, '_>, pl: [f64; 3], u: f64) -> [f64; 3] {
    let m = e.at(u);
    [m[0], m[1], pl[0] * m[0] + pl[1] * m[1] + pl[2]]
}

/// Where the faces of a dormer's roof `roof` end on its host plane `host`:
/// in each face, the stretch of the line in which its plane meets the host
/// between the face's sides, where the face stands above the host on one
/// side of it.
pub fn ends_on_host(roof: &Roof, host: [f64; 3]) -> Vec<([f64; 3], [f64; 3])> {
    roof.faces
        .iter()
        .flat_map(|f| face_ends_on_host(&f.polygon, host))
        .collect()
}

/// Where the face `polygon` of a dormer's roof ends on its host plane
/// `host` ([`ends_on_host`]).
pub fn face_ends_on_host(polygon: &[[f64; 3]], host: [f64; 3]) -> Vec<([f64; 3], [f64; 3])> {
    let g = |v: &[f64; 3]| v[2] - (host[0] * v[0] + host[1] * v[1] + host[2]);
    let mut out = Vec::new();
    let n = polygon.len();
    crate::work::tick(n);
    let mut at: Vec<[f64; 3]> = Vec::new();
    for i in 0..n {
        let (p, q) = (polygon[i], polygon[(i + 1) % n]);
        let (gp, gq) = (g(&p), g(&q));
        if gp.abs() <= SNAP_EPS {
            at.push(p);
        } else if gq.abs() > SNAP_EPS && (gp > 0.0) != (gq > 0.0) {
            let w = gp / (gp - gq);
            at.push([
                p[0] + (q[0] - p[0]) * w,
                p[1] + (q[1] - p[1]) * w,
                p[2] + (q[2] - p[2]) * w,
            ]);
        }
    }
    if at.len() < 2 || !polygon.iter().any(|v| g(v) > SNAP_EPS) {
        return out;
    }
    // Along the line, in pairs.
    let d = [at[1][0] - at[0][0], at[1][1] - at[0][1]];
    let key = |v: &[f64; 3]| v[0] * d[0] + v[1] * d[1];
    at.sort_by(|x, y| key(x).total_cmp(&key(y)));
    at.dedup_by(|x, y| (x[0] - y[0]).hypot(x[1] - y[1]) <= SNAP_EPS);
    for w in at.chunks(2) {
        if let [x, y] = w {
            out.push((*x, *y));
        }
    }
    out
}

/// The stretch (0 to 1 along `a`) that the line `o` shares with the line
/// `a`: within `DRAWN_EPS` of it in plan and in height at both ends of
/// what they have side by side, longer than `DRAWN_EPS`.
pub fn shared_stretch(a: ([f64; 3], [f64; 3]), o: ([f64; 3], [f64; 3])) -> Option<(f64, f64)> {
    use crate::predicates::{DRAWN_EPS, SURFACE_EPS};
    let tol = DRAWN_EPS + SURFACE_EPS;
    let d = [a.1[0] - a.0[0], a.1[1] - a.0[1], a.1[2] - a.0[2]];
    let dd = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
    if dd.is_nan() || dd <= 0.0 {
        return None;
    }
    let t = |v: [f64; 3]| {
        ((v[0] - a.0[0]) * d[0] + (v[1] - a.0[1]) * d[1] + (v[2] - a.0[2]) * d[2]) / dd
    };
    let (t0, t1) = (t(o.0), t(o.1));
    let (lo, hi) = (t0.min(t1).max(0.0), t0.max(t1).min(1.0));
    if (hi - lo) * dd.sqrt() <= tol {
        return None;
    }
    // How far the point of `a` at `s` lies from `o`, in plan and in height.
    let e = [o.1[0] - o.0[0], o.1[1] - o.0[1]];
    let ee = e[0] * e[0] + e[1] * e[1];
    let apart = |s: f64| {
        let p = [a.0[0] + d[0] * s, a.0[1] + d[1] * s, a.0[2] + d[2] * s];
        let w = if ee > 0.0 {
            (((p[0] - o.0[0]) * e[0] + (p[1] - o.0[1]) * e[1]) / ee).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let q = [
            o.0[0] + e[0] * w,
            o.0[1] + e[1] * w,
            o.0[2] + (o.1[2] - o.0[2]) * w,
        ];
        (p[0] - q[0]).hypot(p[1] - q[1]) > tol || (p[2] - q[2]).abs() > tol
    };
    (!apart(lo) && !apart(hi)).then_some((lo, hi))
}

/// Of `lines` (part, line, whether it is a dormer's end line as named
/// over the roof), a dormer's end named an eave and an eave of another
/// part that lie on each other as drawn and face each other are one
/// gutter (MODEL-018: two eaves within `DRAWN_EPS` of each other over more
/// than `DRAWN_EPS`, facing each other, are one gutter; MODEL-020: the end
/// is named before lines are paired). The join pairs the lines it names;
/// an end is named after it, so its pairs are found here, the same way:
/// within `DRAWN_EPS` in space at both ends of the stretch both have, what
/// is left beyond it no more than `DRAWN_EPS` going with it, the gutter the
/// first part's line over that stretch. Facing: the roof of each lies on
/// the other side of the line (read in `pieces` beside its middle).
pub fn facing_ends_as_gutters(
    lines: Vec<(usize, crate::Line, bool)>,
    pieces: &[crate::Piece],
) -> Vec<(usize, crate::Line)> {
    use crate::predicates::{DRAWN_EPS, SURFACE_EPS};
    let tol = DRAWN_EPS + SURFACE_EPS;
    let eave = |l: &crate::Line| l.kind == K::Eave;
    // The dormers' ends named eaves, and those named gutters already (a
    // gutter the end makes over a slot: the eave across it is the same
    // gutter).
    let ends: Vec<usize> = (0..lines.len())
        .filter(|&i| lines[i].2 && matches!(lines[i].1.kind, K::Eave | K::Gutter))
        .collect();
    // Where `v` lies along `l` (0 to 1) and whether it is within `tol` of
    // its line in plan and in height, as a slot is asked (MODEL-018).
    let along = |l: &crate::Line, v: [f64; 3]| {
        let d = [l.b[0] - l.a[0], l.b[1] - l.a[1], l.b[2] - l.a[2]];
        let l2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
        let w = [v[0] - l.a[0], v[1] - l.a[1], v[2] - l.a[2]];
        let t = (w[0] * d[0] + w[1] * d[1] + w[2] * d[2]) / l2;
        let r = [w[0] - t * d[0], w[1] - t * d[1], w[2] - t * d[2]];
        (t, r[0].hypot(r[1]) <= tol && r[2].abs() <= tol)
    };
    let point = |l: &crate::Line, t: f64| {
        [
            l.a[0] + (l.b[0] - l.a[0]) * t,
            l.a[1] + (l.b[1] - l.a[1]) * t,
            l.a[2] + (l.b[2] - l.a[2]) * t,
        ]
    };
    // The stretch of `x` (0 to 1) that `y` lies on within `tol`, longer
    // than `DRAWN_EPS`, with what is left of `x` beyond it no more than
    // `DRAWN_EPS` going with it.
    let near = |x: &crate::Line, y: &crate::Line| -> Option<(f64, f64)> {
        let len = x.length();
        if len.is_nan() || len <= DRAWN_EPS {
            return None;
        }
        let ((s, _), (t, _)) = (along(x, y.a), along(x, y.b));
        let (lo, hi) = (s.min(t).max(0.0), s.max(t).min(1.0));
        if (hi - lo) * len <= DRAWN_EPS || !along(y, point(x, lo)).1 || !along(y, point(x, hi)).1 {
            return None;
        }
        Some((
            if lo * len <= DRAWN_EPS { 0.0 } else { lo },
            if (1.0 - hi) * len <= DRAWN_EPS {
                1.0
            } else {
                hi
            },
        ))
    };
    // The side of `l`, seen along `u` in plan, its part's roof lies on.
    let side = |part: usize, l: &crate::Line, u: V2| -> Option<bool> {
        let m = point(l, 0.5);
        let off = u.left() * SIDE_PROBE;
        [(true, 1.0), (false, -1.0)]
            .into_iter()
            .find_map(|(left, sign)| {
                crate::work::tick(pieces.len());
                let pt = V2::new(m[0] + off.x * sign, m[1] + off.y * sign);
                pieces
                    .iter()
                    .any(|pc| pc.part == part && inside_plan(&pc.polygon, pt))
                    .then_some(left)
            })
    };
    let n = lines.len();
    let mut cut: Vec<Vec<(f64, f64)>> = vec![Vec::new(); n];
    let mut gutters: Vec<(usize, crate::Line)> = Vec::new();
    for &i in &ends {
        for j in 0..n {
            crate::work::tick(1);
            let ((pi, li, _), (pj, lj, ej)) = (&lines[i], &lines[j]);
            // Every pair once; of one part none (MODEL-010: its own).
            if j == i || pi == pj || !eave(lj) || (*ej && j < i) {
                continue;
            }
            let (Some((lo, hi)), Some((blo, bhi))) = (near(li, lj), near(lj, li)) else {
                continue;
            };
            let Some(u) = V2::new(li.b[0] - li.a[0], li.b[1] - li.a[1]).unit() else {
                continue;
            };
            match (side(*pi, li, u), side(*pj, lj, u)) {
                (Some(x), Some(y)) if x != y => {}
                _ => continue,
            }
            cut[j].push((blo, bhi));
            if li.kind == K::Gutter {
                // The end is the gutter already.
                continue;
            }
            cut[i].push((lo, hi));
            let (first, l, (s, t)) = if pi <= pj {
                (*pi, li, (lo, hi))
            } else {
                (*pj, lj, (blo, bhi))
            };
            gutters.push((
                first,
                crate::Line {
                    kind: K::Gutter,
                    a: point(l, s),
                    b: point(l, t),
                    walls: l.walls,
                },
            ));
        }
    }
    // A gutter never has an eave on it, whatever the order the lines were
    // named in: an eave within `tol` of a gutter, as above, goes there.
    for j in 0..n {
        let (_, lj, _) = &lines[j];
        if !eave(lj) {
            continue;
        }
        let others = lines
            .iter()
            .enumerate()
            .filter(|(i, (_, l, _))| *i != j && l.kind == K::Gutter)
            .map(|(_, (_, l, _))| l)
            .chain(gutters.iter().map(|(_, l)| l));
        for g in others {
            crate::work::tick(1);
            if let (Some(on), Some(_)) = (near(lj, g), near(g, lj)) {
                cut[j].push(on);
            }
        }
    }
    let mut out = Vec::with_capacity(n + gutters.len());
    for ((part, line, _), mut c) in lines.into_iter().zip(cut) {
        if c.is_empty() {
            out.push((part, line));
            continue;
        }
        c.sort_by(|x, y| x.0.total_cmp(&y.0));
        let len = line.length();
        let mut at = 0.0f64;
        for (lo, hi) in c.into_iter().chain([(1.0, 1.0)]) {
            if (lo - at) * len > crate::predicates::POINT_EPS {
                out.push((
                    part,
                    crate::Line {
                        a: point(&line, at),
                        b: point(&line, lo),
                        ..line.clone()
                    },
                ));
            }
            at = at.max(hi);
        }
    }
    out.extend(gutters);
    out
}

/// Another dormer's walls as seen from a raised end: the corners of its closed part, its
/// host plane and its part number among the pieces.
pub type Wall3<'a> = (&'a [V2], [f64; 3], usize);

/// The stretches (0 to 1 along `line`, merged and sorted) where `top`, a
/// line in space, stands above `line` by more than `DRAWN_EPS`, within its
/// extent along it.
fn higher_stretch(line: &crate::Line, top: ([f64; 3], [f64; 3])) -> Option<(f64, f64)> {
    use crate::predicates::{DRAWN_EPS, SURFACE_EPS};
    let (a, b) = (line.a, line.b);
    let r = V2::new(b[0] - a[0], b[1] - a[1]);
    let rr = r.dot(r);
    if rr.is_nan() || rr <= 0.0 {
        return None;
    }
    let s_of = |v: [f64; 3]| (V2::new(v[0], v[1]) - V2::new(a[0], a[1])).dot(r) / rr;
    let (s0, s1) = (s_of(top.0), s_of(top.1));
    if (s1 - s0).abs() * rr.sqrt() <= MARKER_EPS {
        return None;
    }
    // Height of `top` above `line` at `s`, linear in `s`.
    let h = |s: f64| {
        let w = (s - s0) / (s1 - s0);
        let zt = top.0[2] + (top.1[2] - top.0[2]) * w;
        zt - (a[2] + (b[2] - a[2]) * s)
    };
    let (lo, hi) = (s0.min(s1).max(0.0), s0.max(s1).min(1.0));
    if hi <= lo {
        return None;
    }
    // Above by more than the tolerance somewhere (typed to it, every pose
    // answers alike), and then from where it is `DRAWN_EPS` above.
    if h(lo).max(h(hi)) <= DRAWN_EPS + SURFACE_EPS {
        return None;
    }
    let (hl, hh) = (h(lo) - DRAWN_EPS, h(hi) - DRAWN_EPS);
    match (hl > 0.0, hh > 0.0) {
        (true, true) => Some((lo, hi)),
        (false, false) => None,
        _ => {
            let m = lo + (hi - lo) * (hl / (hl - hh)).clamp(0.0, 1.0);
            if hl > 0.0 {
                Some((lo, m))
            } else {
                Some((m, hi))
            }
        }
    }
}

/// `line` (0 to 1) parted at the stretches `on` (sorted, apart): the
/// pieces between them as `line` is, the stretches named `kind`; a
/// stretch no longer than `DRAWN_EPS` goes with what lies beside it.
fn parted(line: &crate::Line, on: &[(f64, f64)], kind: K) -> Vec<crate::Line> {
    use crate::predicates::{DRAWN_EPS, POINT_EPS, SURFACE_EPS};
    let len = line.length();
    let at = |t: f64| {
        [
            line.a[0] + (line.b[0] - line.a[0]) * t,
            line.a[1] + (line.b[1] - line.a[1]) * t,
            line.a[2] + (line.b[2] - line.a[2]) * t,
        ]
    };
    let mut out = Vec::new();
    let mut from = 0.0f64;
    for &(lo, hi) in on {
        if (hi - lo) * len <= DRAWN_EPS + SURFACE_EPS {
            continue;
        }
        if (lo - from) * len > POINT_EPS {
            out.push(crate::Line {
                a: at(from),
                b: at(lo),
                ..line.clone()
            });
        }
        out.push(crate::Line {
            kind,
            a: at(lo),
            b: at(hi),
            ..line.clone()
        });
        from = hi;
    }
    if (1.0 - from) * len > POINT_EPS || out.is_empty() {
        out.push(crate::Line {
            a: at(from),
            b: at(1.0),
            ..line.clone()
        });
    }
    out
}

/// Stretches merged where they touch or overlap, sorted.
fn merged_stretches(mut s: Vec<(f64, f64)>) -> Vec<(f64, f64)> {
    s.sort_by(|x, y| x.0.total_cmp(&y.0));
    let mut out: Vec<(f64, f64)> = Vec::new();
    for (lo, hi) in s {
        match out.last_mut() {
            Some(last) if lo <= last.1 => last.1 = last.1.max(hi),
            _ => out.push((lo, hi)),
        }
    }
    out
}

/// A raised level end `line` of a dormer (an eave or a shed top, MODEL-020)
/// parted where it lies on the wall of another dormer (`walls`) that
/// stands above it by more than `DRAWN_EPS` (MODEL-018: a lower wall is no
/// wall): there a rear abutment (`WH`) where it is an eave, a front
/// abutment (`WV`) where it is a shed top. The wall: a wall of the other
/// dormer within `DRAWN_EPS` of the end in plan, standing on a host no
/// higher than the end, its top the edges of that dormer's roof as built
/// (`pieces`) along it.
pub fn on_walls(
    line: &crate::Line,
    walls: &[Wall3<'_>],
    pieces: &[crate::Piece],
) -> Vec<crate::Line> {
    use crate::predicates::{DRAWN_EPS, SURFACE_EPS};
    let tol = DRAWN_EPS + SURFACE_EPS;
    let (p, q) = (V2::new(line.a[0], line.a[1]), V2::new(line.b[0], line.b[1]));
    let Some(u) = (q - p).unit() else {
        return vec![line.clone()];
    };
    // How far `v` lies from the line through `x` along `d`, in plan.
    let off = |x: V2, d: V2, v: V2| d.cross(v - x).abs();
    let mut on: Vec<(f64, f64)> = Vec::new();
    for (part, host, k) in walls {
        let n = part.len();
        crate::work::tick(n);
        for i in 0..n {
            let (w0, w1) = (part[i], part[(i + 1) % n]);
            let (w0, w1) = (V2::new(w0.x, w0.y), V2::new(w1.x, w1.y));
            let Some(wu) = (w1 - w0).unit() else {
                continue;
            };
            let along = u.cross(wu).abs() <= crate::predicates::PARALLEL_EPS.sqrt();
            if !along || off(p, u, w0) > tol || off(p, u, w1) > tol {
                continue;
            }
            for pc in pieces.iter().filter(|pc| pc.part == *k) {
                let m = pc.polygon.len();
                crate::work::tick(m);
                for j in 0..m {
                    let (c, e) = (pc.polygon[j], pc.polygon[(j + 1) % m]);
                    let (c2, e2) = (V2::new(c[0], c[1]), V2::new(e[0], e[1]));
                    if off(w0, wu, c2) > SNAP_EPS || off(w0, wu, e2) > SNAP_EPS {
                        continue;
                    }
                    // Where the wall stands from its host below the end.
                    let g = |v: [f64; 3]| v[2] - (host[0] * v[0] + host[1] * v[1] + host[2]) + tol;
                    let (g0, g1) = (g(line.a), g(line.b));
                    let (f0, f1) = match (g0 >= 0.0, g1 >= 0.0) {
                        (true, true) => (0.0, 1.0),
                        (false, false) => continue,
                        (true, false) => (0.0, g0 / (g0 - g1)),
                        (false, true) => (g0 / (g0 - g1), 1.0),
                    };
                    if let Some((lo, hi)) = higher_stretch(line, (c, e)) {
                        let (lo, hi) = (lo.max(f0), hi.min(f1));
                        if hi > lo {
                            on.push((lo, hi));
                        }
                    }
                }
            }
        }
    }
    if on.is_empty() {
        return vec![line.clone()];
    }
    let kind = if line.kind == K::Eave {
        K::WallRear
    } else {
        K::WallFront
    };
    parted(line, &merged_stretches(on), kind)
}

/// Of `lines` (part, line, whether it is a dormer's end line as named over
/// the roof), the verges of other parts against an upright face under a
/// raised end (`faces`: the end's part, the end line, the face) parted
/// where that face stands above them by more than `DRAWN_EPS`: a sloped
/// wall abutment (`WS`) there (MODEL-018: a plane running into an upright
/// face; a lower face is no wall). Against the face: within `DRAWN_EPS` of
/// the end line in plan, at or above the roof the face stands on.
pub fn against_faces(
    lines: Vec<(usize, crate::Line, bool)>,
    faces: &[(usize, crate::Line, Vec<[f64; 3]>)],
) -> Vec<(usize, crate::Line, bool)> {
    use crate::predicates::{DRAWN_EPS, SURFACE_EPS};
    if faces.is_empty() {
        return lines;
    }
    let tol = DRAWN_EPS + SURFACE_EPS;
    let mut out = Vec::with_capacity(lines.len());
    for (part, line, end) in lines {
        if end || !matches!(line.kind, K::VergeLeft | K::VergeRight | K::VergeOblique) {
            out.push((part, line, end));
            continue;
        }
        let mut on: Vec<(f64, f64)> = Vec::new();
        for (k, top, face) in faces {
            crate::work::tick(face.len());
            if *k == part {
                continue;
            }
            let (p, q) = (V2::new(top.a[0], top.a[1]), V2::new(top.b[0], top.b[1]));
            let Some(u) = (q - p).unit() else {
                continue;
            };
            let (a, b) = (V2::new(line.a[0], line.a[1]), V2::new(line.b[0], line.b[1]));
            // Along the face: near it at both ends and running with it (a
            // short verge crossing it near the face is not against it).
            let along = (b - a)
                .unit()
                .is_some_and(|w| u.cross(w).abs() <= crate::predicates::PARALLEL_EPS.sqrt());
            if !along || u.cross(a - p).abs() > tol || u.cross(b - p).abs() > tol {
                continue;
            }
            // The end above the verge: the stretch of the verge (0 to 1)
            // where the end stands more than `DRAWN_EPS` above it.
            let Some((lo, hi)) = higher_stretch(&line, (top.a, top.b)) else {
                continue;
            };
            // Of it, where the verge is no lower than the roof the face
            // stands on (its foot, the face's lower edge).
            let bottom = |t: f64| {
                let v = [
                    line.a[0] + (line.b[0] - line.a[0]) * t,
                    line.a[1] + (line.b[1] - line.a[1]) * t,
                ];
                let s = (V2::new(v[0], v[1]) - p).dot(u);
                // The lower edge: from the end's far point down along the
                // roof back up to its near one.
                face.iter()
                    .skip(1)
                    .zip(face.iter().skip(2).chain(face.first()))
                    .find_map(|(x, y)| {
                        let (sx, sy) = (
                            (V2::new(x[0], x[1]) - p).dot(u),
                            (V2::new(y[0], y[1]) - p).dot(u),
                        );
                        let (l, h) = (sx.min(sy), sx.max(sy));
                        (s >= l - tol && s <= h + tol && h > l)
                            .then(|| x[2] + (y[2] - x[2]) * ((s - sx) / (sy - sx)).clamp(0.0, 1.0))
                    })
            };
            let z = |t: f64| line.a[2] + (line.b[2] - line.a[2]) * t;
            let m = (lo + hi) / 2.0;
            if bottom(m).is_some_and(|zb| z(m) >= zb - tol) {
                on.push((lo, hi));
            }
        }
        if on.is_empty() {
            out.push((part, line, end));
        } else {
            for l in parted(&line, &merged_stretches(on), K::WallValley) {
                out.push((part, l, end));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::predicates::DRAWN_EPS;

    /// Skipping the faces whose boxes lie far from a dormer's end line
    /// (`face_reach`, P3) and reading the roof beside it only on the faces
    /// near it (P3) give what reading every face gives: faces beside the
    /// line and beyond its end at the margins of both, above and below
    /// the roof read under it.
    #[test]
    fn above_roof_reads_every_face_that_matters() {
        let steps = (DRAWN_EPS / SIDE_PROBE / 5.0).ceil().max(1.0);
        let reach = SIDE_PROBE * (1.0 + 5.0 * steps) + DRAWN_EPS;
        let line = crate::Line {
            kind: K::Valley,
            a: [0.0, 0.0, 0.0],
            b: [1.0, 0.0, 0.0],
            walls: [None, None],
        };
        // The dormer's own face, on the left of the line, rising from it.
        let pieces = [crate::Piece {
            part: 9,
            face: 0,
            polygon: vec![
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [1.0, 1.0, 1.0],
                [0.0, 1.0, 1.0],
            ],
            area: 0.0,
        }];
        let square = |x0: f64, x1: f64, y0: f64, y1: f64, z: f64| {
            vec![[x0, y0, z], [x1, y0, z], [x1, y1, z], [x0, y1, z]]
        };
        let base = square(-1.0, 2.0, -3.0, 0.0, -0.5);
        let (mut raised, mut on_roof) = (false, false);
        for &d in &[
            0.5 * SIDE_PROBE,
            3.0 * SIDE_PROBE,
            reach - DRAWN_EPS - 1e-9,
            reach - 1e-9,
            reach,
            reach + 1e-9,
            2.0 * reach,
            2.0 * reach + 1e-3 + 1e-9,
        ] {
            for z in [-0.2, -0.5 + 0.5 * DRAWN_EPS, 0.0, 0.5] {
                // Beside the line on the side away from the dormer, and
                // beyond its end.
                let beside = square(-1.0, 2.0, -d - 1.0, -d, z);
                let beyond = square(1.0 + d, 3.0, -2.0, -SIDE_PROBE, z);
                let under: Vec<Under<'_>> = [(0, &base), (1, &beside), (2, &beyond)]
                    .into_iter()
                    .map(|(k, p)| (k, p.as_slice(), [0.0, 0.0, p[0][2]]))
                    .collect();
                let roofs: Roofs<'_, '_> = (&under, &[], &[]);
                let reach_of = face_reach(roofs);
                let of = [line.clone()];
                let filtered = above_roof_with(&line, &of, 9, roofs, &reach_of, &pieces, false);
                let every = above_roof_with(&line, &of, 9, roofs, &[], &pieces, true);
                raised |= filtered.iter().any(|p| p.2 > 0.0);
                on_roof |= filtered.iter().any(|p| p.2 <= 0.0);
                assert_eq!(
                    format!("{filtered:?}"),
                    format!("{every:?}"),
                    "offset {d}, height {z}"
                );
            }
        }
        assert!(
            raised && on_roof,
            "the cases read a roof under the line and above it"
        );
    }
}
