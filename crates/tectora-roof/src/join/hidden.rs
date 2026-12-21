//! What of a line is seen: the stretches of a line not hidden under
//! another building's roof, with the pieces filed by place.

use crate::geom::poly::apart;
use crate::geom::poly::{Plane, Poly, Tag, Where, common, locate};
use crate::predicates::{
    BESIDE_EPS, DRAWN_EPS, FLAT_GRADE, PARALLEL_EPS, POINT_EPS, SURFACE_EPS, V2,
};
use crate::roof::{Line, LineKind};

use super::pairs::{is_abutment, is_edge};
use super::prepare::{Part, one_plane, overhangs_meet};
use super::strips::CORNER_SIN;

/// The stretch `s` to `t` of the line `l` of building `a`, in pieces, each
/// with whether it is a gutter: an eave of the faces `mine` that lies on
/// the roof of another building, no more than `DRAWN_EPS` above it and
/// level along it, where that roof rises away from it, or a rear abutment:
/// an eave on the wall of another building that stands above it
/// (MODEL-018). A building's eave is asked of the other buildings, a
/// dormer's of the other dormers (review own-core-44 GAP-MATH-002) and, for
/// a wall, of the buildings too (review own-core-45 GAP-MATH-003, decided:
/// a dormer's eave on the wall of another building that stands above it
/// is a rear abutment, as between buildings and between dormers).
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
                && !apart(&m, &pb.around, POINT_EPS)
        })
        .map(|(_, pb)| (pb, pb.above.is_some() == pa.above.is_some()))
        .collect();
    if near.is_empty() {
        return whole;
    }
    // Where the line passes a wall or the side of a face of the others.
    let mut cuts = vec![s, t];
    for (pb, _) in &near {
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
            let (h0, h1) = (plane.at(p0) - l.a[2], plane.at(p1) - l.a[2]);
            if (h1 - h0).abs() > SURFACE_EPS {
                let k = -h0 / (h1 - h0);
                if k > s && k < t {
                    cuts.push(k);
                }
            }
        }
    }
    cuts.sort_by(f64::total_cmp);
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
        // above it: just outside the eave is inside those walls, and the
        // roof there is higher than the line, measured on the line (so
        // that its pitch does not count). The plane ends at its bottom on that
        // wall.
        let wall = !gutter
            && rises.unit().is_some()
            && near.iter().any(|(pb, _)| {
                locate(&pb.walls, mid) == Where::OnSide
                    && locate(&pb.walls, below) == Where::Inside
                    && pb
                        .faces
                        .iter()
                        .filter(|(plan, _)| {
                            plan.len() >= 3 && locate(plan, below) != Where::Outside
                        })
                        .min_by(|(_, f), (_, g)| f.at(below).total_cmp(&g.at(below)))
                        .is_some_and(|(_, plane)| plane.at(mid) - z > DRAWN_EPS + SURFACE_EPS)
            });
        let kind = if gutter {
            Some(LineKind::Gutter)
        } else if wall {
            Some(LineKind::WallRear)
        } else {
            None
        };
        match out.last_mut() {
            Some(last) if last.2 == kind => last.1 = v,
            _ => out.push((u, v, kind)),
        }
    }
    if out.is_empty() { whole } else { out }
}

/// The box of an outline: lowest and highest `x` and `y`.
pub(super) fn boxed(poly: &[V2]) -> [f64; 4] {
    poly.iter().fold(
        [
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        ],
        |m, q| [m[0].min(q.x), m[1].min(q.y), m[2].max(q.x), m[3].max(q.y)],
    )
}

/// Boxes by the squares of a grid they reach, so that what reaches a box
/// is found without asking everything: a box over more than `GRID_MOST`
/// squares (or not finite), or one that would take the grid past
/// `GRID_TOTAL` filings, is in every answer.
pub(super) struct Grid {
    cells: std::collections::HashMap<(i64, i64), Vec<usize>>,
    big: Vec<usize>,
    len: usize,
    /// The filings in `cells`, all lists together.
    filed: usize,
}

/// The side of a square of `Grid`, in metres.
const GRID_CELL: f64 = 2.0;
/// The most squares a box is filed under, and a question asks of.
const GRID_MOST: i64 = 4096;
/// The most filings of one grid: its memory, whatever the boxes (200
/// buildings of 120 m, inside every count limit, held 206 MB at once in
/// the grids unbounded, 22 MB so). Past it a box is in every answer, as
/// before the grid.
const GRID_TOTAL: usize = 1 << 16;

impl Grid {
    pub(super) fn new() -> Self {
        Grid {
            cells: std::collections::HashMap::new(),
            big: Vec::new(),
            len: 0,
            filed: 0,
        }
    }

    /// The squares `m` reaches, or None when they are too many.
    fn squares(m: &[f64; 4]) -> Option<(i64, i64, i64, i64)> {
        if !m.iter().all(|v| v.is_finite() && v.abs() < 1e9) {
            return None;
        }
        let at = |v: f64| (v / GRID_CELL).floor() as i64;
        let (x0, y0, x1, y1) = (at(m[0]), at(m[1]), at(m[2]), at(m[3]));
        if x1 < x0 || y1 < y0 {
            return Some((0, 0, -1, -1));
        }
        ((x1 - x0 + 1).saturating_mul(y1 - y0 + 1) <= GRID_MOST).then_some((x0, y0, x1, y1))
    }

    /// Files `i` (the next number) under its box `m`.
    pub(super) fn push(&mut self, m: &[f64; 4]) {
        let i = self.len;
        self.len += 1;
        let squares = Self::squares(m).and_then(|(x0, y0, x1, y1)| {
            let n = ((x1 - x0 + 1) * (y1 - y0 + 1)).max(0) as usize;
            (self.filed + n <= GRID_TOTAL).then_some((x0, y0, x1, y1, n))
        });
        match squares {
            None => self.big.push(i),
            Some((x0, y0, x1, y1, n)) => {
                crate::work::tick(n);
                self.filed += n;
                for x in x0..=x1 {
                    for y in y0..=y1 {
                        self.cells.entry((x, y)).or_default().push(i);
                    }
                }
            }
        }
    }

    /// In their order, every box that may reach `m`, and some that do not.
    pub(super) fn near(&self, m: &[f64; 4]) -> Vec<usize> {
        let Some((x0, y0, x1, y1)) = Self::squares(m) else {
            crate::work::tick(self.len);
            return (0..self.len).collect();
        };
        let mut out = self.big.clone();
        for x in x0..=x1 {
            for y in y0..=y1 {
                if let Some(list) = self.cells.get(&(x, y)) {
                    out.extend_from_slice(list);
                }
            }
        }
        crate::work::tick(out.len() + ((x1 - x0 + 1) * (y1 - y0 + 1)).max(0) as usize);
        out.sort_unstable();
        out.dedup();
        out
    }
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
    pub(super) plane: Plane,
    /// Its building.
    pub(super) part: usize,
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
pub(super) fn seen(
    parts: &[Part],
    holes: &[Vec<V2>],
    (surface, sheets, filed): (&[Surface], &[Sheet], &Filed),
    l: &Line,
    skip: &[usize],
    me: usize,
    (mine, face): (&[usize], Option<(usize, usize)>),
) -> Vec<(f64, f64)> {
    let (p0, p1) = (V2::new(l.a[0], l.a[1]), V2::new(l.b[0], l.b[1]));
    let d = p1 - p0;
    let len3 = l.length();
    if len3 <= POINT_EPS {
        return Vec::new();
    }
    let mut cuts = Vec::with_capacity(64);
    cuts.extend([0.0, 1.0]);
    let dlen = d.len();
    let cross = |cuts: &mut Vec<f64>, poly: &[V2]| {
        let n = poly.len();
        crate::work::tick(n);
        for i in 0..n {
            let (a, b) = (poly[i], poly[(i + 1) % n]);
            let e = b - a;
            let det = d.cross(e);
            if runs_along(p0, d, a, b) {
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
    let reach = DRAWN_EPS + BESIDE_EPS + 8.0 * POINT_EPS;
    let (lo, hi) = (
        V2::new(p0.x.min(p1.x) - reach, p0.y.min(p1.y) - reach),
        V2::new(p0.x.max(p1.x) + reach, p0.y.max(p1.y) + reach),
    );
    let reaches = |m: &[f64; 4]| m[0] <= hi.x && m[1] <= hi.y && m[2] >= lo.x && m[3] >= lo.y;
    let span = [lo.x, lo.y, hi.x, hi.y];
    // Only the buildings, holes and pieces filed near the line's box can
    // reach it: what lies farther off changes nothing along it.
    let my_parts = filed.parts.near(&span);
    let my_holes = filed.holes.near(&span);
    let my_pieces = filed.pieces.near(&span);
    crate::work::tick(sheets.len());
    for &b in &my_parts {
        let Some(pb) = parts.get(b) else { continue };
        if skip.contains(&b) || !reaches(&pb.around) {
            continue;
        }
        cross(&mut cuts, &pb.walls);
        cross(&mut cuts, &pb.eaves);
        for ((plan, plane), m) in pb.faces.iter().zip(&pb.boxes) {
            crate::work::tick(1);
            if !reaches(m) {
                continue;
            }
            cross(&mut cuts, plan);
            // Where the line passes through the plane.
            let (h0, h1) = (l.a[2] - plane.at(p0), l.b[2] - plane.at(p1));
            cuts.extend(through(h0, h1));
        }
    }
    for hole in my_holes.iter().filter_map(|&k| holes.get(k)) {
        if reaches(&boxed(hole)) {
            cross(&mut cuts, hole);
        }
    }
    // The pieces of the joined roof whose plane the line lies in, as
    // drawn: a step of `DRAWN_EPS` between two faces is not built.
    // Asked once of each plane: what is asked of a plane below depends
    // on nothing else.
    let within: Vec<bool> = sheets
        .iter()
        .map(|sheet| {
            let (plane, by) = (&sheet.plane, sheet.drawn);
            (plane.at(p0) - l.a[2]).abs() <= by && (plane.at(p1) - l.b[2]).abs() <= by
        })
        .collect();
    let planes: Vec<Plane> = sheets
        .iter()
        .zip(&within)
        .filter(|(_, w)| **w)
        .map(|(sheet, _)| sheet.plane)
        .collect();
    // Of those pieces, the ones a point on the line or just beside it can
    // lie in: their box reaches the line's box. By sheet, and in a sheet
    // in their order.
    let mut mine_near: Vec<(usize, usize)> = my_pieces
        .iter()
        .filter_map(|&i| {
            let k = *filed.sheet_of.get(i)?;
            (*within.get(k)? && reaches(&surface.get(i)?.span)).then_some((k, i))
        })
        .collect();
    mine_near.sort_unstable();
    let near: Vec<(&Surface, [f64; 4])> = mine_near
        .iter()
        .map(|&(_, i)| (&surface[i], surface[i].span))
        .collect();
    for (piece, _) in &near {
        cross(&mut cuts, &piece.plan);
    }
    // Where another building's face in the line's plane comes within
    // `DRAWN_EPS` of an edge or leaves it: the line moved sideways by
    // that much crosses the face's outline there.
    if is_edge(l.kind) && dlen > POINT_EPS {
        let n = d.left() * (DRAWN_EPS / dlen);
        for (piece, _) in &near {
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
    let side = d.unit().map(V2::left);
    // Where along the line the roof in its own plane lies beside it: on
    // each side, the stretches of the line that the pieces' parts in a
    // band `BESIDE_EPS` wide beside it span (the pieces are convex), each
    // run of them that touches one another counted where the roof reaches
    // `BESIDE_EPS` from the line somewhere along it (a sliver narrower than
    // that the join leaves along an edge is no roof, as a point that far
    // beside the line says). Asked of the whole band, not of a point
    // beside the middle of a stretch, so that where the face beside a line
    // narrows to a corner its last stretch keeps its roof wherever the join
    // cuts the line (review own-core-45 MATH-004: 1.04 mm of eave went at
    // a corner of 10.65 degrees in one pose). (The ends are no cuts: where
    // the roof beside a line begins or ends a side of a piece crosses it,
    // and a cut there already.)
    let mut roofed: Vec<(f64, f64)> = Vec::new();
    if let Some(n) = side {
        let along = |q: V2| (q - p0).dot(d) / d.dot(d);
        for w in [BESIDE_EPS, -BESIDE_EPS] {
            let band: Poly = if w > 0.0 {
                vec![p0, p1, p1 + n * w, p0 + n * w]
            } else {
                vec![p0, p0 + n * w, p1 + n * w, p1]
            }
            .into_iter()
            .map(|q| (q, Tag::Inner))
            .collect();
            // The stretches of the band, and those where the roof reaches
            // across it (its far side, the line moved by `w`).
            let mut runs: Vec<(f64, f64)> = Vec::new();
            let mut far: Vec<(f64, f64)> = Vec::new();
            for (piece, _) in &near {
                let plane = &piece.plane;
                if (plane.at(p0) - l.a[2]).abs() > SURFACE_EPS
                    || (plane.at(p1) - l.b[2]).abs() > SURFACE_EPS
                {
                    continue;
                }
                let poly: Poly = piece.plan.iter().map(|q| (*q, Tag::Inner)).collect();
                let c = common(&poly, &band);
                if c.is_empty() {
                    continue;
                }
                let span_of = |pts: &mut dyn Iterator<Item = V2>| {
                    pts.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), q| {
                        let t = along(q);
                        (lo.min(t), hi.max(t))
                    })
                };
                runs.push(span_of(&mut c.iter().map(|(q, _)| *q)));
                // Where the piece meets the band's far side.
                let edge: Vec<V2> = c
                    .iter()
                    .map(|(q, _)| *q)
                    .filter(|q| (n.dot(*q - p0) - w).abs() <= 4.0 * POINT_EPS)
                    .collect();
                if !edge.is_empty() {
                    far.push(span_of(&mut edge.into_iter()));
                }
            }
            // (Pieces side by side touch to the rounding of their cuts.)
            let gap = 8.0 * POINT_EPS / len3;
            runs.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut merged: Vec<(f64, f64)> = Vec::new();
            for r in runs {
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
            for r in merged {
                let mut wide: Vec<(f64, f64)> = Vec::new();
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
    cuts.retain(|t| t.is_finite() && *t >= 0.0 && *t <= 1.0);
    cuts.sort_by(f64::total_cmp);
    let mut out: Vec<(f64, f64)> = Vec::new();
    // Whether each piece near the line lies just beside the point, to
    // its left and to its right: asked once at each point, and only of a
    // piece whose box the point beside the line is in or near.
    let asked: Vec<[std::cell::Cell<Option<bool>>; 2]> =
        near.iter().map(|_| Default::default()).collect();
    // Where a point is on each face of a building.
    let mut ats: Vec<Where> = Vec::new();
    for w in cuts.windows(2) {
        let (s, t) = (w[0], w[1]);
        if (t - s) * len3 <= POINT_EPS {
            continue;
        }
        // Each question below asks of the pieces near the line or of
        // the buildings, a few of them of every pair.
        crate::work::tick(my_parts.len() + near.len() * (1 + planes.len()));
        let m = 0.5 * (s + t);
        let (p, z) = (p0 + d * m, l.a[2] + (l.b[2] - l.a[2]) * m);
        // On an overhang of its own building: outside its walls.
        let free = parts
            .get(me)
            .is_some_and(|pa| locate(&pa.walls, p) == Where::Outside);
        for a in &asked {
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
            let r = 8.0 * POINT_EPS;
            let is = !(q.x < m[0] - r || q.y < m[1] - r || q.x > m[2] + r || q.y > m[3] + r)
                && locate(poly, q) != Where::Outside;
            asked[i][k].set(Some(is));
            is
        };
        // The same across a gap as drawn: a face of another building in
        // the same plane up to `DRAWN_EPS` from the line in plan is one
        // surface with the roof on its other side (MODEL-018), where the
        // line is an edge of its roof and where the strip between them,
        // narrower than drawn, is not built (review own-core-45 MATH-003:
        // a hip with another dormer's cheek face 0.18 mm beside it). Not
        // where the line is an abutment: a wall stands on its one side.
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
            // corner of a face, no gap (review own-core-47 MATH-002: a
            // cheek face narrowing at 6.98 degrees beside a verge).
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
                if !(-POINT_EPS..=DRAWN_EPS + POINT_EPS).contains(&at)
                    || !(0.0..=1.0).contains(&along)
                {
                    return false;
                }
                let q = p + n * (at + BESIDE_EPS);
                let r = 8.0 * POINT_EPS;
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
                            one_plane(plane, &other.plane, p) && across(i, k, n)
                        })
                    }) && near.iter().enumerate().all(|(i, (other, _))| {
                        one_plane(plane, &other.plane, p) || !(beside(i, 0, n) || beside(i, 1, n))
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
        let hidden = under
            || my_holes
                .iter()
                .filter_map(|&k| holes.get(k))
                .any(|hole| locate(hole, p) == Where::Inside)
            || my_parts
                .iter()
                .filter_map(|&b| Some((b, parts.get(b)?)))
                .any(|(b, pb)| {
                    // Where the point is on each face of the building: asked
                    // once, and only of a face whose box it is in or near. A
                    // building whose box the point is clear of hides nothing.
                    let r = 8.0 * POINT_EPS;
                    let m = &pb.around;
                    if skip.contains(&b)
                        || p.x < m[0] - r
                        || p.y < m[1] - r
                        || p.x > m[2] + r
                        || p.y > m[3] + r
                    {
                        return false;
                    }
                    crate::work::tick(2 * pb.faces.len());
                    ats.clear();
                    ats.extend(pb.faces.iter().zip(&pb.boxes).map(|((plan, _), m)| {
                        if plan.len() < 3
                            || p.x < m[0] - r
                            || p.y < m[1] - r
                            || p.x > m[2] + r
                            || p.y > m[3] + r
                        {
                            Where::Outside
                        } else {
                            locate(plan, p)
                        }
                    }));
                    // A building whose roof over the point is one plane with
                    // a face of the line's own, as drawn, is one surface with
                    // it there and hides none of it: a line of a face that is
                    // built is booked (review own-core-46 MATH-001: the
                    // eave of a dormer under a copy of it moved along its
                    // run, its face 0.026 mm above, went in every pose).
                    let mut over = pb
                        .faces
                        .iter()
                        .zip(&ats)
                        .filter(|((plan, _), at)| plan.len() >= 3 && **at != Where::Outside)
                        .peekable();
                    if over.peek().is_some()
                        && over.all(|((_, plane), _)| {
                            mine.iter().map(|&fi| (me, fi)).chain(face).any(|(k, fi)| {
                                parts
                                    .get(k)
                                    .and_then(|pk| pk.faces.get(fi))
                                    .is_some_and(|f| one_plane(&f.1, plane, p))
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
                        .zip(&ats)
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
                    // ends on the other (review own-core-43 MATH-002: such a
                    // line under the overhang a dormer stands on was hidden
                    // by the dormer, by pose).
                    let of_buildings = !skip.is_empty()
                        && skip
                            .iter()
                            .all(|&k| parts.get(k).is_some_and(|pk| pk.above.is_none()));
                    let covered = pb.above.is_some()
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
                        });
                    // Inside the solid on both sides of the line: a line
                    // on the side of a solid lies on it, not in it, also
                    // where that side is the end of a dormer's roof within
                    // the dormer's walls (review own-core-43 MATH-002: a
                    // wall abutment under a dormer's gable end on the same
                    // wall line was hidden or not by the pose).
                    // (Asked only where the line runs along a side of the
                    // walls or of a face: where it crosses one at a small
                    // angle a probe beside it would move the end of what
                    // the solid hides by the pose.)
                    let along_a_side = || {
                        let runs = |poly: &[V2]| {
                            let m = poly.len();
                            (0..m).any(|i| {
                                let (a, b) = (poly[i], poly[(i + 1) % m]);
                                runs_along(p0, d, a, b)
                                    && crate::predicates::segment_distance2(p, a, b)
                                        <= 16.0 * POINT_EPS * POINT_EPS
                            })
                        };
                        runs(&pb.walls)
                            || pb
                                .faces
                                .iter()
                                .any(|(plan, _)| plan.len() >= 3 && runs(plan))
                    };
                    let both_sides = || {
                        !along_a_side()
                            || side.is_none_or(|n| {
                                [1.0, -1.0].iter().all(|&k| {
                                    let q = p + n * (k * BESIDE_EPS);
                                    locate(&pb.walls, q) != Where::Outside
                                        && pb.faces.iter().any(|(plan, _)| {
                                            plan.len() >= 3 && locate(plan, q) != Where::Outside
                                        })
                                })
                            })
                    };
                    if in_walls
                        && stands
                        && !covered
                        && top.is_finite()
                        && z < top - SURFACE_EPS
                        && both_sides()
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
                        // under another dormer's roof. Only where that roof is:
                        // a dormer has none where it lies below the roof it
                        // stands on (review own-core-45 MATH-005, decided: a
                        // verge went under another dormer's alone roof where
                        // the face beside it was kept, and 16 harness jobs moved
                        // by centimetres with the pose).
                        if free
                            && stands
                            && !in_walls
                            && !on_walls
                            && at == Where::Inside
                            && z < h - SURFACE_EPS
                            && mine
                                .iter()
                                .any(|&fi| overhangs_meet(&parts[me], fi, pb, gi))
                        {
                            return true;
                        }
                        false
                    })
                })
            || flat()
            || bare();
        if hidden {
            continue;
        }
        match out.last_mut() {
            Some(last) if (last.1 - s).abs() * len3 <= POINT_EPS => last.1 = t,
            _ => out.push((s, t)),
        }
    }
    out
}

/// Whether the side `a`-`b` of an outline runs along the line from `p0`
/// along `d` (in plan): parallel to it, or with both its ends on it (to
/// `POINT_EPS`), however small its angle with it, since where such a side
/// would cross the line is rounding noise (MATH-003 of own-core-40).
pub(super) fn runs_along(p0: V2, d: V2, a: V2, b: V2) -> bool {
    let e = b - a;
    let dlen = d.len();
    let on = |q: V2| (q - p0).cross(d).abs() <= POINT_EPS * dlen;
    d.cross(e).abs() <= PARALLEL_EPS * (dlen * e.dot(e).sqrt()).max(POINT_EPS) || (on(a) && on(b))
}

/// Where (0 to 1) a line `h0` above a plane at one end and `h1` at the
/// other passes through it. A line both of whose ends are within
/// `SURFACE_EPS` of the plane lies in it and passes through nowhere: the
/// signs of rounding noise there decide nothing (MATH-003 of own-core-40).
pub(super) fn through(h0: f64, h1: f64) -> Option<f64> {
    ((h0 > 0.0) != (h1 > 0.0) && (h0 - h1).abs() > 0.0 && h0.abs().max(h1.abs()) > SURFACE_EPS)
        .then(|| h0 / (h0 - h1))
}
