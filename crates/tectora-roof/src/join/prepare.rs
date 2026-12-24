//! One building prepared for the join: its pieces, its solid, and the
//! tests of two buildings against each other.

use std::cell::OnceCell;

use crate::geom::boxes::{apart, boxed, span};
use crate::geom::poly::all_without;
use crate::geom::poly::{Plane, Poly, Tag, area, clean, clip, common, triangles};
use crate::predicates::POINT_EPS_SQ;
use crate::predicates::{
    AREA_EPS, DRAWN_EPS, PARALLEL_EPS, POINT_EPS, SURFACE_EPS, V2, level, segment_distance,
};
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
    /// For a dormer, `whole` before what lies below its host is cut off;
    /// empty for a building.
    alone: Vec<Vec<Poly>>,
    /// The triangles of the wall outline, with their boxes.
    wall_tris: Vec<(Poly, [f64; 4])>,
    /// For every face what of it lies within the wall outline, what of
    /// the building's solid lies under it and its overhang, each found
    /// when it is first asked for: a join asks only for the faces that
    /// another building comes near.
    within: Vec<OnceCell<Vec<Poly>>>,
    solid: Vec<OnceCell<Vec<Poly>>>,
    strip: Vec<OnceCell<Vec<Poly>>>,
    /// Its place among the parts.
    k: usize,
    /// For every face the height of its wall's eave.
    eave: Vec<f64>,
    /// For every face its wall.
    of: Vec<usize>,
    /// A dormer's host plane: there is only what lies above it.
    pub(super) above: Option<Plane>,
}

impl Part {
    /// The triangles of face `gi`, of a dormer also below its host.
    fn tris(&self, gi: usize) -> &[Poly] {
        self.alone.get(gi).unwrap_or(&self.whole[gi])
    }

    /// The triangles of the walls that can have something in common with
    /// face `gi`: one whose box lies clear of the face's has nothing.
    fn walls_near(&self, gi: usize) -> impl Iterator<Item = &Poly> {
        let m = self.boxes[gi];
        crate::work::tick(self.wall_tris.len());
        self.wall_tris
            .iter()
            .filter(move |(_, o)| !apart(&m, o, 2.0 * POINT_EPS))
            .map(|(w, _)| w)
    }

    /// The triangles of face `gi` within the wall outline.
    fn within(&self, gi: usize) -> &[Poly] {
        self.within[gi].get_or_init(|| {
            let near: Vec<&Poly> = self.walls_near(gi).collect();
            self.tris(gi)
                .iter()
                .flat_map(|t| near.iter().map(move |w| common(w, t)))
                .filter(|c| !c.is_empty())
                .collect()
        })
    }

    /// The triangles of face `gi` outside the wall outline: its overhang.
    pub(super) fn strip(&self, gi: usize) -> &[Poly] {
        self.strip[gi].get_or_init(|| {
            let mut over = self.tris(gi).to_vec();
            for w in self.walls_near(gi) {
                all_without(&mut over, w);
            }
            match &self.above {
                Some(host) => above_host(&over, &self.faces[gi].1, host, Tag::Inner),
                None => over,
            }
        })
    }

    /// What of the building's solid lies under face `gi`: its triangles
    /// within the wall outline, but where one roof of the building runs
    /// under the overhang of another (MODEL-017) the solid ends at the
    /// lower one: the overhang above it is a surface only.
    pub(super) fn solid(&self, gi: usize) -> &[Poly] {
        self.solid[gi].get_or_init(|| {
            let under = self.solid_alone(gi);
            match &self.above {
                Some(host) => above_host(&under, &self.faces[gi].1, host, Tag::End(self.k)),
                None => under,
            }
        })
    }

    /// `solid`, of a dormer also below its host.
    fn solid_alone(&self, gi: usize) -> Vec<Poly> {
        let (gplan, gplane) = &self.faces[gi];
        let mut under = self.within(gi).to_vec();
        if gplan.len() < 3 {
            return under;
        }
        let mut under_boxes: Vec<[f64; 4]> = under.iter().map(span).collect();
        for (hi, (hplan, hplane)) in self.faces.iter().enumerate() {
            crate::work::tick(1);
            if hi == gi || hplan.len() < 3 || one_plane_measured_square(gplane, hplane, hplan[0]) {
                continue;
            }
            // Two faces whose boxes lie clear of each other cut nothing
            // from each other: `common` would find every pair of their
            // pieces apart.
            if under.is_empty() || apart(&self.boxes[gi], &self.boxes[hi], 2.0 * POINT_EPS) {
                continue;
            }
            let d = gplane.g - hplane.g;
            let l = d.len();
            if l <= PARALLEL_EPS && hplane.at(hplan[0]) >= gplane.at(hplan[0]) {
                continue;
            }
            for t in self.within(hi) {
                crate::work::tick(under_boxes.len());
                // What is cut lies within the triangle it is cut from: a
                // triangle clear of every piece cuts nothing.
                let m = span(t);
                if under_boxes.iter().all(|o| apart(&m, o, 2.0 * POINT_EPS)) {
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
                all_without(&mut under, &cutter);
                under_boxes = under.iter().map(span).collect();
            }
        }
        under
    }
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
    let mut faces = Vec::with_capacity(b.roof.faces.len());
    let (mut whole, mut eave) = (Vec::new(), Vec::new());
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
        faces.push((plan, plane));
        whole.push(tris);
        eave.push(
            b.walls
                .get(f.wall)
                .and_then(|w| w.profile.first_knot())
                .unwrap_or(f64::NEG_INFINITY),
        );
    }
    let boxes: Vec<[f64; 4]> = faces.iter().map(|(plan, _)| boxed(plan)).collect();
    let mut alone = Vec::new();
    if let Some(host) = &above {
        alone = whole;
        whole = alone
            .iter()
            .zip(&faces)
            .map(|(t, (_, plane))| above_host(t, plane, host, Tag::Inner))
            .collect();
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
    let n = faces.len();
    let unasked = || vec![OnceCell::new(); n];
    let mut part = Part {
        above,
        walls,
        eaves,
        faces,
        boxes,
        around,
        whole,
        alone,
        wall_tris: wall_tris
            .into_iter()
            .map(|t| {
                let m = span(&t);
                (t, m)
            })
            .collect(),
        within: unasked(),
        solid: unasked(),
        strip: unasked(),
        eave,
        of: b.roof.faces.iter().map(|f| f.wall).collect(),
        k,
    };
    // A dormer whose roof above its host, taken alone, is nowhere wider
    // than drawn (every face of it a strip narrower than `DRAWN_EPS`) has
    // no roof as drawn: it takes nothing (MODEL-020).
    if part.above.is_some() && !has_roof_as_drawn(&part)? {
        for set in [&mut part.whole, &mut part.alone] {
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
    for t in pa.strip(fi) {
        for c in pb.strip(gi) {
            for (q, _) in common(t, c) {
                let d = gplane.at(q) - plane.at(q);
                lo = lo.min(d);
                hi = hi.max(d);
            }
        }
    }
    lo < -SURFACE_EPS && hi > SURFACE_EPS
}

/// The eave walls of the buildings `pa` and `pb` whose overhangs cross and
/// whose eaves are more than `SURFACE_EPS` and less than `below` apart in
/// height, with that difference: whether they are level decides whether the
/// overhangs meet or run under each other (MODEL-018).
pub(super) fn near_level(pa: &Part, pb: &Part, below: f64) -> Vec<([usize; 2], f64)> {
    let mut out: Vec<([usize; 2], f64)> = Vec::new();
    if apart(&pa.around, &pb.around, 0.0) {
        return out;
    }
    crate::work::tick(pa.faces.len() * pb.faces.len());
    for fi in 0..pa.faces.len() {
        for gi in 0..pb.faces.len() {
            let gap = (pa.eave[fi] - pb.eave[gi]).abs();
            let walls = [pa.of[fi], pb.of[gi]];
            if gap > SURFACE_EPS
                && gap < below
                && !apart(&pa.boxes[fi], &pb.boxes[gi], 0.0)
                && !out.iter().any(|(w, _)| *w == walls)
                && crosses(pa, fi, pb, gi)
            {
                out.push((walls, gap));
            }
        }
    }
    out
}

/// The overhang of face `fi` of `pa` ends where the overhang of face `gi`
/// of `pb` lies above it: of two dormers always, whether or not they cross
/// and whatever the heights of their eaves (a dormer's overhang counts
/// only where no roof of another dormer lies above it); of two buildings
/// where they cross each other from eaves level as drawn, within
/// `DRAWN_EPS` (MODEL-018; two
/// dormers wall to wall with eaves a millimetre apart met only over their
/// walls; decided: asked face pair by face pair whether they cross, a
/// strip stopped in the air under the other dormer's ridge, an island of
/// overhang stayed beyond the gutter, and the roof jumped where two
/// overhangs started to cross).
pub(super) fn overhangs_meet(pa: &Part, fi: usize, pb: &Part, gi: usize) -> bool {
    let dormers = pa.above.is_some() && pb.above.is_some();
    dormers || (level(pa.eave[fi], pb.eave[gi]) && crosses(pa, fi, pb, gi))
}

/// The two buildings stand corner to corner, as two rooms do (MODEL-002): a
/// corner of one is a corner of the other, no other one lies on the other's
/// outline, and nothing of one lies within the walls of the other.
pub(super) fn corner_to_corner(pa: &Part, pb: &Part) -> bool {
    let touching = |p: &Part, q: &Part| -> Vec<V2> {
        crate::work::tick(p.walls.len() * q.walls.len());
        let n = q.walls.len();
        let near = |c: &V2| {
            (0..n).any(|i| segment_distance(*c, q.walls[i], q.walls[(i + 1) % n]) <= DRAWN_EPS)
        };
        p.walls.iter().copied().filter(near).collect()
    };
    if pa.above.is_some() || pb.above.is_some() {
        return false;
    }
    let ([a], [b]) = (&touching(pa, pb)[..], &touching(pb, pa)[..]) else {
        return false;
    };
    if (*a - *b).len() > DRAWN_EPS {
        return false;
    }
    crate::work::tick(pa.wall_tris.len() * pb.wall_tris.len());
    let mut both = 0.0;
    for (t, _) in &pa.wall_tris {
        for (c, _) in &pb.wall_tris {
            both += area(&common(t, c));
        }
    }
    both <= DRAWN_EPS * DRAWN_EPS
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
