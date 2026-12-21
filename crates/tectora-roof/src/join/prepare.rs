//! One building prepared for the join: its pieces, its solid, and the
//! tests of two buildings against each other.

use crate::geom::boxes::{apart, boxed, span};
use crate::geom::poly::all_without;
use crate::geom::poly::{Plane, Poly, Tag, area, clean, clip, common, triangles};
use crate::predicates::POINT_EPS_SQ;
use crate::predicates::{AREA_EPS, DRAWN_EPS, PARALLEL_EPS, POINT_EPS, SURFACE_EPS, V2};
use crate::roof::RoofError;

use super::Building;
use super::cut::start;
use super::strips::without_narrow_strips;

/// One building prepared for the join.
pub(super) struct Part {
    /// The wall outline, counter-clockwise.
    pub(super) walls: Vec<V2>,
    /// The eave outline.
    pub(super) eaves: Vec<V2>,
    /// For every face: its plan outline and its plane.
    pub(super) faces: Vec<(Vec<V2>, Plane)>,
    /// For every face the box of its plan outline: lowest and highest
    /// `x` and `y`.
    pub(super) boxes: Vec<[f64; 4]>,
    /// The box of the walls, the eave outline and every face together.
    pub(super) around: [f64; 4],
    /// For every face its triangles (inner tags only).
    pub(super) whole: Vec<Vec<Poly>>,
    /// For every face its triangles within the wall outline: what of the
    /// building's solid lies under the face.
    pub(super) solid: Vec<Vec<Poly>>,
    /// For every face its triangles outside the wall outline: its overhang.
    pub(super) strip: Vec<Vec<Poly>>,
    /// For every face the height of its wall's eave.
    eave: Vec<f64>,
    /// A dormer's host plane: there is only what lies above it.
    pub(super) above: Option<Plane>,
}

/// `tris` where `plane` lies above `host`, the cut tagged `tag`.
pub(super) fn above_host(tris: &[Poly], plane: &Plane, host: &Plane, tag: Tag) -> Vec<Poly> {
    let d = plane.g - host.g;
    let l = d.len();
    if l <= PARALLEL_EPS {
        return if plane.c > host.c + SURFACE_EPS {
            tris.to_vec()
        } else {
            Vec::new()
        };
    }
    tris.iter()
        .map(|t| clip(t, d * (-1.0 / l), (plane.c - host.c) / l, tag))
        .filter(|t| !t.is_empty())
        .collect()
}

pub(super) fn prepare(k: usize, b: &Building<'_>, above: Option<Plane>) -> Result<Part, RoofError> {
    let walls = clean(&b.walls.iter().map(|w| w.a).collect::<Vec<_>>());
    if walls.len() < 3 {
        return Err(RoofError::Input("fewer than three walls"));
    }
    let wall_tris = triangles(&walls, |i| Tag::Wall(k, i))?;
    let wall_boxes: Vec<[f64; 4]> = wall_tris.iter().map(span).collect();
    let mut faces = Vec::with_capacity(b.roof.faces.len());
    let (mut whole, mut solid, mut strip, mut eave) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for f in &b.roof.faces {
        let plan = clean(
            &f.polygon
                .iter()
                .map(|p| V2::new(p[0], p[1]))
                .collect::<Vec<_>>(),
        );
        let plane = Plane::of(&f.polygon).ok_or(RoofError::Internal("a face has no plane"))?;
        let tris = if plan.len() < 3 {
            Vec::new()
        } else {
            triangles(&plan, |_| Tag::Inner)?
        };
        // A triangle of the walls whose box lies clear of the face's has
        // nothing in common with any piece of it.
        let m = boxed(&plan);
        crate::work::tick(wall_tris.len());
        let near: Vec<&Poly> = wall_tris
            .iter()
            .zip(&wall_boxes)
            .filter(|(_, o)| !apart(&m, o, 2.0 * POINT_EPS))
            .map(|(w, _)| w)
            .collect();
        let mut under = Vec::new();
        for t in &tris {
            for w in &near {
                let c = common(w, t);
                if !c.is_empty() {
                    under.push(c);
                }
            }
        }
        let mut over: Vec<Poly> = tris.clone();
        for w in &near {
            all_without(&mut over, w);
        }
        faces.push((plan, plane));
        whole.push(tris);
        solid.push(under);
        strip.push(over);
        eave.push(
            b.walls
                .get(f.wall)
                .and_then(|w| w.profile.first_knot())
                .unwrap_or(f64::NEG_INFINITY),
        );
    }
    // Where one roof of the building runs under the overhang of another
    // (MODEL-017) the solid ends at the lower one: the overhang above it
    // is a surface only.
    let full = solid.clone();
    let boxes: Vec<[f64; 4]> = faces.iter().map(|(plan, _)| boxed(plan)).collect();
    let full_boxes: Vec<Vec<[f64; 4]>> =
        full.iter().map(|l| l.iter().map(span).collect()).collect();
    for (gi, under) in solid.iter_mut().enumerate() {
        let (gplan, gplane): &(Vec<V2>, Plane) = &faces[gi];
        if gplan.len() < 3 {
            continue;
        }
        let mut under_boxes: Vec<[f64; 4]> = under.iter().map(span).collect();
        for (hi, (hplan, hplane)) in faces.iter().enumerate() {
            crate::work::tick(1);
            if hi == gi || hplan.len() < 3 || one_plane_measured_square(gplane, hplane, hplan[0]) {
                continue;
            }
            // Two faces whose boxes lie clear of each other cut nothing
            // from each other: `common` would find every pair of their
            // pieces apart.
            if under.is_empty() || apart(&boxes[gi], &boxes[hi], 2.0 * POINT_EPS) {
                continue;
            }
            let d = gplane.g - hplane.g;
            let l = d.len();
            if l <= PARALLEL_EPS && hplane.at(hplan[0]) >= gplane.at(hplan[0]) {
                continue;
            }
            for (t, m) in full[hi].iter().zip(&full_boxes[hi]) {
                crate::work::tick(under_boxes.len());
                // What is cut lies within the triangle it is cut from: a
                // triangle clear of every piece cuts nothing.
                if under_boxes.iter().all(|o| apart(m, o, 2.0 * POINT_EPS)) {
                    continue;
                }
                let cutter = if l <= PARALLEL_EPS {
                    t.clone()
                } else {
                    clip(t, d * (-1.0 / l), (gplane.c - hplane.c) / l, Tag::Inner)
                };
                if cutter.is_empty() {
                    continue;
                }
                all_without(under, &cutter);
                under_boxes = under.iter().map(span).collect();
            }
        }
    }
    if let Some(host) = &above {
        for (gi, (_, plane)) in faces.iter().enumerate() {
            for set in [&mut whole, &mut strip] {
                set[gi] = above_host(&set[gi], plane, host, Tag::Inner);
            }
            solid[gi] = above_host(&solid[gi], plane, host, Tag::End(k));
        }
    }
    let eaves = clean(&b.roof.outline);
    let around = boxes
        .iter()
        .chain([&boxed(&walls), &boxed(&eaves)])
        .fold(boxed(&[]), |m, o| {
            [
                m[0].min(o[0]),
                m[1].min(o[1]),
                m[2].max(o[2]),
                m[3].max(o[3]),
            ]
        });
    let mut part = Part {
        above,
        walls,
        eaves,
        faces,
        boxes,
        around,
        whole,
        solid,
        strip,
        eave,
    };
    // A dormer whose roof above its host, taken alone, is nowhere wider
    // than drawn (every face of it a strip narrower than `DRAWN_EPS`) has
    // no roof as drawn: it takes nothing (MODEL-020; review own-core-48
    // MATH-002 and GAP-MATH-004, decided).
    if part.above.is_some() && !has_roof_as_drawn(&part)? {
        for set in [&mut part.whole, &mut part.solid, &mut part.strip] {
            set.iter_mut().for_each(Vec::clear);
        }
        part.faces.iter_mut().for_each(|(plan, _)| plan.clear());
        part.walls.clear();
        part.eaves.clear();
        part.around = boxed(&[]);
    }
    Ok(part)
}

/// Some face of `part` keeps roof alone once the strips narrower than
/// drawn are taken out (MODEL-018).
fn has_roof_as_drawn(part: &Part) -> Result<bool, RoofError> {
    for (fi, (plan, _)) in part.faces.iter().enumerate() {
        if plan.len() < 3 {
            continue;
        }
        let (mut pieces, marks) = start(part, fi)?;
        without_narrow_strips(&mut pieces, &marks);
        if pieces.iter().any(|p| area(p) > 0.0) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// The overhangs of face `fi` of `pa` and face `gi` of `pb` cross each
/// other: over the plan they have in common each is the higher one
/// somewhere.
fn crosses(pa: &Part, fi: usize, pb: &Part, gi: usize) -> bool {
    let (plane, gplane) = (&pa.faces[fi].1, &pb.faces[gi].1);
    let (mut lo, mut hi) = (f64::MAX, f64::MIN);
    for t in &pa.strip[fi] {
        for c in &pb.strip[gi] {
            for (q, _) in common(t, c) {
                let d = gplane.at(q) - plane.at(q);
                lo = lo.min(d);
                hi = hi.max(d);
            }
        }
    }
    lo < -SURFACE_EPS && hi > SURFACE_EPS
}

/// The overhang of face `fi` of `pa` ends where the overhang of face `gi`
/// of `pb` lies above it: of two dormers always, whether or not they cross
/// and whatever the heights of their eaves (a dormer's overhang counts
/// only where no roof of another dormer lies above it); of two buildings
/// where they cross each other from eaves at one height (MODEL-018; review
/// own-core-44 MATH-001, two dormers wall to wall with eaves a millimetre
/// apart met only over their walls; review own-core-45 MATH-001 and
/// GAP-MATH-001, decided: asked face pair by face pair whether they cross,
/// a strip stopped in the air under the other dormer's ridge, an island of
/// overhang stayed beyond the gutter, and the roof jumped where two
/// overhangs started to cross).
pub(super) fn overhangs_meet(pa: &Part, fi: usize, pb: &Part, gi: usize) -> bool {
    let dormers = pa.above.is_some() && pb.above.is_some();
    dormers || ((pa.eave[fi] - pb.eave[gi]).abs() <= SURFACE_EPS && crosses(pa, fi, pb, gi))
}

/// The face of the triangles `inner` lies within the face of `outer` in
/// plan: what of it lies outside is no more than `AREA_EPS` of its area
/// (or of 1 m²), and it has an area (MODEL-018).
pub(super) fn within(inner: &[Poly], outer: &[Poly]) -> bool {
    let whole: f64 = inner.iter().map(area).sum();
    if whole <= POINT_EPS_SQ {
        return false;
    }
    let mut shared = 0.0;
    for t in inner {
        for o in outer {
            shared += area(&common(t, o));
        }
    }
    whole - shared <= AREA_EPS * whole.max(1.0)
}

/// Two planes are one plane as drawn: parallel and no more than
/// `DRAWN_EPS` apart, measured square to them (MODEL-018).
pub(super) fn one_plane_measured_square(a: &Plane, b: &Plane, at: V2) -> bool {
    let d = a.g - b.g;
    d.dot(d) <= PARALLEL_EPS * PARALLEL_EPS
        && (a.at(at) - b.at(at)).abs() <= DRAWN_EPS * (1.0 + a.g.dot(a.g)).sqrt()
}
