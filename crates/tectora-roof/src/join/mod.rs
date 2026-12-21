//! Several buildings as one roof (`docs/spec/model.md`, MODEL-018).
//!
//! Every building is a solid: its walls, filled up to its roof. A point of
//! a roof stays unless it lies inside the solid of another building. Where
//! a roof ends on another roof the line is a valley, where it ends on
//! another building's wall it is a wall abutment.
//!
//! Faces are cut as convex pieces (triangles of the face against triangles
//! of the other building), so no polygon is ever cut along another and
//! sides that lie on each other need no special care. Lines are cut in one
//! dimension, judged at the middle of every stretch between two crossings.

mod cut;
mod hidden;
mod prepare;
mod strips;
mod window;

use crate::geom::poly::apart;
pub(crate) use crate::geom::poly::{
    Plane, Poly, Tag, Where, area, clean, clip, common, locate, triangles, without,
};
use crate::predicates::{AREA_EPS, BESIDE_EPS, DRAWN_EPS, POINT_EPS, SURFACE_EPS, V2};
use crate::roof::{Line, LineKind, Roof, RoofError, Wall};

pub use cut::FaceCut;
use cut::{cut_by, joined, start};
use hidden::{Grid, boxed};
use prepare::{Part, one_plane, prepare};
use strips::stretch;

/// One building: its walls and the roof they give alone.
#[derive(Debug, Clone, Copy)]
pub struct Building<'a> {
    pub walls: &'a [Wall],
    pub roof: &'a Roof,
}

/// A dormer (MODEL-020): its walls closed behind it, the roof they give
/// alone, and the plane of the roof it stands on, `z = host[0] x + host[1]
/// y + host[2]`. Of the dormer there is only what lies above that plane.
#[derive(Debug, Clone, Copy)]
pub struct Dormer<'a> {
    pub walls: &'a [Wall],
    pub roof: &'a Roof,
    pub host: [f64; 3],
}

/// A part of a roof face that stays, convex in plan.
#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    /// The building and the face of its roof the piece is cut from.
    pub part: usize,
    pub face: usize,
    /// Outline in space, counter-clockwise seen from above.
    pub polygon: Vec<[f64; 3]>,
    /// Sloped area, m².
    pub area: f64,
}

/// A roof line of the joined roof and the building it belongs to (the
/// first of the two for a line where two buildings meet).
#[derive(Debug, Clone, PartialEq)]
pub struct JoinedLine {
    pub part: usize,
    pub line: Line,
}

/// The roofs of several buildings as one.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Joined {
    pub pieces: Vec<Piece>,
    pub lines: Vec<JoinedLine>,
    /// What every chimney and opening took off the faces (MODEL-019).
    pub taken: Vec<Taken>,
    /// The strips beside lines of two buildings closer than drawn that
    /// are not built (MODEL-018): what each took off a face.
    pub strips: Vec<Strip>,
}

/// What a strip between two lines side by side closer than drawn took
/// off face `face` of part `part` (MODEL-018).
#[derive(Debug, Clone, PartialEq)]
pub struct Strip {
    pub part: usize,
    pub face: usize,
    /// The strip in plan, convex and counter-clockwise.
    pub outline: Vec<V2>,
    /// What of the face lay in it: sloped area and plan, m².
    pub area: f64,
    pub plan_area: f64,
}

/// What chimney or opening `block` took off face `face` of part `part`:
/// what of the face lay in it and in none of the blocks before it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Taken {
    pub block: usize,
    pub part: usize,
    pub face: usize,
    /// In the roof plane.
    pub area: f64,
    pub plan_area: f64,
}

impl Joined {
    pub fn area(&self) -> f64 {
        self.pieces.iter().map(|p| p.area).sum()
    }

    /// Total length of the lines of `kind`.
    pub fn length(&self, kind: LineKind) -> f64 {
        self.lines
            .iter()
            .filter(|l| l.line.kind == kind)
            .map(|l| l.line.length())
            .sum()
    }
}

/// What stands in or is cut out of the roof (MODEL-019).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockKind {
    /// An upright solid through the roof: the roof ends on its sides.
    Chimney,
    /// A hole: its sides are edges of the roof.
    Opening,
}

/// A chimney or an opening: its plan outline.
#[derive(Debug, Clone, Copy)]
pub struct Block<'a> {
    pub outline: &'a [V2],
    pub kind: BlockKind,
}

/// What a roof window takes off the face it lies on (MODEL-019).
#[derive(Debug, Clone, PartialEq)]
pub struct WindowCut {
    pub part: usize,
    pub face: usize,
    /// The area of the window on its face, in the roof plane.
    pub area: f64,
    /// The pieces of the face it lies on (index in [`Joined::pieces`]) and
    /// its area on each.
    pub pieces: Vec<(usize, f64)>,
}

/// The roofs of `buildings` as one roof (MODEL-018).
pub fn join(buildings: &[Building<'_>]) -> Result<Joined, RoofError> {
    join_with(buildings, &[])
}

/// The roofs of `buildings` as one roof (MODEL-018) with the chimneys and
/// openings `blocks` cut out of it (MODEL-019).
pub fn join_with(buildings: &[Building<'_>], blocks: &[Block<'_>]) -> Result<Joined, RoofError> {
    join_all(buildings, &[], blocks)
}

/// The roofs of `buildings` as one roof (MODEL-018) with the `dormers`
/// standing on it (MODEL-020) and the chimneys and openings `blocks` cut
/// out of it (MODEL-019). A dormer's part number follows the buildings'.
pub fn join_all(
    buildings: &[Building<'_>],
    dormers: &[Dormer<'_>],
    blocks: &[Block<'_>],
) -> Result<Joined, RoofError> {
    Joiner::new(buildings).join(dormers, blocks)
}

/// Where a dormer's walls and roof lie and its host plane: a dormer
/// prepared for the join with these is prepared again only when they
/// change.
type DormerKey = (*const Wall, usize, *const Roof, [u64; 3]);

/// Several joins of the same buildings ([`join_all`]), each with dormers
/// and blocks of its own: every building, and every dormer that comes
/// again at the same place in the list, is prepared for the join once
/// for all of them.
pub struct Joiner<'a> {
    buildings: &'a [Building<'a>],
    /// The buildings prepared so far and after them the dormers.
    parts: Vec<Part>,
    /// For every dormer prepared after the buildings, what it was
    /// prepared from.
    keys: Vec<DormerKey>,
}

impl<'a> Joiner<'a> {
    pub fn new(buildings: &'a [Building<'a>]) -> Self {
        Joiner {
            buildings,
            parts: Vec::new(),
            keys: Vec::new(),
        }
    }

    /// [`join_all`] of the buildings with `dormers` and `blocks`.
    pub fn join(
        &mut self,
        dormers: &[Dormer<'a>],
        blocks: &[Block<'_>],
    ) -> Result<Joined, RoofError> {
        let all = self.ready(dormers)?;
        joined(&all, dormers.len(), &self.parts[..all.len()], blocks)
    }

    /// The pieces of the buildings' faces (not the dormers') as
    /// [`Joiner::join`] cuts them with no dormer and with each first
    /// `k` of `dormers` in turn, before the strips of MODEL-018's lines
    /// side by side: `step(k, faces)` for `k` from 0 to `dormers.len()`,
    /// every face with pieces in the order of the join's pieces. A dormer
    /// is cut into the faces left by the dormers before it, so the work
    /// is that of one join, not one per dormer. `false`, and no step,
    /// where faces of two buildings are one plane as drawn: their
    /// surface is counted with a building as the other is cut by the
    /// dormers.
    pub fn each_dormer(
        &mut self,
        dormers: &[Dormer<'a>],
        mut step: impl FnMut(usize, &[FaceCut<'_>]) -> Result<(), RoofError>,
    ) -> Result<bool, RoofError> {
        let all = self.ready(dormers)?;
        let houses = self.buildings.len();
        let parts = &self.parts[..all.len()];
        for a in 0..houses {
            for (fi, (plan, plane)) in parts[a].faces.iter().enumerate() {
                for pb in &parts[..a] {
                    crate::work::tick(pb.faces.len());
                    let one = pb.faces.iter().zip(&pb.boxes).any(|((gplan, gplane), m)| {
                        gplan.len() >= 3
                            && plan.len() >= 3
                            && !apart(&parts[a].boxes[fi], m, 16.0 * POINT_EPS)
                            && one_plane(plane, gplane, gplan[0])
                    });
                    if one {
                        return Ok(false);
                    }
                }
            }
        }
        // Nothing of a building before it is asked for (no faces of one
        // plane), so no face needs another's pieces.
        let kept: Vec<Vec<Vec<Poly>>> = parts
            .iter()
            .map(|p| vec![Vec::new(); p.faces.len()])
            .collect();
        let mut faces: Vec<(usize, usize, Vec<Poly>, Vec<Piece>)> = Vec::new();
        let mut marks = Vec::new();
        for (a, pa) in parts[..houses].iter().enumerate() {
            for (fi, (plan, _)) in pa.faces.iter().enumerate() {
                if plan.len() < 3 {
                    continue;
                }
                let (mut pieces, _) = start(pa, fi)?;
                for b in 0..houses {
                    let _ = cut_by(parts, &kept, a, fi, b, &mut pieces, &mut marks);
                    marks.clear();
                }
                faces.push((a, fi, pieces, Vec::new()));
            }
        }
        let as_pieces = |a: usize, fi: usize, pieces: &[Poly]| -> Vec<Piece> {
            let plane = parts[a].faces[fi].1;
            let rise = (1.0 + plane.g.dot(plane.g)).sqrt();
            pieces
                .iter()
                .map(|p| Piece {
                    part: a,
                    face: fi,
                    polygon: p.iter().map(|(q, _)| [q.x, q.y, plane.at(*q)]).collect(),
                    area: area(p) * rise,
                })
                .collect()
        };
        for f in &mut faces {
            f.3 = as_pieces(f.0, f.1, &f.2);
        }
        let mut took: Vec<Option<[f64; 4]>> = vec![None; faces.len()];
        for k in 0..=dormers.len() {
            if k > 0 {
                let b = houses + k - 1;
                for (f, t) in faces.iter_mut().zip(&mut took) {
                    *t = cut_by(parts, &kept, f.0, f.1, b, &mut f.2, &mut marks);
                    marks.clear();
                    if t.is_some() {
                        f.3 = as_pieces(f.0, f.1, &f.2);
                    }
                }
            }
            let cuts: Vec<FaceCut<'_>> = faces
                .iter()
                .zip(&took)
                .map(|(f, t)| FaceCut {
                    part: f.0,
                    face: f.1,
                    pieces: &f.3,
                    took: *t,
                })
                .collect();
            step(k, &cuts)?;
        }
        Ok(true)
    }

    /// Every building and every dormer prepared, the buildings and then
    /// the dormers as buildings.
    /// Each of `dormers` taken alone, as prepared for the join: the
    /// sloped area of its roof above its host plane before any building
    /// or other dormer cuts it, and the highest point of that roof
    /// (negative infinity where it has none). Where the other dormers or
    /// the join leave of it is no matter here, so neither depends on the
    /// pose (MODEL-020).
    pub fn dormers_alone(&mut self, dormers: &[Dormer<'a>]) -> Result<Vec<(f64, f64)>, RoofError> {
        self.ready(dormers)?;
        let houses = self.buildings.len();
        let mut out = Vec::with_capacity(dormers.len());
        for part in &self.parts[houses..houses + dormers.len()] {
            let (mut total, mut top) = (0.0, f64::NEG_INFINITY);
            for (fi, (plan, plane)) in part.faces.iter().enumerate() {
                // A dormer with no roof as drawn has none alone either
                // (MODEL-020): `prepare` left it nothing.
                if plan.len() < 3 || part.whole[fi].is_empty() {
                    continue;
                }
                let rise = (1.0 + plane.g.dot(plane.g)).sqrt();
                let (pieces, _) = start(part, fi)?;
                for p in &pieces {
                    let a = area(p);
                    if a > 0.0 {
                        total += a * rise;
                        top = p.iter().map(|(q, _)| plane.at(*q)).fold(top, f64::max);
                    }
                }
            }
            out.push((total, top));
        }
        Ok(out)
    }

    fn ready(&mut self, dormers: &[Dormer<'a>]) -> Result<Vec<Building<'a>>, RoofError> {
        let houses = self.buildings.len();
        let all: Vec<Building<'a>> = self
            .buildings
            .iter()
            .copied()
            .chain(dormers.iter().map(|d| Building {
                walls: d.walls,
                roof: d.roof,
            }))
            .collect();
        if dormers
            .iter()
            .any(|d| d.host.iter().any(|v| !v.is_finite()))
        {
            return Err(RoofError::Input("a dormer without a host plane"));
        }
        // In the order of the parts: the first that cannot be prepared
        // is the error.
        for (k, b) in all.iter().enumerate().take(houses).skip(self.parts.len()) {
            self.parts.push(prepare(k, b, None)?);
        }
        for (d, dormer) in dormers.iter().enumerate() {
            let key: DormerKey = (
                dormer.walls.as_ptr(),
                dormer.walls.len(),
                dormer.roof,
                dormer.host.map(f64::to_bits),
            );
            if self.keys.get(d) == Some(&key) {
                continue;
            }
            let k = houses + d;
            let host = Plane {
                g: V2::new(dormer.host[0], dormer.host[1]),
                c: dormer.host[2],
            };
            let part = prepare(k, &all[k], Some(host))?;
            if d < self.keys.len() {
                self.parts[k] = part;
                self.keys[d] = key;
            } else {
                self.parts.push(part);
                self.keys.push(key);
            }
        }
        Ok(all)
    }
}

/// How near the join leaves the ends of the pieces of one line, and how
/// far off the line through each other they may lie, m: the pieces of one
/// line are one line within it wherever they are put together (MODEL-025;
/// review own-core-43 MATH-003 and MATH-007: the join cuts faces in an
/// order that depends on the pose, and the ends it leaves differ by up to
/// a few micrometres, 1.04e-7 m and 1.26e-6 m seen; ten micrometres is
/// still a hundredth of what is drawn, `DRAWN_EPS`, so no line drawn apart
/// is one).
pub const PIECE_EPS: f64 = 1e-5;

/// The overlap of two lines that lie on one line in space, along `a`
/// (0 to 1).
fn overlap(a: &Line, b: &Line) -> Option<(f64, f64)> {
    overlap_within(a, b, SURFACE_EPS)
}

/// The overlap of two lines within `tol` of one line in space, along `a`
/// (0 to 1).
fn overlap_within(a: &Line, b: &Line, tol: f64) -> Option<(f64, f64)> {
    let d = [a.b[0] - a.a[0], a.b[1] - a.a[1], a.b[2] - a.a[2]];
    let l2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
    if l2 <= POINT_EPS * POINT_EPS {
        return None;
    }
    let along = |p: [f64; 3]| {
        let v = [p[0] - a.a[0], p[1] - a.a[1], p[2] - a.a[2]];
        let t = (v[0] * d[0] + v[1] * d[1] + v[2] * d[2]) / l2;
        let w = [v[0] - t * d[0], v[1] - t * d[1], v[2] - t * d[2]];
        (t, (w[0] * w[0] + w[1] * w[1] + w[2] * w[2]).sqrt())
    };
    let ((s, ds), (t, dt)) = (along(b.a), along(b.b));
    if ds > tol || dt > tol {
        return None;
    }
    let (lo, hi) = (s.min(t).max(0.0), s.max(t).min(1.0));
    ((hi - lo) * l2.sqrt() > POINT_EPS).then_some((lo, hi))
}

/// `l` without the stretches `cut` (0 to 1 along it).
fn less(l: &Line, mut cut: Vec<(f64, f64)>) -> Vec<Line> {
    cut.sort_by(|a, b| a.0.total_cmp(&b.0));
    let len = l.length();
    let mut out = Vec::new();
    let mut at = 0.0;
    for (lo, hi) in cut.into_iter().chain([(1.0, 1.0)]) {
        if (lo - at) * len > POINT_EPS {
            out.push(stretch(l, at, lo));
        }
        at = at.max(hi);
    }
    out
}

/// A line where a face meets a wall: it has roof on one side only.
fn is_abutment(kind: LineKind) -> bool {
    matches!(
        kind,
        LineKind::WallValley | LineKind::WallFront | LineKind::WallRear
    )
}

/// A boundary line of a roof: where its surface ends.
fn is_edge(kind: LineKind) -> bool {
    matches!(
        kind,
        LineKind::Eave
            | LineKind::VergeLeft
            | LineKind::VergeRight
            | LineKind::VergeOblique
            | LineKind::ShedTop
    )
}

/// Lines of two buildings that lie on each other are one line: two
/// eaves that face each other are a gutter, an edge of one roof on a line
/// within the other is that line, and anything else is the line of the
/// first building.
fn lying_on_each_other(
    buildings: &[Building<'_>],
    lines: Vec<JoinedLine>,
    faces: &[Option<(f64, f64)>],
) -> Vec<JoinedLine> {
    let dir = |l: &JoinedLine| {
        l.line.walls[0]
            .and_then(|w| buildings[l.part].walls.get(w))
            .and_then(|w| (w.b - w.a).unit())
    };
    let n = lines.len();
    let mut cut: Vec<Vec<(f64, f64)>> = vec![Vec::new(); n];
    let mut gutters = Vec::new();
    for i in 0..n {
        crate::work::tick(n);
        for j in 0..n {
            let (a, b) = (&lines[i], &lines[j]);
            // Every pair once: of two buildings, the first building's line
            // as `a`; of one building (two dormers of one part, MATH-004
            // of own-core-41), the first line.
            if a.part > b.part || (a.part == b.part && i >= j) {
                continue;
            }
            // Two eaves within `DRAWN_EPS` of each other over more than
            // `DRAWN_EPS` are one line as drawn (review own-core-43
            // GAP-MATH-002, decided); any other two within `SURFACE_EPS`.
            // Within is no more than `DRAWN_EPS` and `SURFACE_EPS`, so two
            // eaves drawn exactly `DRAWN_EPS` apart are one in every pose
            // (GAP-MATH-001, decided).
            let eaves = a.line.kind == LineKind::Eave && b.line.kind == LineKind::Eave;
            // (Of those, what is left of a line beyond the other's end,
            // no more than `DRAWN_EPS`, goes with it.)
            let near = |x: &Line, y: &Line| {
                overlap(x, y).or_else(|| {
                    let len = x.length();
                    overlap_within(x, y, DRAWN_EPS + SURFACE_EPS)
                        .filter(|&(lo, hi)| eaves && (hi - lo) * len > DRAWN_EPS)
                        .map(|(lo, hi)| {
                            (
                                if lo * len <= DRAWN_EPS { 0.0 } else { lo },
                                if (1.0 - hi) * len <= DRAWN_EPS {
                                    1.0
                                } else {
                                    hi
                                },
                            )
                        })
                })
            };
            let Some((lo, hi)) = near(&a.line, &b.line) else {
                continue;
            };
            let Some((blo, bhi)) = near(&b.line, &a.line) else {
                continue;
            };
            let facing = a.line.kind == LineKind::Eave
                && b.line.kind == LineKind::Eave
                && matches!((dir(a), dir(b)), (Some(u), Some(v)) if u.dot(v) < 0.0);
            if facing {
                cut[i].push((lo, hi));
                cut[j].push((blo, bhi));
                gutters.push(JoinedLine {
                    part: a.part,
                    line: Line {
                        kind: LineKind::Gutter,
                        ..stretch(&a.line, lo, hi)
                    },
                });
            } else if a.line.kind == b.line.kind || is_edge(a.line.kind) == is_edge(b.line.kind) {
                // One line both have; of a left and a right verge the
                // verge of the face with the larger built area, of two as
                // large the lower face's (GAP-MATH-002 of own-core-41,
                // decided); else of two kinds the one named first.
                let verges = matches!(
                    (a.line.kind, b.line.kind),
                    (LineKind::VergeLeft, LineKind::VergeRight)
                        | (LineKind::VergeRight, LineKind::VergeLeft)
                );
                let by_face = match (
                    faces.get(i).copied().flatten(),
                    faces.get(j).copied().flatten(),
                ) {
                    (Some((aa, az)), Some((ba, bz))) if verges => {
                        let tol = AREA_EPS * aa.max(ba).max(1.0);
                        if (aa - ba).abs() > tol {
                            Some(aa > ba)
                        } else if (az - bz).abs() > SURFACE_EPS {
                            Some(az < bz)
                        } else {
                            None
                        }
                    }
                    _ => None,
                };
                if by_face.unwrap_or(a.line.kind <= b.line.kind) {
                    cut[j].push((blo, bhi));
                } else {
                    cut[i].push((lo, hi));
                }
            } else if is_edge(a.line.kind) {
                cut[i].push((lo, hi));
            } else {
                cut[j].push((blo, bhi));
            }
        }
    }
    let mut out = Vec::with_capacity(n);
    for (l, c) in lines.into_iter().zip(cut) {
        for line in less(&l.line, c) {
            out.push(JoinedLine { part: l.part, line });
        }
    }
    out.extend(once(gutters));
    out
}

/// Lines that lie on each other (within `SURFACE_EPS`), of any building
/// and found either way, where `lying_on_each_other` and `once` have not
/// made them one, are one line as built (MODEL-018; review own-core-43
/// MATH-004 and GAP-MATH-002, decided): a line beside which a face it is a
/// line of (`faces`) is not built goes where the other has all of its
/// faces; of an edge of a roof and a line where two faces meet or a face
/// ends on a wall, both with their faces, the edge goes, but an eave stays
/// where the other roof goes on rising from it at another pitch (a level
/// break, not a gutter). `of` goes with the lines.
fn one_as_built(
    lines: Vec<JoinedLine>,
    of: Vec<(usize, Option<usize>)>,
    faces: &[Vec<(usize, usize)>],
    pieces: &[Piece],
) -> (Vec<JoinedLine>, Vec<(usize, Option<usize>)>) {
    let n = lines.len();
    let mut cut: Vec<Vec<(f64, f64)>> = vec![Vec::new(); n];
    // The pieces of every face, in plan, with their boxes.
    type Plans = Vec<(Vec<V2>, [f64; 4])>;
    let mut of_face: std::collections::BTreeMap<(usize, usize), Plans> =
        std::collections::BTreeMap::new();
    for p in pieces {
        crate::work::tick(p.polygon.len());
        let plan: Vec<V2> = p.polygon.iter().map(|q| V2::new(q[0], q[1])).collect();
        let m = boxed(&plan);
        of_face.entry((p.part, p.face)).or_default().push((plan, m));
    }
    // Whether every face of line `k` is built beside it at `p` (in plan,
    // `n` square to it).
    let built_beside = |k: usize, p: V2, n: V2| -> bool {
        faces.get(k).is_some_and(|fs| {
            fs.iter().all(|f| {
                of_face.get(f).is_some_and(|ps| {
                    ps.iter().any(|(poly, m)| {
                        crate::work::tick(poly.len());
                        [BESIDE_EPS, -BESIDE_EPS].iter().any(|&by| {
                            let q = p + n * by;
                            let r = 8.0 * POINT_EPS;
                            !(q.x < m[0] - r || q.y < m[1] - r || q.x > m[2] + r || q.y > m[3] + r)
                                && locate(poly, q) != Where::Outside
                        })
                    })
                })
            })
        })
    };
    let spans: Vec<(f64, f64)> = lines
        .iter()
        .map(|l| (l.line.a[0].min(l.line.b[0]), l.line.a[0].max(l.line.b[0])))
        .collect();
    let mut reach = XReach::new(&spans, DRAWN_EPS + SURFACE_EPS + POINT_EPS);
    for i in 0..n {
        for &j in reach.of(i) {
            crate::work::tick(1);
            let (a, b) = (&lines[i].line, &lines[j].line);
            if a.kind == b.kind {
                continue;
            }
            // On each other; or an edge within `DRAWN_EPS` of a gutter,
            // asked below (review own-core-48 MATH-007).
            let within = |x: &Line, y: &Line| overlap_within(x, y, DRAWN_EPS + SURFACE_EPS);
            let gutter = (is_edge(a.kind) && b.kind == LineKind::Gutter)
                || (is_edge(b.kind) && a.kind == LineKind::Gutter);
            let (exact, (lo, hi), (blo, bhi)) = match (overlap(a, b), overlap(b, a)) {
                (Some(x), Some(y)) => (true, x, y),
                _ if gutter => match (within(a, b), within(b, a)) {
                    (Some(x), Some(y)) => (false, x, y),
                    _ => continue,
                },
                _ => continue,
            };
            let d = V2::new(a.b[0] - a.a[0], a.b[1] - a.a[1]);
            let Some(u) = d.unit() else { continue };
            let m = 0.5 * (lo + hi);
            let p = V2::new(a.a[0], a.a[1]) + d * m;
            let (si, sj) = (built_beside(i, p, u.left()), built_beside(j, p, u.left()));
            // Apart by more than `SURFACE_EPS`, an edge is that gutter only
            // where it has no face of its own built beside it and the
            // gutter has its faces: one edge of one surface is one line.
            if !exact && (si || !sj || !is_edge(a.kind)) && (sj || !si || !is_edge(b.kind)) {
                continue;
            }
            let i_goes = match (si, sj) {
                (true, false) => false,
                (false, true) => true,
                (true, true) if is_edge(a.kind) != is_edge(b.kind) => {
                    let (edge, other) = if is_edge(a.kind) { (a, b) } else { (b, a) };
                    let edge_goes = !(edge.kind == LineKind::Eave && other.kind == LineKind::Break);
                    edge_goes == is_edge(a.kind)
                }
                _ => continue,
            };
            if i_goes {
                cut[i].push((lo, hi));
            } else {
                cut[j].push((blo, bhi));
            }
        }
    }
    let mut out = Vec::with_capacity(n);
    let mut out_of = Vec::with_capacity(n);
    for ((l, c), o) in lines.into_iter().zip(cut).zip(of) {
        for line in less(&l.line, c) {
            out.push(JoinedLine { part: l.part, line });
            out_of.push(o);
        }
    }
    (out, out_of)
}

/// Lines of two buildings (`of`: the building of each line and, for a
/// line where a face of it ends on another building, that face) that are
/// no edges of a roof and run side by side within `DRAWN_EPS` of each
/// other are one line there: the strip between them is narrower than
/// drawn and is not built (MODEL-018). Each is taken as its whole line
/// (`whole_lines`); over the stretch the two whole lines share, longer
/// than `DRAWN_EPS`, they are one line if they are within `DRAWN_EPS` of
/// each other at both of its ends (so everywhere on it), and two lines
/// over all of it if not, whether they cross, meet at an end or neither
/// (MATH-007 and GAP-MATH-001 of own-core-41, decided). Of the two the
/// line of the kind named first in MODEL-010 stays, and of two of one
/// kind the earlier building's. Returns the lines and, for every line
/// that went with a face of its own, that face's building, the face and
/// the strip in plan, convex and counter-clockwise.
fn side_by_side(
    lines: Vec<JoinedLine>,
    of: &[(usize, Option<usize>)],
) -> (Vec<JoinedLine>, Vec<(usize, usize, Poly)>) {
    let n = lines.len();
    let mut cut: Vec<Vec<(f64, f64)>> = vec![Vec::new(); n];
    let mut strips = Vec::new();
    let sub = |a: [f64; 3], b: [f64; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let at = |l: &Line, t: f64| {
        let d = sub(l.b, l.a);
        [l.a[0] + d[0] * t, l.a[1] + d[1] * t, l.a[2] + d[2] * t]
    };
    // How far `p` lies from the line through `l`, and where along it.
    let from = |l: &Line, p: [f64; 3]| {
        let d = sub(l.b, l.a);
        let l2 = dot(d, d);
        let t = dot(sub(p, l.a), d) / l2;
        let w = sub(p, at(l, t));
        (t, dot(w, w).sqrt())
    };
    // Two lines side by side come within `DRAWN_EPS` of each other along
    // a stretch of both, so their boxes in x overlap by that much: only
    // such pairs are looked at, in the order of the lines, one line's at
    // a time.
    let span = |l: &Line| (l.a[0].min(l.b[0]), l.a[0].max(l.b[0]));
    let spans: Vec<(f64, f64)> = lines.iter().map(|l| span(&l.line)).collect();
    // Each line's whole line (MODEL-018): the lines of its building and
    // kind that lie on the line through it, each on the other's to
    // `PIECE_EPS`, and touch it or one that does within it, however the
    // join parted it (as groups, each line's root); and the pairs that may
    // run side by side.
    let on = |l: &Line, m: &Line| {
        let ((s, ds), (t, dt)) = (from(l, m.a), from(l, m.b));
        let len = l.length();
        ds <= PIECE_EPS
            && dt <= PIECE_EPS
            && s.min(t) * len <= len + PIECE_EPS
            && s.max(t) * len >= -PIECE_EPS
    };
    let mut root: Vec<usize> = (0..n).collect();
    fn find(root: &mut [usize], mut k: usize) -> usize {
        while root[k] != k {
            root[k] = root[root[k]];
            k = root[k];
        }
        k
    }
    let mut pairs: Vec<(usize, usize)> = Vec::new();
    let mut reach = XReach::new(&spans, 2.0 * DRAWN_EPS);
    for i in 0..n {
        for &j in reach.of(i) {
            let (a, b) = (&lines[i], &lines[j]);
            if a.line.length() <= POINT_EPS || b.line.length() <= POINT_EPS {
                continue;
            }
            if a.part == b.part
                && a.line.kind == b.line.kind
                && on(&a.line, &b.line)
                && on(&b.line, &a.line)
            {
                let (x, y) = (find(&mut root, i), find(&mut root, j));
                root[x.max(y)] = x.min(y);
            }
            let (Some(&(bi, fi)), Some(&(bj, fj))) = (of.get(i), of.get(j)) else {
                continue;
            };
            // Lines of two buildings, and of one building a line its roof
            // has alone and one where a face of it ends on another (a
            // dormer's ridge and the gutter where its face meets the next
            // dormer's, MATH-004 of own-core-41), may be one. Two lines a
            // roof has alone are its own business, and two where its faces
            // end on others bound a strip of its own roof (two dormer
            // walls 3 mm apart): both stay (see MODEL-018).
            if !is_edge(a.line.kind)
                && !is_edge(b.line.kind)
                && (bi != bj || fi.is_some() != fj.is_some())
            {
                pairs.push((i, j));
            }
        }
    }
    let group: Vec<usize> = (0..n).map(|k| find(&mut root, k)).collect();
    let mut whole: Vec<Vec<usize>> = vec![Vec::new(); n];
    for k in 0..n {
        whole[group[k]].push(k);
    }
    for (i, j) in pairs {
        crate::work::tick(1);
        let (li, lj) = (&lines[i].line, &lines[j].line);
        let (Some(&(bi, fi)), Some(&(bj, fj))) = (of.get(i), of.get(j)) else {
            continue;
        };
        let len = li.length();
        // Where `lj` runs beside `li`, along `li`.
        let ((sa, da), (sb, db)) = (from(li, lj.a), from(li, lj.b));
        if (sb - sa).abs() * len <= POINT_EPS || da.max(db) > DRAWN_EPS + len.max(lj.length()) {
            continue;
        }
        // The two pieces' common stretch along `li`.
        let (lo, hi) = (sa.min(sb).max(0.0), sa.max(sb).min(1.0));
        if (hi - lo) * len <= POINT_EPS {
            continue;
        }
        // The two whole lines along `li`, and the stretch they share.
        let extent = |k: usize| -> (f64, f64) {
            let members = &whole[group[k]];
            crate::work::tick(members.len());
            members
                .iter()
                .flat_map(|&m| [from(li, lines[m].line.a).0, from(li, lines[m].line.b).0])
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), t| {
                    (a.min(t), b.max(t))
                })
        };
        let ((ilo, ihi), (jlo, jhi)) = (extent(i), extent(j));
        let (clo, chi) = (ilo.max(jlo), ihi.min(jhi));
        // Within `DRAWN_EPS` at both ends of the shared stretch, so
        // all along it (both are straight): one line; else two. (Within:
        // no more than it and `SURFACE_EPS`, GAP-MATH-001 of own-core-43.) Side by
        // side over more than `DRAWN_EPS` (a line that short runs beside
        // anything near it), or over any length lying on each other.
        let along_j = |s: f64| (s - sa) / (sb - sa);
        let far = |s: f64| from(li, at(lj, along_j(s))).1;
        let (far_lo, far_hi) = (far(clo), far(chi));
        let (shared, far) = ((chi - clo) * len, far_lo.max(far_hi));
        if shared.is_nan()
            || far.is_nan()
            || shared <= POINT_EPS
            || far > DRAWN_EPS + SURFACE_EPS
            || (shared <= DRAWN_EPS && far > SURFACE_EPS)
        {
            continue;
        }
        let (c0, c1) = (lo.max(clo), hi.min(chi));
        if (c1 - c0) * len <= POINT_EPS {
            continue;
        }
        // The line that goes: to its whole line's end where no more
        // than `DRAWN_EPS` of it is left beyond the shared stretch. The
        // kind named later goes, of one kind the later building's line,
        // and of one building and kind the line where its face ends on
        // another: the line its roof has alone stays.
        let j_goes = (lj.kind, bj, fj.is_some()) > (li.kind, bi, fi.is_some());
        let (glo, ghi) = if j_goes { (jlo, jhi) } else { (ilo, ihi) };
        let to_lo = if (clo - glo) * len <= DRAWN_EPS {
            glo
        } else {
            clo
        };
        let to_hi = if (ghi - chi) * len <= DRAWN_EPS {
            ghi
        } else {
            chi
        };
        let (g0, g1) = (
            if lo <= clo { to_lo } else { c0 },
            if hi >= chi { to_hi } else { c1 },
        );
        let order = |a: f64, b: f64| (a.min(b).max(0.0), a.max(b).min(1.0));
        let (gone, kept, g, k, face, building, which) = if j_goes {
            (lj, li, order(along_j(g0), along_j(g1)), (c0, c1), fj, bj, j)
        } else {
            (
                li,
                lj,
                order(g0, g1),
                order(along_j(c0), along_j(c1)),
                fi,
                bi,
                i,
            )
        };
        if g.1 <= g.0 {
            continue;
        }
        cut[which].push(g);
        if let Some(face) = face {
            let plan = |p: [f64; 3]| V2::new(p[0], p[1]);
            let corners = [
                plan(at(kept, k.0)),
                plan(at(kept, k.1)),
                plan(at(gone, g.0)),
                plan(at(gone, g.1)),
            ];
            let strip: Poly = hull(&corners)
                .into_iter()
                .map(|q| (q, Tag::Inner))
                .collect();
            if area(&strip) > POINT_EPS * POINT_EPS {
                strips.push((building, face, strip));
            }
        }
    }
    let mut out = Vec::with_capacity(n);
    for (l, c) in lines.into_iter().zip(cut) {
        for line in less(&l.line, c) {
            out.push(JoinedLine { part: l.part, line });
        }
    }
    (out, strips)
}

/// The lines whose runs in x come within `by` of a line's, line by line:
/// for line `i` the lines `j > i` in order that a sweep in x would pair
/// with it (sorted by where their runs start, each paired with those
/// after it up to the first that starts more than `by` past its end),
/// without holding every pair at once (CODE-001). A run with a NaN start
/// pairs as that sweep paired it: a negative NaN (first in the sweep)
/// with every line; a positive NaN (last) with every NaN and with the
/// lines whose sweep reaches the end.
struct XReach<'s> {
    spans: &'s [(f64, f64)],
    by: f64,
    /// The lines without a NaN start, by start (stable), and each line's
    /// place there (`usize::MAX`: a NaN start).
    order: Vec<usize>,
    place: Vec<usize>,
    /// Largest `end + by` over each node's places, a tree over `order`.
    tree: Vec<f64>,
    /// The lines with a negative and a positive NaN start.
    low_nan: Vec<usize>,
    high_nan: Vec<usize>,
    out: Vec<usize>,
    stack: Vec<(usize, usize, usize)>,
}

impl<'s> XReach<'s> {
    fn new(spans: &'s [(f64, f64)], by: f64) -> Self {
        let n = spans.len();
        let mut order: Vec<usize> = (0..n).filter(|&i| !spans[i].0.is_nan()).collect();
        order.sort_by(|&a, &b| spans[a].0.total_cmp(&spans[b].0));
        let mut place = vec![usize::MAX; n];
        for (k, &i) in order.iter().enumerate() {
            place[i] = k;
        }
        let m = order.len();
        let mut tree = vec![f64::NEG_INFINITY; 4 * m.max(1)];
        fn build(
            tree: &mut [f64],
            node: usize,
            lo: usize,
            hi: usize,
            value: &dyn Fn(usize) -> f64,
        ) {
            if hi - lo == 1 {
                tree[node] = value(lo);
                return;
            }
            let mid = (lo + hi) / 2;
            build(tree, 2 * node, lo, mid, value);
            build(tree, 2 * node + 1, mid, hi, value);
            tree[node] = tree[2 * node].max(tree[2 * node + 1]);
        }
        if m > 0 {
            crate::work::tick(m);
            build(&mut tree, 1, 0, m, &|k| spans[order[k]].1 + by);
        }
        let nan = |negative: bool| -> Vec<usize> {
            (0..n)
                .filter(|&i| spans[i].0.is_nan() && spans[i].0.is_sign_negative() == negative)
                .collect()
        };
        XReach {
            spans,
            by,
            low_nan: nan(true),
            high_nan: nan(false),
            order,
            place,
            tree,
            out: Vec::new(),
            stack: Vec::new(),
        }
    }

    /// The lines `j > i` paired with line `i`, in order.
    fn of(&mut self, i: usize) -> &[usize] {
        crate::work::tick(1);
        self.out.clear();
        let (lo, hi) = self.spans[i];
        // Where the sweep from line `j` reaches the lines with a positive
        // NaN start: no line after it starts beyond its reach.
        let last = self.order.last().map(|&k| self.spans[k].0);
        let reaches_end = |j: usize| last.is_none_or(|l| l <= self.spans[j].1 + self.by);
        if lo.is_nan() {
            if lo.is_sign_negative() {
                crate::work::tick(self.spans.len().saturating_sub(i + 1));
                self.out.extend(i + 1..self.spans.len());
            } else {
                for j in i + 1..self.spans.len() {
                    crate::work::tick(1);
                    let s = self.spans[j].0;
                    if s.is_nan() || reaches_end(j) {
                        self.out.push(j);
                    }
                }
            }
            return &self.out;
        }
        let at = self.place[i];
        // After it in the sweep: up to the first that starts beyond it.
        let reach = hi + self.by;
        for &j in &self.order[at + 1..] {
            crate::work::tick(1);
            if self.spans[j].0 > reach {
                break;
            }
            if j > i {
                self.out.push(j);
            }
        }
        // Before it in the sweep: those whose reach it lies in.
        self.stack.clear();
        if at > 0 {
            self.stack.push((1, 0, self.order.len()));
        }
        // (Each step down is counted with the line it finds: a search
        // takes the logarithm of the lines' number of steps per line.)
        while let Some((node, a, b)) = self.stack.pop() {
            if a >= at || self.tree[node] < lo {
                continue;
            }
            if b - a == 1 {
                crate::work::tick(1);
                let j = self.order[a];
                if j > i {
                    self.out.push(j);
                }
                continue;
            }
            let mid = (a + b) / 2;
            self.stack.push((2 * node + 1, mid, b));
            self.stack.push((2 * node, a, mid));
        }
        crate::work::tick(self.low_nan.len());
        self.out.extend(self.low_nan.iter().filter(|&&j| j > i));
        if reaches_end(i) {
            crate::work::tick(self.high_nan.len());
            self.out.extend(self.high_nan.iter().filter(|&&j| j > i));
        }
        self.out.sort_unstable();
        &self.out
    }
}

/// The convex hull of a few points, counter-clockwise.
fn hull(points: &[V2]) -> Vec<V2> {
    let mut p: Vec<V2> = points.to_vec();
    p.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    let mut out: Vec<V2> = Vec::with_capacity(2 * p.len());
    for pass in 0..2 {
        let start = out.len();
        for &q in &p {
            while out.len() >= start + 2 {
                let (a, b) = (out[out.len() - 2], out[out.len() - 1]);
                if (b - a).cross(q - b) <= 0.0 {
                    out.pop();
                } else {
                    break;
                }
            }
            out.push(q);
        }
        out.pop();
        if pass == 0 {
            p.reverse();
        }
    }
    out
}

/// Lines found from both sides are counted once.
fn once(lines: Vec<JoinedLine>) -> Vec<JoinedLine> {
    let mut out: Vec<JoinedLine> = Vec::new();
    // A line overlaps another only within `SURFACE_EPS` of it: only those
    // filed near its box are asked.
    let mut filed = Grid::new();
    let around = |l: &Line| {
        let r = SURFACE_EPS + POINT_EPS;
        [
            l.a[0].min(l.b[0]) - r,
            l.a[1].min(l.b[1]) - r,
            l.a[0].max(l.b[0]) + r,
            l.a[1].max(l.b[1]) + r,
        ]
    };
    for l in lines {
        let mut rest = vec![l.line.clone()];
        for o in filed
            .near(&around(&l.line))
            .into_iter()
            .filter_map(|k| out.get(k))
        {
            // A line that lies on none of what is left keeps it as it is.
            if o.line.kind != l.line.kind || rest.iter().all(|r| overlap(r, &o.line).is_none()) {
                continue;
            }
            rest = rest
                .into_iter()
                .flat_map(|r| match overlap(&r, &o.line) {
                    Some(c) => less(&r, vec![c]),
                    None => vec![r],
                })
                .collect();
        }
        for line in rest {
            filed.push(&around(&line));
            out.push(JoinedLine { part: l.part, line });
        }
    }
    out
}

#[cfg(test)]
mod tests;
