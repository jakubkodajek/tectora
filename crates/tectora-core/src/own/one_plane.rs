//! Planes that are one as meant: a wing drawn a few centimetres off the
//! house's plane is put into it (`docs/spec/model.md`, MODEL-027), and faces
//! that lie side by side in one plane are one face (MODEL-011).

use std::borrow::Cow;

use tectora_roof::predicates::{
    CM_SHIFT, CM_SHIFT_SLACK, DRAWN_EPS, PARALLEL_EPS, SURFACE_EPS, meet,
};
use tectora_roof::{Face, Piece, Roof, V2};

use crate::check::planes::pairs;
use crate::check::{RoofWarning, WarningKind};
use crate::geom::{Point2, signed_area};
use crate::model::{Project, RoofPart};

use super::dormer::{inside_plan, piece_plane};
use super::outlines::{inner_point, merged};
use super::straight::follow;

/// `project` with the front eave of every wing whose plane lies within
/// [`crate::check::MERGE_TOL`] of the house's moved into that plane, and
/// the notice of each with its building. A front, or a piece of the house's
/// wall, that is drawn askew to the wall it is one plane with is put along it
/// first ([`Askew`]).
pub(super) fn wings_in_the_house_plane(
    project: &Project,
) -> (Cow<'_, Project>, Vec<(usize, RoofWarning)>) {
    let mut out = Cow::Borrowed(project);
    let mut notices = Vec::new();
    for (k, part) in project.parts.iter().enumerate() {
        let askew = Askew::of(part);
        let fronts = askew.fronts_along_the_house();
        for (outer, inner, rise) in wings_of(&fronts) {
            let front = [outer, (outer + 1) % part.edges.len()];
            let front = front.map(|e| (e, fronts.edges[e].start)).into_iter();
            put_corners(&mut out, k, front.chain(askew.pieces_of(inner)));
            if rise.abs() > SURFACE_EPS {
                out.to_mut().parts[k].edges[outer].eave_height -= rise;
            }
            notices.push((
                k,
                RoofWarning {
                    edges: vec![outer, inner],
                    ..RoofWarning::new(WarningKind::MergedPlanes, rise.abs())
                },
            ));
        }
    }
    (out, notices)
}

/// Puts `corners` of building `k` of the job `out` where they are given, and
/// with them the corners a dormer names its wall by.
fn put_corners(
    out: &mut Cow<'_, Project>,
    k: usize,
    corners: impl Iterator<Item = (usize, Point2)>,
) {
    let v2 = |p: Point2| V2::new(p.x, p.y);
    for (e, to) in corners {
        let from = out.parts[k].edges[e].start;
        if from == to {
            continue;
        }
        let job = out.to_mut();
        job.parts[k].edges[e].start = to;
        crate::work::tick(job.dormers.len());
        for d in &mut job.dormers {
            let named = d.clone();
            follow(d, &named, &[(v2(from), v2(to))]);
        }
    }
}

/// A building whose walls may be drawn a little askew to each other. No plane
/// is one with another that is turned against it: a front askew by a few
/// millimetres would run a hair under the house's plane, or through it
/// (`MODEL-027`).
struct Askew<'a> {
    part: &'a RoofPart,
    /// 1 where the building lies to the left of its walls, -1 where it is
    /// drawn clockwise.
    inward: f64,
}

impl<'a> Askew<'a> {
    fn of(part: &'a RoofPart) -> Self {
        let inward = signed_area(&part.outline()).signum();
        Askew { part, inward }
    }

    fn start(&self, k: usize) -> V2 {
        let at = self.part.edges[k % self.part.edges.len()].start;
        V2::new(at.x, at.y)
    }

    fn side(&self, k: usize) -> V2 {
        self.start(k + 1) - self.start(k)
    }

    /// The direction of wall `k` where it is long and sloped.
    fn sloped(&self, k: usize) -> Option<V2> {
        let e = &self.part.edges[k];
        let sloped = !e.is_gable() && e.direction_rad.is_none();
        (sloped && self.side(k).len() > DRAWN_EPS).then_some(())?;
        self.side(k).unit()
    }

    /// The ends of wall `k` on the line along `d` through `p`, where the
    /// walls beside it meet that line; `None` where one of them went farther
    /// than [`CM_SHIFT`].
    fn on_line(&self, k: usize, d: V2, p: V2) -> Option<[(usize, Point2); 2]> {
        let n = self.part.edges.len();
        let (across, at) = (d.left(), d.left().dot(p));
        let end = |corner: usize, beside: usize| {
            let from = self.start(corner);
            let by = self.side(beside).unit()?.left();
            let to = meet(across, at, by, by.dot(from))?;
            let near = (to - from).len() <= CM_SHIFT + CM_SHIFT_SLACK;
            near.then_some((corner, Point2::new(to.x, to.y)))
        };
        Some([end(k, (k + n - 1) % n)?, end((k + 1) % n, (k + 1) % n)?])
    }

    /// Whether something of the building stands out before wall `k` beside it:
    /// at an inside corner the outline goes on outwards. A front of a wing has
    /// none, a wall of the house beside a wing has one.
    fn stands_behind(&self, k: usize) -> bool {
        let n = self.part.edges.len();
        let turns = |a: usize, b: usize| self.side(a).cross(self.side(b)) * self.inward;
        turns((k + n - 1) % n, k) < 0.0 || turns(k, (k + 1) % n) < 0.0
    }

    /// How far the plane of wall `i` is from that of wall `k` of its pitch,
    /// upright, over the middle of `k`.
    fn apart(&self, k: usize, i: usize) -> f64 {
        let middle = |w: usize| (self.start(w) + self.start(w + 1)) * 0.5;
        let out = |w: usize| self.side(w).unit().map(|d| d.left() * -self.inward);
        let (a, b) = (&self.part.edges[k], &self.part.edges[i]);
        let behind = out(i).map_or(0.0, |m| m.dot(middle(k) - middle(i)));
        let lower = a.overhang - b.overhang + behind;
        (a.eave_height - b.eave_height + a.pitch_deg.to_radians().tan() * lower).abs()
    }

    /// The wall of the house the wall `k` is askew to, by its direction: one
    /// of its pitch and direction with a wing beside it. No other front is
    /// one to a front, whatever it is askew to; a piece of the house's wall may
    /// go along any. Of several the one in whose plane it lies
    /// as meant, and of those the one it is askew to the least.
    fn house_wall(&self, k: usize) -> Option<V2> {
        let (n, edges) = (self.part.edges.len(), &self.part.edges);
        let front = self.sloped(k)?;
        let same_pitch =
            |i: usize| (edges[i].pitch_deg - edges[k].pitch_deg).abs() <= crate::check::SAME_PITCH;
        let piece = self.stands_behind(k);
        let far = |i: usize| self.apart(k, i) >= crate::check::MERGE_TOL;
        (1..n)
            .map(|i| (k + i) % n)
            .filter(|&i| same_pitch(i) && (piece || self.stands_behind(i)))
            .filter_map(|i| Some((far(i), self.sloped(i).filter(|d| d.dot(front) > 0.0)?)))
            .min_by(|(a, d), (b, e)| {
                let askew = |d: &V2| d.cross(front).abs();
                a.cmp(b).then(askew(d).total_cmp(&askew(e)))
            })
            .map(|(_, d)| d)
    }

    /// The building with every front of a wing (a sloped wall between two
    /// gables) that is askew to the wall of the house behind it turned along
    /// that wall, about its middle: the plan before the house stays as large.
    fn fronts_along_the_house(&self) -> Cow<'a, RoofPart> {
        let (n, edges) = (self.part.edges.len(), &self.part.edges);
        let mut out = Cow::Borrowed(self.part);
        if n < 4 {
            return out;
        }
        for k in 0..n {
            let between = edges[(k + n - 1) % n].is_gable() && edges[(k + 1) % n].is_gable();
            let Some(front) = self.sloped(k).filter(|_| between) else {
                continue;
            };
            crate::work::tick(n);
            let askew = |d: &V2| d.cross(front).abs() > PARALLEL_EPS;
            let Some(house) = self.house_wall(k).filter(askew) else {
                continue;
            };
            let middle = (self.start(k) + self.start(k + 1)) * 0.5;
            for (corner, to) in self.on_line(k, house, middle).into_iter().flatten() {
                out.to_mut().edges[corner].start = to;
            }
        }
        out
    }

    /// The corners of the other pieces of the house's wall `inner` that are
    /// askew to it, put on its line.
    fn pieces_of(&self, inner: usize) -> Vec<(usize, Point2)> {
        let edges = &self.part.edges;
        let Some(d) = self.sloped(inner) else {
            return Vec::new();
        };
        let one = |k: &usize| {
            let (a, b) = (&edges[*k], &edges[inner]);
            let along = self.sloped(*k).filter(|e| e.dot(d) > 0.0);
            along.is_some_and(|e| e.cross(d).abs() > PARALLEL_EPS)
                && (a.pitch_deg - b.pitch_deg).abs() <= crate::check::SAME_PITCH
                && (a.eave_height - b.eave_height).abs() <= SURFACE_EPS
                && (a.overhang - b.overhang).abs() <= SURFACE_EPS
        };
        let on_it = |k| self.on_line(k, d, self.start(inner));
        (0..edges.len())
            .filter(one)
            .filter_map(on_it)
            .flatten()
            .collect()
    }
}

/// The wings of `part` in the house's plane as meant: the front wall, the
/// house wall and how much higher the front wall's plane is, m.
fn wings_of(part: &RoofPart) -> Vec<(usize, usize, f64)> {
    let n = part.edges.len();
    crate::work::tick(n * n);
    // The planes are compared from outside a building drawn
    // counter-clockwise; drawn the other way wall `k` is wall `n - 1 - k`.
    let reversed = signed_area(&part.outline()) < 0.0;
    let turned = reversed.then(|| {
        let mut p = part.clone();
        p.normalize_ccw();
        p
    });
    let edge = |k: usize| if reversed { n - 1 - k } else { k };
    pairs(turned.as_ref().unwrap_or(part))
        .into_iter()
        .map(|p| (edge(p.outer), edge(p.inner), p.rise))
        .collect()
}

/// Puts the faces of `roof` that lie side by side in one plane together
/// (MODEL-011), so that whatever stands on them later stands on one face.
/// `alike` says whether two of the walls may be reported as one (their
/// material). The face goes by the wall that rises furthest in.
pub(super) fn one_face_per_plane(roof: &mut Roof, alike: impl Fn(usize, usize) -> bool) {
    let first = planes_shared(roof, alike);
    if first.iter().enumerate().all(|(i, f)| i == *f) {
        return;
    }
    let mut faces = Vec::with_capacity(roof.faces.len());
    for (lead, face) in roof.faces.iter().enumerate() {
        if first[lead] != lead {
            continue;
        }
        let members: Vec<usize> = (lead..first.len()).filter(|&k| first[k] == lead).collect();
        if members.len() == 1 {
            faces.push(face.clone());
        } else {
            faces.extend(put_together(roof, &members));
        }
    }
    roof.faces = faces;
}

/// The faces `members` of `roof`, which lie in one plane, with those side by
/// side as one; as they are where they lie round a hole.
fn put_together(roof: &Roof, members: &[usize]) -> Vec<Face> {
    let as_they_are = || members.iter().map(|&k| roof.faces[k].clone()).collect();
    let pieces: Vec<Piece> = (members.iter())
        .map(|&k| Piece {
            part: 0,
            face: k,
            polygon: roof.faces[k].polygon.clone(),
            area: roof.faces[k].area,
        })
        .collect();
    let outlines = merged(&pieces.iter().collect::<Vec<_>>());
    if outlines.len() >= pieces.len() {
        return as_they_are();
    }
    let low = |k: usize| {
        let heights = roof.faces[k].polygon.iter().map(|v| v[2]);
        heights.fold(f64::INFINITY, f64::min)
    };
    let mut out = Vec::with_capacity(outlines.len());
    for o in outlines {
        let within = (members.iter().copied())
            .filter(|&k| inside_plan(&o.polygon, inner_point(&roof.faces[k].polygon)));
        // The first of those from the highest eave.
        let Some(of) = within.reduce(|a, b| if low(b) > low(a) + SURFACE_EPS { b } else { a })
        else {
            return as_they_are();
        };
        out.push(Face {
            polygon: o.polygon,
            area: o.area,
            ..roof.faces[of].clone()
        });
    }
    out
}

/// Per face of `roof` the first face that lies in its plane and is `alike`,
/// itself where none is.
fn planes_shared(roof: &Roof, alike: impl Fn(usize, usize) -> bool) -> Vec<usize> {
    let planes: Vec<_> = (roof.faces.iter())
        .map(|f| piece_plane(&f.polygon))
        .collect();
    let one = |i: usize, j: usize| {
        let (Some(a), Some(b)) = (planes[i], planes[j]) else {
            return false;
        };
        // Compared where the second face lies.
        let q = roof.faces[j].polygon[0];
        let at = |p: [f64; 3]| p[0] * q[0] + p[1] * q[1] + p[2];
        (a[0] - b[0]).hypot(a[1] - b[1]) <= PARALLEL_EPS
            && (at(a) - at(b)).abs() <= SURFACE_EPS
            && alike(roof.faces[i].wall, roof.faces[j].wall)
    };
    let mut first: Vec<usize> = Vec::with_capacity(planes.len());
    for j in 0..planes.len() {
        crate::work::tick(j);
        let i = (0..j).find(|&i| first[i] == i && one(i, j));
        first.push(i.unwrap_or(j));
    }
    first
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Dormer;

    /// The front of a wing in the house's plane drawn 1 cm askew goes along
    /// the house about its middle, 5 mm for each end (MODEL-027), and the
    /// dormer that names it by its two corners goes with it.
    #[test]
    fn a_dormer_follows_the_front_of_a_wing_along_the_house() {
        const GABLE: f64 = 90.0;
        let walls = [
            (5.0, 0.0, 40.0, 2.9),
            (10.0, 0.01, GABLE, 5.0),
            (10.0, 2.5, 40.0, 5.0),
            (15.0, 2.5, GABLE, 5.0),
            (15.0, 7.5, 40.0, 5.0),
            (0.0, 7.5, GABLE, 5.0),
            (0.0, 2.5, 40.0, 5.0),
            (5.0, 2.5, GABLE, 5.0),
        ];
        let wall =
            |&(x, y, pitch, eave)| crate::edit::plain_edge(Point2::new(x, y), pitch, eave, 0.5);
        let mut job = Project::new("a wing");
        job.parts = vec![RoofPart::new("A", walls.iter().map(wall).collect())];
        let front = |p: &Project| [0, 1].map(|k| p.parts[0].edges[k].start);
        job.dormers.push(Dormer {
            edges: Vec::new(),
            end: Point2::new(0.0, 0.0),
            host_wall: Some(front(&job)),
        });
        let (out, notices) = wings_in_the_house_plane(&job);
        assert_eq!(notices.len(), 1);
        for (at, x) in front(&out).into_iter().zip([5.0, 10.0]) {
            let off = V2::new(at.x - x, at.y - 0.005).len();
            assert!(off < 1e-9, "{at:?}");
        }
        assert_eq!(out.dormers[0].host_wall, Some(front(&out)));
    }
}
