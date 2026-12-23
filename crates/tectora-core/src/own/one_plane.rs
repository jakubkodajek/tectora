//! Planes that are one as meant: a wing drawn a few centimetres off the
//! house's plane is put into it (`docs/spec/model.md`, MODEL-027), and faces
//! that lie side by side in one plane are one face (MODEL-011).

use std::borrow::Cow;

use tectora_roof::predicates::{PARALLEL_EPS, SURFACE_EPS};
use tectora_roof::{Face, Piece, Roof};

use crate::check::planes::pairs;
use crate::check::{RoofWarning, WarningKind};
use crate::geom::signed_area;
use crate::model::{Project, RoofPart};

use super::dormer::{inside_plan, piece_plane};
use super::outlines::{inner_point, merged};

/// `project` with the front eave of every wing whose plane lies within
/// [`crate::check::MERGE_TOL`] of the house's moved into that plane, and
/// the notice of each with its building.
pub(super) fn wings_in_the_house_plane(
    project: &Project,
) -> (Cow<'_, Project>, Vec<(usize, RoofWarning)>) {
    let mut out = Cow::Borrowed(project);
    let mut notices = Vec::new();
    for (k, part) in project.parts.iter().enumerate() {
        for (outer, inner, rise) in wings_of(part) {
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
