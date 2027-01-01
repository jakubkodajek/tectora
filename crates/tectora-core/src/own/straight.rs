//! A job's buildings with their corners on common lines, as a rounded
//! drawing means them (`docs/spec/model.md`, MODEL-026).

use std::borrow::Cow;

use tectora_roof::V2;
use tectora_roof::predicates::{DRAWN_EPS, segment_distance};

use crate::check::{EAVE_HEIGHT, RoofWarning, WarningKind};
use crate::geom::Point2;
use crate::model::{Dormer, EdgeDef, Project, taken_outline as outline};
use crate::result::RoofGeometry;

use super::left_out::{EMPTY, PlanBox, grown, meet};
use super::near_level::near_level;

/// Buildings nearer than this may share a wall line and are put on common
/// lines together, m: two corners rounded to centimetres that were one are
/// up to 1.42 cm apart.
const TOGETHER: f64 = 0.02;

/// A job with its walls on common lines.
pub(crate) struct Straightened<'a> {
    pub job: Cow<'a, Project>,
    /// Where the drawing does not say whether two walls are on one line, or
    /// their eaves on one height.
    doubts: Vec<Doubt>,
}

/// Two walls, each by its building and its number there, `gap` metres apart
/// in plan or, where `eaves` says so, with their eave heights.
struct Doubt {
    walls: [(usize, usize); 2],
    gap: f64,
    eaves: bool,
}

impl Straightened<'_> {
    /// Says on each roof of `geos` which of its walls may be meant
    /// otherwise ([`WarningKind::WallsNearLine`]).
    pub fn say_doubts(&self, geos: &mut [RoofGeometry]) {
        for Doubt { walls, gap, eaves } in &self.doubts {
            let [(a, v), (b, w)] = *walls;
            let named = if a == b {
                vec![(a, vec![v, w])]
            } else {
                vec![(a, vec![v]), (b, vec![w])]
            };
            for (part, edges) in named {
                if let Some(geo) = geos.get_mut(part).filter(|g| !g.faces.is_empty()) {
                    geo.warnings.push(RoofWarning {
                        edges,
                        code: eaves.then(|| EAVE_HEIGHT.to_string()),
                        ..RoofWarning::new(WarningKind::WallsNearLine, *gap)
                    });
                }
            }
        }
    }
}

/// `project` with the outlines its rounded walls stand for, itself where
/// they are drawn exactly, and each building with the step it is drawn to
/// ([`crate::model::RoofPart::drawn_to`]).
///
/// This is the one place where the own core straightens. Each of its four
/// entries calls it once, first of all, and hands only its result on: the
/// calculation ([`crate::calc::generate_project`]), the flat roof
/// ([`crate::flat::generate_project`]), the wall area
/// ([`crate::calc::wall_area`]) and the core without the pipeline round
/// it ([`super::generate_project`]). A dormer that names a wall by its two
/// corners names it where it has gone.
///
/// Every step is counted in the work bound of the running calculation, as
/// those of the roof are (`INP-004`); how many it takes says MODEL-026, "Its
/// cost".
pub(crate) fn straighten(project: &Project) -> Straightened<'_> {
    tectora_roof::work::metered(crate::work::charge, || on_common_lines(project))
}

fn on_common_lines(project: &Project) -> Straightened<'_> {
    let drawn: Vec<Vec<V2>> = project
        .parts
        .iter()
        .map(|p| outline(p).iter().map(|c| V2::new(c.x, c.y)).collect())
        .collect();
    let mut out = Cow::Borrowed(project);
    let mut doubts = Vec::new();
    let reach: Vec<f64> = (project.parts.iter())
        .map(|p| p.edges.iter().fold(0.0, |r, e| f64::max(r, e.overhang)))
        .collect();
    for group in under_one_another(together(&drawn), &drawn, &reach) {
        let rings: Vec<Vec<V2>> = group.iter().map(|&k| drawn[k].clone()).collect();
        let said: Vec<Vec<Option<V2>>> = (group.iter())
            .map(|&k| project.parts[k].edges.iter().map(says).collect())
            .collect();
        let found = tectora_roof::straighten_said(&rings, &said);
        doubts.extend(found.doubts.iter().map(|d| Doubt {
            walls: d.walls.map(|(ring, wall)| (group[ring], wall)),
            gap: d.gap,
            eaves: false,
        }));
        for (&k, &step) in group.iter().zip(&found.steps) {
            if step > 0.0 {
                out.to_mut().parts[k].drawn_to = step;
            }
        }
        // A direction said along the walls is theirs.
        for &((ring, wall), to) in &found.directions {
            let e = &mut out.to_mut().parts[group[ring]].edges[wall];
            if let (Some(from), Some(said)) = (says(e), e.direction_rad.as_mut()) {
                *said += from.cross(to).atan2(from.dot(to));
            }
        }
        let Some(straight) = found.outlines else {
            continue;
        };
        let job = out.to_mut();
        for (&k, ring) in group.iter().zip(&straight) {
            for (e, c) in job.parts[k].edges.iter_mut().zip(ring) {
                e.start = Point2::new(c.x, c.y);
            }
        }
        let moved: Vec<(V2, V2)> = rings
            .iter()
            .flatten()
            .copied()
            .zip(straight.iter().flatten().copied())
            .collect();
        // The records are looked up as drawn: one group may not find a
        // record another has moved.
        for (d, named) in job.dormers.iter_mut().zip(&project.dormers) {
            follow(d, named, &moved);
        }
    }
    for (k, part) in out.parts.iter().enumerate() {
        doubts.extend(near_level(part).into_iter().map(|(walls, gap)| Doubt {
            walls: walls.map(|w| (k, w)),
            gap,
            eaves: true,
        }));
    }
    Straightened { job: out, doubts }
}

/// The direction the wall `e` says it runs (MODEL-021).
fn says(e: &EdgeDef) -> Option<V2> {
    e.direction_rad.map(|d| V2::new(d.cos(), d.sin()))
}

/// Moves the corners the dormer `named` records of its wall with the
/// corners of the outlines they lie on.
pub(super) fn follow(d: &mut Dormer, named: &Dormer, moved: &[(V2, V2)]) {
    let (Some(record), Some(drawn)) = (d.host_wall.as_mut(), named.host_wall) else {
        return;
    };
    for (corner, at) in record.iter_mut().zip(drawn) {
        let off = |from: V2| (from - V2::new(at.x, at.y)).len();
        let near = (moved.iter()).min_by(|a, b| off(a.0).total_cmp(&off(b.0)));
        if let Some((_, to)) = near.filter(|(from, _)| off(*from) <= DRAWN_EPS) {
            *corner = Point2::new(to.x, to.y);
        }
    }
}

/// The outlines in groups whose boxes in plan lie within [`TOGETHER`] of
/// each other: what stands apart is drawn apart.
fn together(rings: &[Vec<V2>]) -> Vec<Vec<usize>> {
    let mut groups: Vec<(Vec<usize>, PlanBox)> = Vec::new();
    for (k, ring) in rings.iter().enumerate() {
        let around = |b, p: &V2| grown(b, p.x, p.y, TOGETHER / 2.0);
        let mut here = (vec![k], ring.iter().fold(EMPTY, around));
        // Taking a group in widens the box, which may then reach another.
        while let Some(j) = (groups.iter()).position(|(_, b)| meet(*b, here.1)) {
            let (members, b) = groups.swap_remove(j);
            here.0.extend(members);
            let low = grown(here.1, b[0], b[1], 0.0);
            here.1 = grown(low, b[2], b[3], 0.0);
        }
        here.0.sort_unstable();
        groups.push(here);
    }
    groups.into_iter().map(|(members, _)| members).collect()
}

/// `groups` with those made one whose roofs can meet: a building of one is as
/// near to one of the other, in every pose, as their overhangs (`reach`) come at
/// a corner. Fronts on one line there carry one plane (MODEL-018), which
/// they would not a millimetre apart.
fn under_one_another(
    mut groups: Vec<Vec<usize>>,
    rings: &[Vec<V2>],
    reach: &[f64],
) -> Vec<Vec<usize>> {
    let boxes: Vec<PlanBox> = (rings.iter().zip(reach))
        .map(|(ring, r)| {
            let by = std::f64::consts::SQRT_2 * r + TOGETHER / 2.0;
            ring.iter().fold(EMPTY, |b, p| grown(b, p.x, p.y, by))
        })
        .collect();
    let near = |i: usize, k: usize| {
        if !meet(boxes[i], boxes[k]) {
            return false;
        }
        let by = std::f64::consts::SQRT_2 * (reach[i] + reach[k]) + TOGETHER;
        let (a, b) = (&rings[i], &rings[k]);
        crate::work::tick(2 * a.len() * b.len());
        let corner_near = |a: &[V2], b: &[V2]| {
            (a.iter()).any(|p| {
                (0..b.len()).any(|j| segment_distance(*p, b[j], b[(j + 1) % b.len()]) <= by)
            })
        };
        corner_near(a, b) || corner_near(b, a)
    };
    // Each building's group, and every pair asked once.
    let mut of = vec![0; rings.len()];
    for (g, members) in groups.iter().enumerate() {
        members.iter().for_each(|&k| of[k] = g);
    }
    for i in 0..rings.len() {
        crate::work::tick(rings.len());
        for k in i + 1..rings.len() {
            let (to, from) = (of[i].min(of[k]), of[i].max(of[k]));
            if to != from && near(i, k) {
                let more = std::mem::take(&mut groups[from]);
                more.iter().for_each(|&m| of[m] = to);
                groups[to].extend(more);
            }
        }
    }
    groups.retain(|g| !g.is_empty());
    groups.iter_mut().for_each(|g| g.sort_unstable());
    groups
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::RoofPart;

    fn building(corners: &[(f64, f64)], deg: f64) -> RoofPart {
        let (s, c) = f64::to_radians(deg).sin_cos();
        let cm = |v: f64| (v * 100.0).round() / 100.0;
        let wall = |&(x, y): &(f64, f64)| {
            let start = Point2::new(cm(x * c - y * s), cm(x * s + y * c));
            crate::edit::plain_edge(start, 40.0, 3.0, 0.0)
        };
        RoofPart::new("B", corners.iter().map(wall).collect())
    }

    /// Two buildings side by side, their fronts on one line, turned by 23
    /// degrees and drawn to centimetres (MODEL-026): the fronts are one
    /// line again, and the dormer that names the second front by its two
    /// corners names it where these have gone.
    #[test]
    fn a_dormer_follows_its_wall_onto_the_common_line() {
        let house = [
            (0.0, 0.0),
            (7.0, 0.0),
            (7.0, 6.0),
            (3.0, 6.0),
            (3.0, 8.0),
            (0.0, 8.0),
        ];
        let garage = [(7.0, 0.0), (11.0, 0.0), (11.0, 5.0), (7.0, 5.0)];
        let mut job = Project::new("two buildings");
        job.parts = vec![building(&house, 23.0), building(&garage, 23.0)];
        let front = |p: &Project| [p.parts[1].edges[0].start, p.parts[1].edges[1].start];
        job.dormers.push(Dormer {
            edges: Vec::new(),
            end: Point2::new(0.0, 0.0),
            host_wall: Some(front(&job)),
        });
        let out = straighten(&job).job;
        let at = |k: usize, e: usize| {
            let p = out.parts[k].edges[e].start;
            V2::new(p.x, p.y)
        };
        let along = at(1, 1) - at(0, 0);
        for corner in [at(0, 1), at(1, 0)] {
            let off = along.cross(corner - at(0, 0)) / along.len();
            assert!(off.abs() < 1e-9, "{off}");
        }
        assert_ne!(front(&out), front(&job));
        assert_eq!(out.dormers[0].host_wall, Some(front(&out)));
    }

    /// Two buildings turned by every tenth of a degree and drawn to
    /// centimetres, the front of the second 2 cm behind the first's
    /// (MODEL-026): of a step of 2 cm so little may be left that it is not
    /// told from one line. Wherever the fronts are put on one, and where they
    /// might be, both buildings say so, each of its own front, with one gap;
    /// where neither has a roof, neither says anything.
    #[test]
    fn two_buildings_that_may_be_in_line_both_say_so() {
        let house = [(0.0, 0.0), (7.0, 0.0), (7.0, 6.0), (0.0, 6.0)];
        let mut said = 0;
        for deg in 1..900 {
            let garage = [(7.0, 0.02), (11.0, 0.02), (11.0, 5.0), (7.0, 5.0)];
            let mut job = Project::new("two buildings");
            let deg = f64::from(deg) / 10.0;
            job.parts = vec![building(&house, deg), building(&garage, deg)];
            let found = straighten(&job);
            let fronts = |d: &&Doubt| d.walls == [(0, 0), (1, 0)];
            let Some(d) = found.doubts.iter().find(fronts) else {
                let at = |k: usize, e: usize| {
                    let p = found.job.parts[k].edges[e].start;
                    V2::new(p.x, p.y)
                };
                let along = at(0, 1) - at(0, 0);
                let back = along.cross(at(1, 1) - at(0, 0)) / along.len();
                assert!(back > 1e-3, "{deg}: on one line and not said");
                continue;
            };
            said += 1;
            let mut none = vec![RoofGeometry::default(); 2];
            found.say_doubts(&mut none);
            assert!(none.iter().all(|g| g.warnings.is_empty()));
            let geos = crate::calc::generate_project(&job);
            for g in &geos {
                let near = |w: &&RoofWarning| w.kind == WarningKind::WallsNearLine;
                let w = g.warnings.iter().filter(near).find(|w| w.edges == [0]);
                assert_eq!(w.map(|w| w.value), Some(d.gap), "{deg}");
            }
        }
        assert!(said > 0);
    }
}
