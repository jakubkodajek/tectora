//! What of a line is seen: the stretches of a line not hidden under
//! another building's roof, with the pieces filed by place.

use crate::geom::boxes::{apart, boxed};
use crate::geom::grid::Grid;
use crate::geom::poly::{Convex, Plane, Poly, Scratch, Where, locate};
use crate::predicates::{
    BESIDE_EPS, DRAWN_EPS, FLAT_GRADE, PARALLEL_EPS, POINT_EPS, SURFACE_EPS, V2, flat,
    segment_distance, segment_within,
};
use crate::predicates::{POINT_EPS_X4, POINT_EPS_X8, POINT_EPS_X16};
use crate::roof::{Line, LineKind};

use super::pairs::{is_abutment, is_edge};
use super::prepare::{
    Part, ends_under, one_askew_surface, one_plane_measured_square, overhangs_meet,
};
use super::strips::{CORNER_SIN, ended};

/// The stretch `s` to `t` of the line `l` of building `a`, in pieces, each
/// with whether it is a gutter: an eave of the faces `mine` that lies on
/// the roof of another building, no more than `DRAWN_EPS` above it and
/// level along it, where that roof rises away from it, or a rear abutment:
/// an eave on the wall of another building that stands above it
/// (MODEL-018). A building's eave is asked of the other buildings, a
/// dormer's of the other dormers and, for a wall, of the buildings too
/// (decided: a dormer's eave on the wall of another building that stands
/// above it is a rear abutment, as between buildings and between dormers).
pub(super) fn on_a_roof(
    parts: &[Part],
    a: usize,
    mine: &[usize],
    l: &Line,
    s: f64,
    t: f64,
) -> Vec<(f64, f64, Option<LineKind>)> {
    let whole = vec![(s, t, None)];
    let (Some(pa), Some(&fi)) = (parts.get(a), mine.first()) else {
        return whole;
    };
    let level = (l.a[2] - l.b[2]).abs() <= SURFACE_EPS;
    if l.kind != LineKind::Eave || !level || fi >= pa.faces.len() {
        return whole;
    }
    let rises = pa.faces[fi].1.g;
    let (p0, p1) = (V2::new(l.a[0], l.a[1]), V2::new(l.b[0], l.b[1]));
    let d = p1 - p0;
    let m = boxed(&[p0, p1]);
    crate::work::tick(parts.len());
    // The others asked, each with whether it is of the line's kind (a
    // gutter is asked only of those).
    let near: Vec<(&Part, bool)> = parts
        .iter()
        .enumerate()
        .filter(|(b, pb)| {
            *b != a
                && (pb.above.is_some() == pa.above.is_some() || pb.above.is_none())
                && !apart(&m, &pb.around, DRAWN_EPS + POINT_EPS)
        })
        .map(|(_, pb)| (pb, pb.above.is_some() == pa.above.is_some()))
        .collect();
    if near.is_empty() {
        return whole;
    }
    let cuts = passes(near.iter().map(|(pb, _)| *pb), l, s, t);
    let z = l.a[2];
    let len = l.length();
    let mut out: Vec<(f64, f64, Option<LineKind>)> = Vec::new();
    for w in cuts.windows(2) {
        crate::work::tick(near.iter().map(|(pb, _)| pb.faces.len()).sum());
        let (u, v) = (w[0], w[1]);
        if (v - u) * len <= POINT_EPS {
            continue;
        }
        let at = |k: f64| p0 + d * k;
        let mid = at(0.5 * (u + v));
        // The roof of another building under the line, within its walls:
        // its lowest plane just outside the eave, where that roof would
        // go on down. On the line itself two planes of a ridge or a
        // valley under it are equally high.
        let below = match rises.unit() {
            Some(n) => mid - n * BESIDE_EPS,
            None => mid,
        };
        let gutter = near.iter().any(|&(pb, same)| {
            same && locate(&pb.walls, mid) == Where::Inside
                && pb
                    .faces
                    .iter()
                    .filter(|(plan, _)| plan.len() >= 3 && locate(plan, below) != Where::Outside)
                    .min_by(|(_, f), (_, g)| f.at(below).total_cmp(&g.at(below)))
                    .is_some_and(|(_, plane)| {
                        plane.g.dot(rises) < 0.0
                            && plane.g.dot(d).abs() < FLAT_GRADE * d.len()
                            && [at(u), mid, at(v)].iter().all(|q| {
                                (-SURFACE_EPS..=DRAWN_EPS + SURFACE_EPS)
                                    .contains(&(z - plane.at(*q)))
                            })
                    })
        });
        // Or the line lies on a wall of another building that stands
        // above it, on it or short of it by no more than is drawn: just
        // outside the eave is inside those walls, and the
        // roof there is higher than the line, measured on the line (so
        // that its pitch does not count). The plane ends at its bottom on that
        // wall.
        // Of two buildings no wall shows where the roof that goes on over it is
        // there no more than `DRAWN_EPS` above or below the line and rises
        // away from it: a gutter.
        let on_a_wall = |pb: &Part| -> Option<LineKind> {
            rises.unit()?;
            if locate(&pb.walls, mid) == Where::Inside {
                return None;
            }
            let wall = |i: usize| (pb.walls[i], pb.walls[(i + 1) % pb.walls.len()]);
            crate::work::tick(pb.walls.len());
            let (wa, wb) = (0..pb.walls.len()).map(wall).find(|&(a, b)| {
                [at(u), at(v)]
                    .iter()
                    .all(|q| segment_within(*q, a, b, DRAWN_EPS + POINT_EPS))
            })?;
            let short = segment_distance(mid, wa, wb);
            let below = below - (mid - below) * (short / BESIDE_EPS);
            if locate(&pb.walls, below) != Where::Inside {
                return None;
            }
            let (gi, (_, plane)) = (pb.faces.iter().enumerate())
                .filter(|(_, (plan, _))| plan.len() >= 3 && locate(plan, below) != Where::Outside)
                .min_by(|(_, (_, f)), (_, (_, g))| f.at(below).total_cmp(&g.at(below)))?;
            let (drawn, top) = (DRAWN_EPS + SURFACE_EPS, plane.at(mid));
            let no_wall = pa.above.is_none()
                && pb.above.is_none()
                && (top - z).abs() <= drawn
                && top > pb.eave[gi] + drawn
                && plane.g.dot(rises) < 0.0
                && plane.g.dot(d).abs() < FLAT_GRADE * d.len();
            if top - z > drawn {
                Some(LineKind::WallRear)
            } else {
                no_wall.then_some(LineKind::Gutter)
            }
        };
        let kind = if gutter {
            Some(LineKind::Gutter)
        } else {
            let found: Vec<LineKind> = near.iter().filter_map(|(pb, _)| on_a_wall(pb)).collect();
            (found.iter().copied().find(|k| *k == LineKind::WallRear)).or(found.first().copied())
        };
        match out.last_mut() {
            Some(last) if last.2 == kind => last.1 = v,
            _ => out.push((u, v, kind)),
        }
    }
    if out.is_empty() { whole } else { out }
}

/// Where between `s` and `t` the line `l` passes a wall, the side of a face or
/// a plane of `others`, in order, with both ends.
fn passes<'p>(others: impl Iterator<Item = &'p Part>, l: &Line, s: f64, t: f64) -> Vec<f64> {
    let (p0, p1) = (V2::new(l.a[0], l.a[1]), V2::new(l.b[0], l.b[1]));
    let d = p1 - p0;
    let mut cuts = vec![s, t];
    for pb in others {
        for poly in std::iter::once(&pb.walls).chain(pb.faces.iter().map(|(plan, _)| plan)) {
            let n = poly.len();
            crate::work::tick(n);
            for i in 0..n {
                let (q, e) = (poly[i], poly[(i + 1) % n] - poly[i]);
                let det = d.cross(e);
                if det.abs() > PARALLEL_EPS * (d.len() * e.len()).max(POINT_EPS) {
                    let k = (q - p0).cross(e) / det;
                    if k > s && k < t {
                        cuts.push(k);
                    }
                }
            }
        }
        // And where a plane of theirs passes the height of the line.
        for (_, plane) in &pb.faces {
            let (h0, h1) = (plane.at(p0) - l.a[2], plane.at(p1) - l.b[2]);
            if (h1 - h0).abs() > SURFACE_EPS {
                let k = -h0 / (h1 - h0);
                if k > s && k < t {
                    cuts.push(k);
                }
            }
        }
    }
    cuts.sort_by(f64::total_cmp);
    cuts
}

/// A stretch of a line, from and to, with the name it has where one of its two
/// planes ends on something there, and the face that is left.
pub(super) type NamedStretch = (f64, f64, Option<(LineKind, usize)>);

/// The stretch `s` to `t` of a line `l` between two planes of building `a`, in
/// pieces, each with its name where a wall of a higher building stands on it and
/// the face of `mine` that is left and ends there: the wall lies on the line or
/// no more than `DRAWN_EPS` beside it, and that building's roof just inside it is
/// more than `DRAWN_EPS` above the line, so the plane on that side is not built
/// (MODEL-018). Of buildings only. (An edge of one plane on such a wall keeps
/// its name.)
pub(super) fn ends_on_a_wall(
    parts: &[Part],
    a: usize,
    mine: &[usize],
    l: &Line,
    s: f64,
    t: f64,
) -> Vec<NamedStretch> {
    let whole = vec![(s, t, None)];
    let (p0, p1) = (V2::new(l.a[0], l.a[1]), V2::new(l.b[0], l.b[1]));
    let d = p1 - p0;
    let (Some(pa), Some(u)) = (parts.get(a).filter(|p| p.above.is_none()), d.unit()) else {
        return whole;
    };
    if !matches!(
        l.kind,
        LineKind::Ridge | LineKind::Hip | LineKind::Valley | LineKind::Break
    ) {
        return whole;
    }
    let (m, drawn) = (boxed(&[p0, p1]), DRAWN_EPS + SURFACE_EPS);
    crate::work::tick(parts.len());
    // The walls of the other buildings that run along the line.
    let near: Vec<(&Part, Vec<(V2, V2)>)> = (parts.iter().enumerate())
        .filter(|(b, pb)| *b != a && pb.above.is_none() && !apart(&m, &pb.around, drawn))
        .filter_map(|(_, pb)| {
            let n = pb.walls.len();
            crate::work::tick(n);
            let walls: Vec<(V2, V2)> = (0..n)
                .map(|i| (pb.walls[i], pb.walls[(i + 1) % n]))
                .filter(|(q, r)| {
                    !apart(&m, &boxed(&[*q, *r]), drawn)
                        && u.cross(*r - *q).abs() <= CORNER_SIN * (*r - *q).len()
                })
                .collect();
            (!walls.is_empty()).then_some((pb, walls))
        })
        .collect();
    if near.is_empty() {
        return whole;
    }
    let level = flat(l.b[2] - l.a[2], d.len());
    let cuts = passes(near.iter().map(|(pb, _)| *pb), l, s, t);
    let mut out: Vec<NamedStretch> = Vec::new();
    for w in cuts.windows(2) {
        crate::work::tick(near.iter().map(|(pb, _)| pb.faces.len()).sum());
        let (from, to) = (w[0], w[1]);
        if (to - from) * l.length() <= POINT_EPS {
            continue;
        }
        let at = |k: f64| p0 + d * k;
        let k = 0.5 * (from + to);
        let (mid, z) = (at(k), l.a[2] + (l.b[2] - l.a[2]) * k);
        let found = near.iter().find_map(|(pb, walls)| {
            if locate(&pb.walls, mid) == Where::Inside {
                return None;
            }
            let (q, r) = walls.iter().find(|(q, r)| {
                [at(from), at(to)]
                    .iter()
                    .all(|p| segment_within(*p, *q, *r, drawn))
            })?;
            // Just inside that wall, on the side of the line it lies on, its
            // roof is higher than the line, measured on the line.
            let off = segment_distance(mid, *q, *r) + BESIDE_EPS;
            let out = [u.left(), -u.left()]
                .into_iter()
                .find(|n| locate(&pb.walls, mid + *n * off) == Where::Inside)?;
            let inside = mid + out * off;
            let top = (pb.faces.iter())
                .filter(|(plan, _)| plan.len() >= 3 && locate(plan, inside) != Where::Outside)
                .min_by(|(_, f), (_, g)| f.at(inside).total_cmp(&g.at(inside)))
                .map(|(_, plane)| plane.at(mid))?;
            if top - z <= drawn {
                return None;
            }
            let fi = face_beside(pa, mine, mid, -out)?;
            Some((ended(&pa.faces[fi].1, -out, level, true), fi))
        });
        match out.last_mut() {
            Some(last) if last.2 == found => last.1 = to,
            _ => out.push((from, to, found)),
        }
    }
    if out.is_empty() { whole } else { out }
}

/// The face of `mine` of `pa` just beside the point `p` towards `n`.
pub(super) fn face_beside(pa: &Part, mine: &[usize], p: V2, n: V2) -> Option<usize> {
    let q = p + n * BESIDE_EPS;
    (mine.iter().copied()).find(|&fi| {
        pa.faces
            .get(fi)
            .is_some_and(|(plan, _)| plan.len() >= 3 && locate(plan, q) != Where::Outside)
    })
}

/// The joined roof and the outlines that hide lines, filed by place: what
/// `seen` asks of.
pub(super) struct Filed {
    parts: Grid,
    holes: Grid,
    pieces: Grid,
    /// The sheet of every piece.
    sheet_of: Vec<usize>,
}

impl Filed {
    pub(super) fn new(
        parts: &[Part],
        holes: &[Vec<V2>],
        surface: &[Surface],
        sheets: &[Sheet],
    ) -> Self {
        let mut f = Filed {
            parts: Grid::new(),
            holes: Grid::new(),
            pieces: Grid::new(),
            sheet_of: vec![usize::MAX; surface.len()],
        };
        for pa in parts {
            f.parts.push(&pa.around);
        }
        for hole in holes {
            f.holes.push(&boxed(hole));
        }
        for piece in surface {
            f.pieces.push(&piece.span);
        }
        for (k, sheet) in sheets.iter().enumerate() {
            for &i in &sheet.pieces {
                f.sheet_of[i] = k;
            }
        }
        f
    }
}

/// A piece of the joined roof.
pub(super) struct Surface {
    /// Its plan outline.
    pub(super) plan: Vec<V2>,
    /// The same as a polygon, its sides cuts that are no line.
    pub(super) poly: Poly,
    pub(super) plane: Plane,
    /// Its building, and its face there.
    pub(super) part: usize,
    pub(super) face: usize,
    /// The box of its plan outline.
    pub(super) span: [f64; 4],
    /// How far from its plane a point lies in it as drawn: `DRAWN_EPS`
    /// measured square to the plane.
    pub(super) drawn: f64,
}

/// The pieces of the joined roof in one plane.
pub(super) struct Sheet {
    plane: Plane,
    /// As `Surface::drawn`.
    drawn: f64,
    /// The pieces, by their place in the joined roof.
    pieces: Vec<usize>,
}

/// The pieces of `surface` by their plane, each plane once.
pub(super) fn sheets(surface: &[Surface]) -> Vec<Sheet> {
    let bits = |q: &Plane| [q.g.x.to_bits(), q.g.y.to_bits(), q.c.to_bits()];
    let mut out: Vec<Sheet> = Vec::new();
    for (i, piece) in surface.iter().enumerate() {
        let key = bits(&piece.plane);
        crate::work::tick(out.len());
        match out.iter_mut().find(|s| bits(&s.plane) == key) {
            Some(sheet) => sheet.pieces.push(i),
            None => out.push(Sheet {
                plane: piece.plane,
                drawn: piece.drawn,
                pieces: vec![i],
            }),
        }
    }
    out
}

/// The joined roof and the outlines that hide lines: what `seen` asks a
/// line of.
#[derive(Clone, Copy)]
pub(super) struct Hiders<'a> {
    pub(super) parts: &'a [Part],
    pub(super) holes: &'a [Vec<V2>],
    pub(super) surface: &'a [Surface],
    pub(super) sheets: &'a [Sheet],
    pub(super) filed: &'a Filed,
}

/// The line `seen` asks of, in plan, with whose it is.
#[derive(Clone, Copy)]
struct Probe<'a> {
    l: &'a Line,
    p0: V2,
    p1: V2,
    /// From `p0` to `p1`, and its length.
    d: V2,
    dlen: f64,
    /// Its length in space.
    len3: f64,
    /// The unit square to its left, where it has a length in plan.
    side: Option<V2>,
    skip: &'a [usize],
    me: usize,
    mine: &'a [usize],
    face: Option<(usize, usize)>,
}

/// What reaches the line's box: the buildings, holes and pieces filed near
/// it, the pieces of the line's plane among them and those planes.
#[derive(Default)]
struct Near<'a> {
    parts: Vec<usize>,
    holes: Vec<usize>,
    /// The pieces in the line's plane, as drawn, with their boxes.
    pieces: Vec<(&'a Surface, [f64; 4])>,
    planes: Vec<Plane>,
    /// The pieces of other buildings that are one surface with a face of the
    /// line's own though a little askew: a long line leaves their plane.
    askew: Vec<&'a Surface>,
}

/// What [`seen`] finds along a line, kept from line to line to save the
/// allocations: every list is emptied before it is filled.
#[derive(Default)]
pub(super) struct Kept<'a> {
    cuts: Vec<f64>,
    near: Near<'a>,
    /// The pieces filed near the line, and of them those in its plane.
    filed: Vec<usize>,
    mine_near: Vec<(usize, usize)>,
    /// Of every sheet: the line lies in its plane.
    within: Vec<bool>,
    band: Band,
    /// Whether each piece near the line lies just beside the point, to
    /// its left and to its right.
    asked: Vec<[std::cell::Cell<Option<bool>>; 2]>,
    /// Where a point is on each face of a building.
    ats: Vec<Where>,
}

/// What [`roofed_beside`] finds and keeps.
#[derive(Default)]
struct Band {
    /// The stretches where the roof lies beside the line.
    roofed: Vec<(f64, f64)>,
    convex: Convex,
    scratch: Scratch,
    /// The stretches of the band, and those where the roof reaches across
    /// it (its far side); the runs of the first, and of one run the second.
    runs: Vec<(f64, f64)>,
    far: Vec<(f64, f64)>,
    merged: Vec<(f64, f64)>,
    wide: Vec<(f64, f64)>,
}

/// A point on the line: in plan, its height, and whether it lies on an
/// overhang of its own building.
#[derive(Clone, Copy)]
struct Spot {
    p: V2,
    z: f64,
    free: bool,
}

/// The stretches of `l` (0 to 1 along it) no building but those in `skip`
/// hides: a point is hidden inside a building's solid, and where the joined
/// roof `surface` goes on in one plane all around it it is no line (what
/// lies on a line of another roof is settled by `lying_on_each_other`). On
/// an overhang of its own building it is also hidden under an
/// overhang of another roof that crosses the overhang of one of its faces
/// `mine` from an eave at the same height, and a dormer's under another
/// dormer's roof where that dormer has a roof, above the roof it stands on.
/// A building whose roof over a point is one plane as drawn with a face of
/// the line's own (`mine` of `me`, or `face`, the face whose end on another
/// building the line is) hides none of it there (MODEL-018).
pub(super) fn seen<'a>(
    by: &Hiders<'a>,
    kept: &mut Kept<'a>,
    l: &Line,
    skip: &[usize],
    me: usize,
    mine: &[usize],
    face: Option<(usize, usize)>,
) -> Vec<(f64, f64)> {
    let (p0, p1) = (V2::new(l.a[0], l.a[1]), V2::new(l.b[0], l.b[1]));
    let d = p1 - p0;
    let len3 = l.length();
    if len3 <= POINT_EPS {
        return Vec::new();
    }
    let dlen = d.len();
    let side = d.unit().map(V2::left);
    let q = Probe {
        l,
        p0,
        p1,
        d,
        dlen,
        len3,
        side,
        skip,
        me,
        mine,
        face,
    };
    crossings(by, &q, kept);
    let Kept {
        cuts,
        near: nr,
        band,
        asked,
        ats,
        ..
    } = kept;
    roofed_beside(&q, &nr.pieces, band);
    cuts.retain(|t| t.is_finite() && *t >= 0.0 && *t <= 1.0);
    cuts.sort_by(f64::total_cmp);
    let mut out: Vec<(f64, f64)> = Vec::new();
    // Whether each piece near the line lies just beside the point: asked
    // once at each point, and only of a piece whose box the point beside
    // the line is in or near.
    asked.clear();
    asked.resize_with(nr.pieces.len(), Default::default);
    for w in cuts.windows(2) {
        let (s, t) = (w[0], w[1]);
        if (t - s) * len3 <= POINT_EPS {
            continue;
        }
        // Each question below asks of the pieces near the line or of
        // the buildings, a few of them of every pair.
        crate::work::tick(nr.parts.len() + nr.pieces.len() * (1 + nr.planes.len()));
        let m = 0.5 * (s + t);
        if hidden_at(by, &q, nr, &band.roofed, asked, ats, m) {
            continue;
        }
        match out.last_mut() {
            Some(last) if (last.1 - s).abs() * len3 <= POINT_EPS => last.1 = t,
            _ => out.push((s, t)),
        }
    }
    out
}

/// Where along the line `q` anything changes that `seen` asks (0 to 1
/// along it), with what reaches the line's box, into `kept`.
fn crossings<'a>(by: &Hiders<'a>, q: &Probe<'_>, kept: &mut Kept<'a>) {
    let Hiders {
        parts,
        holes,
        surface,
        sheets,
        filed,
    } = *by;
    let Probe {
        l,
        p0,
        p1,
        d,
        dlen,
        skip,
        me,
        mine,
        ..
    } = *q;
    let Kept {
        cuts,
        near:
            Near {
                parts: my_parts,
                holes: my_holes,
                pieces: near,
                planes,
                askew,
            },
        filed: my_pieces,
        mine_near,
        within,
        ..
    } = kept;
    cuts.clear();
    cuts.extend([0.0, 1.0]);
    let cross = |cuts: &mut Vec<f64>, poly: &[V2]| {
        let n = poly.len();
        crate::work::tick(n);
        for i in 0..n {
            let (a, b) = (poly[i], poly[(i + 1) % n]);
            let e = b - a;
            let det = d.cross(e);
            if runs_along_by(p0, d, dlen, a, b) {
                // Along the side: its ends are where anything changes.
                if dlen > POINT_EPS {
                    for q in [a, b] {
                        cuts.push((q - p0).dot(d) / d.dot(d));
                    }
                }
                continue;
            }
            cuts.push((a - p0).cross(e) / det);
        }
    };
    // Nothing changes along the line at an outline it does not come
    // near: only what reaches the line's box is asked.
    let reach = DRAWN_EPS + BESIDE_EPS + POINT_EPS_X8;
    let (lo, hi) = (
        V2::new(p0.x.min(p1.x) - reach, p0.y.min(p1.y) - reach),
        V2::new(p0.x.max(p1.x) + reach, p0.y.max(p1.y) + reach),
    );
    let reaches = |m: &[f64; 4]| m[0] <= hi.x && m[1] <= hi.y && m[2] >= lo.x && m[3] >= lo.y;
    let span = [lo.x, lo.y, hi.x, hi.y];
    // Only the buildings, holes and pieces filed near the line's box can
    // reach it: what lies farther off changes nothing along it.
    filed.parts.near_into(&span, my_parts);
    filed.holes.near_into(&span, my_holes);
    filed.pieces.near_into(&span, my_pieces);
    crate::work::tick(sheets.len());
    for &b in &*my_parts {
        let Some(pb) = parts.get(b) else { continue };
        if skip.contains(&b) || !reaches(&pb.around) {
            continue;
        }
        cross(cuts, &pb.walls);
        cross(cuts, &pb.eaves);
        for ((plan, plane), m) in pb.faces.iter().zip(&pb.boxes) {
            crate::work::tick(1);
            if !reaches(m) {
                continue;
            }
            cross(cuts, plan);
            // Where the line passes through the plane.
            let (h0, h1) = (l.a[2] - plane.at(p0), l.b[2] - plane.at(p1));
            cuts.extend(through(h0, h1));
        }
    }
    for hole in my_holes.iter().filter_map(|&k| holes.get(k)) {
        if reaches(&boxed(hole)) {
            cross(cuts, hole);
        }
    }
    // The pieces of the joined roof whose plane the line lies in, as
    // drawn: a step of `DRAWN_EPS` between two faces is not built.
    // Asked once of each plane: what is asked of a plane below depends
    // on nothing else.
    within.clear();
    planes.clear();
    for sheet in sheets {
        let (plane, by) = (&sheet.plane, sheet.drawn);
        let lies = (plane.at(p0) - l.a[2]).abs() <= by && (plane.at(p1) - l.b[2]).abs() <= by;
        within.push(lies);
        if lies {
            planes.push(*plane);
        }
    }
    // Of those pieces, the ones a point on the line or just beside it can
    // lie in: their box reaches the line's box. By sheet, and in a sheet
    // in their order.
    mine_near.clear();
    mine_near.extend(my_pieces.iter().filter_map(|&i| {
        let k = *filed.sheet_of.get(i)?;
        (*within.get(k)? && reaches(&surface.get(i)?.span)).then_some((k, i))
    }));
    mine_near.sort_unstable();
    near.clear();
    near.extend(
        mine_near
            .iter()
            .map(|&(_, i)| (&surface[i], surface[i].span)),
    );
    for (piece, _) in &*near {
        cross(cuts, &piece.plan);
    }
    askew.clear();
    if let Some(pa) = parts.get(me) {
        crate::work::tick(my_pieces.len() * mine.len());
        askew.extend(my_pieces.iter().filter_map(|&i| {
            let piece = surface.get(i)?;
            let pb = parts.get(piece.part)?;
            let one =
                |fi: &usize| *fi < pa.faces.len() && one_askew_surface(pa, *fi, pb, piece.face);
            (piece.part != me && reaches(&piece.span) && mine.iter().any(one)).then_some(piece)
        }));
    }
    for piece in &*askew {
        cross(cuts, &piece.plan);
    }
    // Where another building's face in the line's plane comes within
    // `DRAWN_EPS` of an edge or leaves it: the line moved sideways by
    // that much crosses the face's outline there.
    if is_edge(l.kind) && dlen > POINT_EPS {
        let n = d.left() * (DRAWN_EPS / dlen);
        for (piece, _) in &*near {
            if piece.part == me {
                continue;
            }
            let poly = &piece.plan;
            let m = poly.len();
            crate::work::tick(m);
            for i in 0..m {
                let (a, b) = (poly[i], poly[(i + 1) % m]);
                let e = b - a;
                // Where an edge along the line begins.
                if d.cross(e).abs() <= 0.5 * d.dot(e).abs() {
                    cuts.push((a - p0).dot(d) / d.dot(d));
                    cuts.push((b - p0).dot(d) / d.dot(d));
                }
                let det = d.cross(e);
                if det.abs() > PARALLEL_EPS * (dlen * e.dot(e).sqrt()).max(POINT_EPS) {
                    for from in [p0 + n, p0 - n] {
                        cuts.push((a - from).cross(e) / det);
                    }
                }
            }
        }
    }
}

// Where along the line the roof in its own plane lies beside it: on
// each side, the stretches of the line that the pieces' parts in a band
// `BESIDE_EPS` wide beside it span (the pieces are convex), each run of
// them that touches one another counted where the roof reaches
// `BESIDE_EPS` from the line somewhere along it (a sliver narrower than
// that the join leaves along an edge is no roof, as a point that far
// beside the line says). Asked of the whole band, not of a point beside
// the middle of a stretch, so that where the face beside a line narrows
// to a corner its last stretch keeps its roof wherever the join cuts
// the line (1.04 mm of eave went at a corner of 10.65 degrees in one
// pose). (The ends are no cuts: where the roof beside a line begins or
// ends a side of a piece crosses it, and a cut there already.)
fn roofed_beside(q: &Probe<'_>, near: &[(&Surface, [f64; 4])], band: &mut Band) {
    let Probe {
        l,
        p0,
        p1,
        d,
        len3,
        side,
        ..
    } = *q;
    let Band {
        roofed,
        convex,
        scratch,
        runs,
        far,
        merged,
        wide,
    } = band;
    roofed.clear();
    if let Some(n) = side {
        let along = |q: V2| (q - p0).dot(d) / d.dot(d);
        // The pieces in the line's surface.
        let lies = |piece: &Surface| {
            let plane = &piece.plane;
            !((plane.at(p0) - l.a[2]).abs() > SURFACE_EPS
                || (plane.at(p1) - l.b[2]).abs() > SURFACE_EPS)
        };
        if !near.iter().any(|(piece, _)| lies(piece)) {
            return;
        }
        for w in [BESIDE_EPS, -BESIDE_EPS] {
            convex.set(if w > 0.0 {
                [p0, p1, p1 + n * w, p0 + n * w]
            } else {
                [p0, p0 + n * w, p1 + n * w, p1]
            });
            runs.clear();
            far.clear();
            merged.clear();
            for (piece, span) in near.iter().filter(|(piece, _)| lies(piece)) {
                let c = convex.common(&piece.poly, span, scratch);
                if c.is_empty() {
                    continue;
                }
                let none = (f64::INFINITY, f64::NEG_INFINITY);
                let with = |(lo, hi): (f64, f64), t: f64| (lo.min(t), hi.max(t));
                // All of it, and where the piece meets the band's far side.
                let (mut all, mut edge) = (none, None);
                for (q, _) in c {
                    let t = along(*q);
                    all = with(all, t);
                    if (n.dot(*q - p0) - w).abs() <= POINT_EPS_X4 {
                        edge = Some(with(edge.unwrap_or(none), t));
                    }
                }
                runs.push(all);
                far.extend(edge);
            }
            // (Pieces side by side touch to the rounding of their cuts.)
            let gap = POINT_EPS_X8 / len3;
            runs.sort_by(|a, b| a.0.total_cmp(&b.0));
            for &r in &*runs {
                match merged.last_mut() {
                    Some(last) if r.0 <= last.1 + gap => last.1 = last.1.max(r.1),
                    _ => merged.push(r),
                }
            }
            // Of each run: where the roof reaches across the band, and
            // between and beyond those stretches what is narrower over no
            // more than `DRAWN_EPS` (where the face narrows to a corner of
            // more than a degree); narrower than that over more is a strip
            // of no roof.
            far.sort_by(|a, b| a.0.total_cmp(&b.0));
            for &r in &*merged {
                wide.clear();
                for f in far.iter().filter(|f| f.0 <= r.1 + gap && f.1 >= r.0 - gap) {
                    let f = (f.0.max(r.0), f.1.min(r.1));
                    match wide.last_mut() {
                        Some(last) if f.0 <= last.1 + gap => last.1 = last.1.max(f.1),
                        _ => wide.push(f),
                    }
                }
                let short = |a: f64, b: f64| (b - a) * len3 <= DRAWN_EPS + SURFACE_EPS;
                let mut at = r.0;
                for (k, f) in wide.iter().enumerate() {
                    let from = if short(at, f.0) { at } else { f.0 };
                    let mut to = f.1;
                    if k + 1 == wide.len() && short(f.1, r.1) {
                        to = r.1;
                    }
                    roofed.push((from, to));
                    at = f.1;
                }
            }
        }
    }
}

/// Whether the point `m` (0 to 1) along the line `q` is hidden, or no
/// line there: under the roof its dormer stands on, in a hole, by a
/// building, in the middle of one surface or without a roof beside it.
/// `asked` and `ats` are kept between points to save their allocations.
fn hidden_at(
    by: &Hiders<'_>,
    q: &Probe<'_>,
    nr: &Near<'_>,
    roofed: &[(f64, f64)],
    asked: &[[std::cell::Cell<Option<bool>>; 2]],
    ats: &mut Vec<Where>,
    m: f64,
) -> bool {
    let Hiders { parts, holes, .. } = *by;
    let Probe {
        l,
        p0,
        d,
        dlen,
        side,
        me,
        mine,
        ..
    } = *q;
    let Near {
        parts: my_parts,
        holes: my_holes,
        pieces: near,
        planes,
        askew,
    } = nr;
    let (p, z) = (p0 + d * m, l.a[2] + (l.b[2] - l.a[2]) * m);
    // On an overhang of its own building: outside its walls.
    let free = parts
        .get(me)
        .is_some_and(|pa| locate(&pa.walls, p) == Where::Outside);
    for a in asked {
        a[0].set(None);
        a[1].set(None);
    }
    let beside = |i: usize, k: usize, n: V2| -> bool {
        if let Some(known) = asked[i][k].get() {
            return known;
        }
        let (piece, m) = &near[i];
        let poly = &piece.plan;
        let q = p + n * (if k == 0 { BESIDE_EPS } else { -BESIDE_EPS });
        let r = POINT_EPS_X8;
        let is = !(q.x < m[0] - r || q.y < m[1] - r || q.x > m[2] + r || q.y > m[3] + r)
            && locate(poly, q) != Where::Outside;
        asked[i][k].set(Some(is));
        is
    };
    // The same across a gap as drawn: a face of another building in
    // the same plane up to `DRAWN_EPS` from the line in plan is one
    // surface with the roof on its other side (MODEL-018), where the
    // line is an edge of its roof and where the strip between them,
    // narrower than drawn, is not built (a hip with another dormer's
    // cheek face 0.18 mm beside it). Not where the line is an
    // abutment: a wall stands on its one side.
    let across = |i: usize, k: usize, n: V2| -> bool {
        if beside(i, k, n) {
            return true;
        }
        let (piece, m) = &near[i];
        let poly = &piece.plan;
        if is_abutment(l.kind) || piece.part == me {
            return false;
        }
        // An edge of the face that runs along the line (turning from
        // it by no more than 1 in 2) and passes the point on that
        // side no more than `DRAWN_EPS` from it, square to the line,
        // with the face beyond it. What lies between an edge that
        // turns from the line by more than a degree and the line is a
        // corner of a face, no gap (a cheek face narrowing at 6.98
        // degrees beside a verge).
        let n = if k == 0 { n } else { -n };
        let count = poly.len();
        crate::work::tick(count);
        (0..count).any(|j| {
            let (a, b) = (poly[j], poly[(j + 1) % count]);
            let e = b - a;
            if d.cross(e).abs() > 0.5 * d.dot(e).abs()
                || d.cross(e).abs() > CORNER_SIN * dlen * e.len()
            {
                return false;
            }
            // Where the square through the point meets the edge.
            let det = n.cross(e);
            if det.abs() <= PARALLEL_EPS {
                return false;
            }
            let at = (a - p).cross(e) / det;
            let along = (a - p).cross(n) / det;
            if !(-POINT_EPS..=DRAWN_EPS + POINT_EPS).contains(&at) || !(0.0..=1.0).contains(&along)
            {
                return false;
            }
            let q = p + n * (at + BESIDE_EPS);
            let r = POINT_EPS_X8;
            !(q.x < m[0] - r || q.y < m[1] - r || q.x > m[2] + r || q.y > m[3] + r)
                && locate(poly, q) != Where::Outside
        })
    };
    // In the middle of one surface: pieces of one plane lie on both
    // sides of the line and no other plane ends on it.
    let flat = || {
        side.is_some_and(|n| {
            planes.iter().any(|plane| {
                [0, 1].iter().all(|&k| {
                    near.iter().enumerate().any(|(i, (other, _))| {
                        one_plane_measured_square(plane, &other.plane, p) && across(i, k, n)
                    })
                }) && near.iter().enumerate().all(|(i, (other, _))| {
                    one_plane_measured_square(plane, &other.plane, p)
                        || !(beside(i, 0, n) || beside(i, 1, n))
                })
            })
        })
    };
    // Or a face of the line's own lies on one side, on the other another
    // building's that is one surface with it though a little askew.
    let flat_askew = || {
        side.filter(|_| !askew.is_empty()).is_some_and(|n| {
            [(0, -BESIDE_EPS), (1, BESIDE_EPS)]
                .iter()
                .any(|&(own, off)| {
                    let across = p + n * off;
                    crate::work::tick(askew.len() * near.len());
                    near.iter().enumerate().any(|(i, (a, _))| {
                        if a.part != me || !mine.contains(&a.face) || !beside(i, own, n) {
                            return false;
                        }
                        askew.iter().any(|b| {
                            locate(&b.plan, across) != Where::Outside
                                && one_askew_surface(&parts[me], a.face, &parts[b.part], b.face)
                                && near.iter().enumerate().all(|(k, (c, _))| {
                                    one_plane_measured_square(&a.plane, &c.plane, p)
                                        || one_plane_measured_square(&b.plane, &c.plane, p)
                                        || !(beside(k, 0, n) || beside(k, 1, n))
                                })
                        })
                    })
                })
        })
    };
    // No line without a roof beside it, and of a dormer only what
    // lies above the roof it stands on.
    let bare = || side.is_some() && !roofed.iter().any(|&(lo, hi)| lo <= m && m <= hi);
    let under = parts
        .get(me)
        .and_then(|pa| pa.above)
        .is_some_and(|host| z < host.at(p) - SURFACE_EPS);
    // The cheaper questions first: each is asked only while the
    // answer is still open.
    under
        || my_holes
            .iter()
            .filter_map(|&k| holes.get(k))
            .any(|hole| locate(hole, p) == Where::Inside)
        || my_parts
            .iter()
            .filter_map(|&b| Some((b, parts.get(b)?)))
            .any(|(b, pb)| building_hides(by, q, Spot { p, z, free }, b, pb, ats))
        || flat()
        || flat_askew()
        || bare()
}

/// Whether the building `b` (`pb`) hides the point `at` of the line `q`:
/// inside its solid, or under an overhang of it or a dormer's roof.
/// `ats` is kept between buildings to save its allocation.
fn building_hides(
    by: &Hiders<'_>,
    q: &Probe<'_>,
    at: Spot,
    b: usize,
    pb: &Part,
    ats: &mut Vec<Where>,
) -> bool {
    let parts = by.parts;
    let Probe {
        skip,
        me,
        mine,
        face,
        ..
    } = *q;
    let Spot { p, z, free } = at;
    // Where the point is on each face of the building: asked
    // once, and only of a face whose box it is in or near. A
    // building whose box the point is clear of hides nothing.
    let r = POINT_EPS_X8;
    let m = &pb.around;
    if skip.contains(&b) || p.x < m[0] - r || p.y < m[1] - r || p.x > m[2] + r || p.y > m[3] + r {
        return false;
    }
    crate::work::tick(2 * pb.faces.len());
    ats.clear();
    ats.extend(pb.faces.iter().zip(&pb.boxes).map(|((plan, _), m)| {
        if plan.len() < 3 || p.x < m[0] - r || p.y < m[1] - r || p.x > m[2] + r || p.y > m[3] + r {
            Where::Outside
        } else {
            locate(plan, p)
        }
    }));
    // A building whose roof over the point is one plane with
    // a face of the line's own, as drawn, is one surface with
    // it there and hides none of it: a line of a face that is
    // built is booked (the eave of a dormer under a copy of
    // it moved along its run, its face 0.026 mm above, went
    // in every pose).
    let mut over = (pb.faces.iter().zip(ats.iter()).enumerate())
        .filter(|(_, ((plan, _), at))| plan.len() >= 3 && **at != Where::Outside)
        .peekable();
    if over.peek().is_some()
        && over.all(|(gi, ((_, plane), _))| {
            mine.iter().map(|&fi| (me, fi)).chain(face).any(|(k, fi)| {
                let of = parts.get(k).filter(|pk| fi < pk.faces.len());
                of.is_some_and(|pk| {
                    one_plane_measured_square(&pk.faces[fi].1, plane, p)
                        || one_askew_surface(pk, fi, pb, gi)
                })
            })
        })
    {
        return false;
    }
    let at_walls = locate(&pb.walls, p);
    let in_walls = at_walls == Where::Inside;
    let on_walls = at_walls == Where::OnSide;
    // Inside the solid: within the walls and below every roof of
    // the building over the point. On the line between two of its
    // faces that is below both, so a line on the step from one to
    // the other lies on the solid, not in it.
    let top = pb
        .faces
        .iter()
        .zip(ats.iter())
        .filter(|((plan, _), at)| plan.len() >= 3 && **at != Where::Outside)
        .map(|((_, plane), _)| plane.at(p))
        .fold(f64::INFINITY, f64::min);
    // A dormer is a solid only where its roof lies above the
    // roof it stands on.
    let stands = pb.above.is_none_or(|host| top > host.at(p) + SURFACE_EPS);
    // What lies under the roof a dormer stands on stays, as
    // the faces do: under a face of its own building or of
    // another one. The line's own buildings are `skip`: its
    // building, or the two of a line where a face of one
    // ends on the other (such a line under the overhang a
    // dormer stands on was hidden by the dormer, by pose).
    let covered = stays_covered(parts, skip, pb, p, z, top);
    // Inside the solid on both sides of the line: a line on
    // the side of a solid lies on it, not in it, also where
    // that side is the end of a dormer's roof within the
    // dormer's walls (a wall abutment under a dormer's
    // gable end on the same wall line was hidden or not by
    // the pose). (Asked only where the line runs along a
    // side of the walls or of a face: where it crosses one
    // at a small angle a probe beside it would move the end
    // of what the solid hides by the pose.)
    if in_walls
        && stands
        && !covered
        && top.is_finite()
        && z < top - SURFACE_EPS
        && both_sides(q, p, pb)
    {
        return true;
    }
    pb.faces.iter().enumerate().any(|(gi, (plan, plane))| {
        if plan.len() < 3 {
            return false;
        }
        let at = ats[gi];
        if at == Where::Outside {
            return false;
        }
        let h = plane.at(p);
        // Under another overhang that crosses the overhang of one
        // of its own faces from an eave at the same height, or
        // under another dormer's roof. Only where that roof is: a
        // dormer has none where it lies below the roof it stands
        // on (decided: a verge went under another dormer's alone
        // roof where the face beside it was kept, and 16 harness
        // jobs moved by centimetres with the pose).
        if free
            && stands
            && !in_walls
            && !on_walls
            && at == Where::Inside
            && z < h - SURFACE_EPS
            && mine.iter().any(|&fi| {
                overhangs_meet(&parts[me], fi, pb, gi) || ends_at(&parts[me], fi, pb, gi, p)
            })
        {
            return true;
        }
        false
    })
}

/// The overhang of face `fi` of `pa` ends at `p` under that of face `gi` of `pb`
/// though the two do not cross (see [`ends_under`]).
fn ends_at(pa: &Part, fi: usize, pb: &Part, gi: usize, p: V2) -> bool {
    ends_under(pa, fi, pb, gi).iter().any(|t| {
        crate::work::tick(t.len());
        let plan: Vec<V2> = t.iter().map(|(q, _)| *q).collect();
        locate(&plan, p) != Where::Outside
    })
}

/// Whether what lies at `p`, `z` under the roof the dormer `pb` stands on
/// stays, covered by a face of the line's own buildings (`skip`) or of
/// another building below the dormer's roof there (`top`).
fn stays_covered(parts: &[Part], skip: &[usize], pb: &Part, p: V2, z: f64, top: f64) -> bool {
    let r = POINT_EPS_X8;
    let of_buildings = !skip.is_empty()
        && skip
            .iter()
            .all(|&k| parts.get(k).is_some_and(|pk| pk.above.is_none()));
    pb.above.is_some()
        && parts.iter().enumerate().any(|(h, ph)| {
            crate::work::tick(1);
            let m = &ph.around;
            (skip.contains(&h) || (ph.above.is_none() && of_buildings))
                && p.x >= m[0] - r
                && p.y >= m[1] - r
                && p.x <= m[2] + r
                && p.y <= m[3] + r
                && ph.faces.iter().any(|(plan, plane)| {
                    let at = plane.at(p);
                    plan.len() >= 3
                        && at > z + SURFACE_EPS
                        && at < top + SURFACE_EPS
                        && locate(plan, p) != Where::Outside
                })
        })
}

/// Whether the point `p` of the line `q` lies inside the solid of `pb` on
/// both sides of the line, asked only where the line runs along a side of
/// its walls or of a face.
fn both_sides(q: &Probe<'_>, p: V2, pb: &Part) -> bool {
    let Probe { p0, d, side, .. } = *q;
    let along_a_side = || {
        let runs = |poly: &[V2]| {
            let m = poly.len();
            (0..m).any(|i| {
                let (a, b) = (poly[i], poly[(i + 1) % m]);
                runs_along(p0, d, a, b)
                    && crate::predicates::segment_distance2(p, a, b) <= POINT_EPS_X16 * POINT_EPS
            })
        };
        runs(&pb.walls)
            || pb
                .faces
                .iter()
                .any(|(plan, _)| plan.len() >= 3 && runs(plan))
    };
    !along_a_side()
        || side.is_none_or(|n| {
            [1.0, -1.0].iter().all(|&k| {
                let q = p + n * (k * BESIDE_EPS);
                locate(&pb.walls, q) != Where::Outside
                    && pb
                        .faces
                        .iter()
                        .any(|(plan, _)| plan.len() >= 3 && locate(plan, q) != Where::Outside)
            })
        })
}

/// Whether the side `a`-`b` of an outline runs along the line from `p0`
/// along `d` (in plan): parallel to it, or with both its ends on it (to
/// `POINT_EPS`), however small its angle with it, since where such a side
/// would cross the line is rounding noise.
pub(super) fn runs_along(p0: V2, d: V2, a: V2, b: V2) -> bool {
    runs_along_by(p0, d, d.len(), a, b)
}

/// `runs_along` for a `d` known to be `dlen` long.
fn runs_along_by(p0: V2, d: V2, dlen: f64, a: V2, b: V2) -> bool {
    let e = b - a;
    let on = |q: V2| (q - p0).cross(d).abs() <= POINT_EPS * dlen;
    d.cross(e).abs() <= PARALLEL_EPS * (dlen * e.dot(e).sqrt()).max(POINT_EPS) || (on(a) && on(b))
}

/// Where (0 to 1) a line `h0` above a plane at one end and `h1` at the
/// other passes through it. A line both of whose ends are within
/// `SURFACE_EPS` of the plane lies in it and passes through nowhere: the
/// signs of rounding noise there decide nothing.
pub(super) fn through(h0: f64, h1: f64) -> Option<f64> {
    ((h0 > 0.0) != (h1 > 0.0) && (h0 - h1).abs() > 0.0 && h0.abs().max(h1.abs()) > SURFACE_EPS)
        .then(|| h0 / (h0 - h1))
}
