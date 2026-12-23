//! A job's buildings with their corners on common lines, as a rounded
//! drawing means them (`docs/spec/model.md`, MODEL-026).

use std::borrow::Cow;

use tectora_roof::V2;
use tectora_roof::predicates::DRAWN_EPS;

use crate::geom::Point2;
use crate::model::{Dormer, Project};

use super::left_out::{EMPTY, PlanBox, grown, meet};
use super::walls::outline;

/// Buildings nearer than this may share a wall line and are put on common
/// lines together, m: two corners rounded to centimetres that were one are
/// up to 1.42 cm apart.
const TOGETHER: f64 = 0.02;

/// `project` with the outlines its rounded walls stand for, itself where
/// they are drawn exactly. A dormer that names a wall by its two corners
/// names it where it has gone.
///
/// Every step is counted in the work bound of the running calculation, as
/// those of the roof are (`INP-004`).
pub(crate) fn straightened(project: &Project) -> Cow<'_, Project> {
    tectora_roof::work::metered(crate::work::charge, || on_common_lines(project))
}

fn on_common_lines(project: &Project) -> Cow<'_, Project> {
    let drawn: Vec<Vec<V2>> = project
        .parts
        .iter()
        .map(|p| outline(p).iter().map(|c| V2::new(c.x, c.y)).collect())
        .collect();
    let mut out = Cow::Borrowed(project);
    for group in together(&drawn) {
        let rings: Vec<Vec<V2>> = group.iter().map(|&k| drawn[k].clone()).collect();
        let Some(straight) = tectora_roof::straightened(&rings) else {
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
    out
}

/// Moves the corners the dormer `named` records of its wall with the
/// corners of the outlines they lie on.
fn follow(d: &mut Dormer, named: &Dormer, moved: &[(V2, V2)]) {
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
        let out = straightened(&job);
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
}
