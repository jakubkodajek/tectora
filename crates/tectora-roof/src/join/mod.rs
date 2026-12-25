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
pub mod dormer_ends;
mod hidden;
mod pairs;
mod prepare;
mod strips;
mod window;

pub use window::{FromAbove, WindowPlan};

use crate::geom::boxes::apart;
use crate::geom::poly::{Plane, Poly, area};
use crate::predicates::POINT_EPS_X16;
use crate::predicates::V2;
use crate::roof::{Line, LineKind, Roof, RoofError, Wall};

pub use cut::FaceCut;
use cut::{cut_by, joined, start};
use prepare::{Part, one_plane_measured_square, prepare};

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

/// Two eave walls, each by its building and its number there, and how far
/// apart in height their eaves are.
pub type NearLevel = ([(usize, usize); 2], f64);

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
    /// The faces as the other buildings cut them in the last join, and
    /// the dormers of that join: the same for a join of the same parts,
    /// whatever its blocks.
    starts: Option<(Vec<DormerKey>, Vec<cut::FaceStart>)>,
}

impl<'a> Joiner<'a> {
    pub fn new(buildings: &'a [Building<'a>]) -> Self {
        Joiner {
            buildings,
            parts: Vec::new(),
            keys: Vec::new(),
            starts: None,
        }
    }

    /// [`join_all`] of the buildings with `dormers` and `blocks`.
    pub fn join(
        &mut self,
        dormers: &[Dormer<'a>],
        blocks: &[Block<'_>],
    ) -> Result<Joined, RoofError> {
        let all = self.ready(dormers)?;
        let key = self.keys[..dormers.len()].to_vec();
        let mut starts = match self.starts.take() {
            Some((k, found)) if k == key => Some(found),
            _ => None,
        };
        let out = joined(
            &all,
            dormers.len(),
            &self.parts[..all.len()],
            blocks,
            &mut starts,
        );
        self.starts = starts.map(|found| (key, found));
        out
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
                            && !apart(&parts[a].boxes[fi], m, POINT_EPS_X16)
                            && one_plane_measured_square(plane, gplane, gplan[0])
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

    /// The eave walls of every two buildings whose overhangs cross and whose
    /// eaves are less than `below` apart in height and not at one, each wall by
    /// its building and its number there, with the difference (MODEL-018).
    pub fn near_level(&mut self, below: f64) -> Result<Vec<NearLevel>, RoofError> {
        self.ready(&[])?;
        let houses = &self.parts[..self.buildings.len()];
        let mut out = Vec::new();
        for (b, pb) in houses.iter().enumerate() {
            for (a, pa) in houses[..b].iter().enumerate() {
                let near = prepare::near_level(pa, pb, below).into_iter();
                out.extend(near.map(|([v, w], gap)| ([(a, v), (b, w)], gap)));
            }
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
            if k + 1 == houses {
                prepare::on_one_level(&mut self.parts);
            }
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
/// line are one line within it wherever they are put together (MODEL-025;:
/// the join cuts faces in an order that depends on the pose, and the ends
/// it leaves differ by up to a few micrometres, 1.04e-7 m and 1.26e-6 m
/// seen; ten micrometres is still a hundredth of what is drawn,
/// `DRAWN_EPS`, so no line drawn apart is one).
pub const PIECE_EPS: f64 = 1e-5;

#[cfg(test)]
mod tests;
