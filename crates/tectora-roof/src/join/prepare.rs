//! One building prepared for the join: its pieces, its solid, and the
//! tests of two buildings against each other.

use std::cell::{OnceCell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;

use crate::geom::boxes::{apart, boxed, span};
use crate::geom::poly::all_without;
use crate::geom::poly::{Plane, Poly, Tag, Where, area, clean, clip, common, locate, triangles};
use crate::predicates::POINT_EPS_SQ;
use crate::predicates::{
    AREA_EPS, DRAWN_EPS, LEVEL_SLACK, PARALLEL_EPS, POINT_EPS, POINT_EPS_X16, RIDGE_TURN,
    SURFACE_EPS, V2, level, on_the_lowest, segment_distance,
};
use crate::roof::RoofError;

use super::Building;
use super::cut::{segment_within_convex, start};
use super::strips::without_narrow_strips;

/// What [`ends_under`] found, by face, other part and its face.
type EndsUnder = RefCell<BTreeMap<(usize, usize, usize), Rc<Vec<Poly>>>>;

/// One building prepared for the join.
pub(super) struct Part {
    /// The wall outline, counter-clockwise.
    pub(super) walls: Vec<V2>,
    /// The centre of its area, where that lies inside it.
    middle: Option<V2>,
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
    pub(super) eave: Vec<f64>,
    /// For every face the lowest eave its own is level with as drawn, of the
    /// eaves of buildings side by side ([`on_one_level`]).
    level: Vec<f64>,
    /// For every face its wall, and the ends of that wall.
    of: Vec<usize>,
    ends: Vec<[V2; 2]>,
    /// How far its eave outline lies out from its walls, at most.
    reach: f64,
    /// What [`ends_under`] found for its faces.
    ends_under: EndsUnder,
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
    let all: f64 = wall_tris.iter().map(area).sum();
    let middle = (wall_tris.iter().filter(|t| t.len() == 3)).fold(V2::new(0.0, 0.0), |m, t| {
        m + (t[0].0 + t[1].0 + t[2].0) * (area(t) / (3.0 * all))
    });
    let middle = Some(middle).filter(|m| locate(&walls, *m) == Where::Inside);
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
    crate::work::tick(walls.len() * eaves.len());
    let to_walls = |p: &V2| {
        (0..walls.len())
            .map(|i| segment_distance(*p, walls[i], walls[(i + 1) % walls.len()]))
            .fold(f64::INFINITY, f64::min)
    };
    let reach = eaves.iter().map(to_walls).fold(0.0, f64::max);
    let n = faces.len();
    let unasked = || vec![OnceCell::new(); n];
    let end = |i: usize| b.walls.get(i % b.walls.len()).map_or(walls[0], |w| w.a);
    let ends = (b.roof.faces.iter())
        .map(|f| [end(f.wall), end(f.wall + 1)])
        .collect();
    let mut part = Part {
        above,
        walls,
        middle,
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
        level: eave.clone(),
        eave,
        of: b.roof.faces.iter().map(|f| f.wall).collect(),
        ends,
        reach,
        ends_under: EndsUnder::default(),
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

/// What the overhangs of two faces have in common, and which is the higher one
/// of them there.
struct Shared {
    /// The plan they have in common.
    plan: Vec<Poly>,
    /// The second one is higher somewhere, and the first one, each by more than
    /// what is drawn.
    over: bool,
    under: bool,
    /// How much higher the second plane is than the first, and by how much it is
    /// so as drawn.
    higher: Plane,
    drawn: f64,
    /// They are the planes of one front drawn askew, and cross.
    askew: bool,
}

impl Shared {
    fn crosses(&self) -> bool {
        self.over == self.under || self.askew
    }

    fn above(&self, p: V2) -> f64 {
        self.higher.at(p)
    }
}

/// The overhangs of face `fi` of `pa` and face `gi` of `pb` cross each
/// other: over the plan they have in common each is the higher one
/// somewhere, by more than `DRAWN_EPS` measured square to the steeper one.
/// Where only one is, they touch along a line, which they still do when the
/// corners are rounded and the other is a hair higher there. Where neither
/// is they are one surface as drawn, and each ends on the other. So do the
/// planes of one front drawn askew ([`askew`]) where they cross at all.
/// Of two whose walls face each other the measure is taken in plan: over the
/// gap between the walls each rises above the other by the gap times its
/// slope, and they cross where that gap is more than `DRAWN_EPS`.
fn crosses(pa: &Part, fi: usize, pb: &Part, gi: usize) -> bool {
    shared(pa, fi, pb, gi).is_some_and(|s| s.crosses())
}

/// The plan the overhangs of face `fi` of `pa` and face `gi` of `pb` have in
/// common (`None` where they have none), and which is the higher one there.
fn shared(pa: &Part, fi: usize, pb: &Part, gi: usize) -> Option<Shared> {
    let (plane, gplane) = (&pa.faces[fi].1, &pb.faces[gi].1);
    let (mut lo, mut hi) = (f64::MAX, f64::MIN);
    let mut plan = Vec::new();
    for t in pa.strip(fi) {
        for c in pb.strip(gi) {
            let both = common(t, c);
            for (q, _) in &both {
                let d = gplane.at(*q) - plane.at(*q);
                lo = lo.min(d);
                hi = hi.max(d);
            }
            if !both.is_empty() {
                plan.push(both);
            }
        }
    }
    if lo > hi {
        return None;
    }
    let steep = plane.g.dot(plane.g).max(gplane.g.dot(gplane.g));
    // An end of either wall lies out before the other wall.
    let before = |p: &Part, i: usize, q: &Part, k: usize| {
        let out = |e: &V2| (*e - p.ends[i][0]).dot(p.faces[i].1.g) < 0.0;
        q.ends[k].iter().any(out)
    };
    let facing = along(plane, gplane, -1.0) && (before(pa, fi, pb, gi) || before(pb, gi, pa, fi));
    let drawn = if facing {
        DRAWN_EPS * (gplane.g - plane.g).len() / 2.0
    } else {
        DRAWN_EPS * (1.0 + steep).sqrt()
    };
    Some(Shared {
        plan,
        over: hi > drawn,
        under: lo < -drawn,
        higher: Plane {
            g: gplane.g - plane.g,
            c: gplane.c - plane.c,
        },
        drawn,
        askew: askew(plane, gplane) && lo < -SURFACE_EPS && hi > SURFACE_EPS,
    })
}

/// The plan over which the overhang of face `fi` of the building `pa` ends under
/// that of face `gi` of the building `pb`, which is the higher one wherever both
/// are: the overhang of a wall is one overhang, whatever planes pass over it
/// (MODEL-018). So where the overhang of a wall of `pa` crosses that of a wall of
/// `pb` in any of the planes of its pitch whose eaves are within `near` of its own
/// in height, it ends under all of them, as far as the plan the two have in common
/// is one piece. That is asked of the stretches of its wall that stand in the other
/// building or on its wall ([`standing_in`]): the roof behind them is in that
/// building, and what lies before them would hang alone under the other overhang.
/// Of two buildings corner to corner each pair of planes is asked alone.
fn under_as_a_whole(pa: &Part, fi: usize, pb: &Part, gi: usize, near: f64) -> Vec<Poly> {
    let pitch = pa.faces[fi].1.g.len();
    let of_one = |g: usize| {
        (pa.eave[fi] - pb.eave[g]).abs() <= near
            && (pb.faces[g].1.g.len() - pitch).abs() <= SURFACE_EPS
    };
    if pa.above.is_some() || pb.above.is_some() || !of_one(gi) {
        return Vec::new();
    }
    let first = shared(pa, fi, pb, gi);
    let Some(first) = first.filter(|s| s.over && !s.under && !s.askew) else {
        return Vec::new();
    };
    crate::work::tick(pb.faces.len());
    let others: Vec<Shared> = (0..pb.faces.len())
        .filter(|&g| g != gi && of_one(g) && !apart(&pa.boxes[fi], &pb.boxes[g], 0.0))
        .filter_map(|g| shared(pa, fi, pb, g))
        .collect();
    // Without a plane this one rises above nothing is crossed.
    if !others.iter().any(|s| s.under) || corner_to_corner(pa, pb) {
        return Vec::new();
    }
    let all: Vec<&Shared> = std::iter::once(&first).chain(&others).collect();
    let mut ends = Vec::new();
    // The walls whose overhang can be the one in question.
    let over = first.plan.iter().map(span).fold(boxed(&[]), |m, o| {
        [
            m[0].min(o[0]),
            m[1].min(o[1]),
            m[2].max(o[2]),
            m[3].max(o[3]),
        ]
    });
    let near_by = |p: &Part| -> Vec<usize> {
        crate::work::tick(p.walls.len());
        let wall = |i: usize| boxed(&[p.walls[i], p.walls[(i + 1) % p.walls.len()]]);
        (0..p.walls.len())
            .filter(|&i| !apart(&wall(i), &over, p.reach + DRAWN_EPS))
            .collect()
    };
    let of_b = near_by(pb);
    for v in near_by(pa) {
        let inside = standing_in(pa, v, pb);
        if inside.is_empty() {
            continue;
        }
        let along = pa.walls[(v + 1) % pa.walls.len()] - pa.walls[v];
        let u = along * (1.0 / along.len());
        for &w in &of_b {
            for piece in under_one_wall(&all, [(pa, v), (pb, w)]) {
                for &(lo, hi) in &inside {
                    let mut p = piece.clone();
                    if lo.is_finite() {
                        p = clip(&p, -u, -u.dot(pa.walls[v]) - lo, Tag::Inner);
                    }
                    if hi.is_finite() {
                        p = clip(&p, u, u.dot(pa.walls[v]) + hi, Tag::Inner);
                    }
                    if area(&p) > POINT_EPS_SQ {
                        ends.push(p);
                    }
                }
            }
        }
    }
    ends
}

/// Of the plan that the first of `all` has in common: what of it lies out over
/// both of the walls `of`, in one piece with the plan there over which one of
/// the others is the lower plane by more than what is drawn.
fn under_one_wall(all: &[&Shared], of: [(&Part, usize); 2]) -> Vec<Poly> {
    // The overhang of a wall: out from it and past its ends as far as its
    // building's eave outline lies out at most.
    let out_of = |p: &Poly| {
        of.iter().fold(p.clone(), |p, (part, i)| {
            let (a, b) = (part.walls[*i], part.walls[(*i + 1) % part.walls.len()]);
            let (Some(u), far) = ((b - a).unit(), part.reach + DRAWN_EPS) else {
                return Vec::new();
            };
            let n = u.left();
            [
                (n, n.dot(a)),
                (-n, far - n.dot(a)),
                (-u, far - u.dot(a)),
                (u, far + u.dot(b)),
            ]
            .iter()
            .fold(p, |p, &(n, c)| clip(&p, n, c, Tag::Inner))
        })
    };
    // Every piece out there, with whose it is and whether the other building's
    // plane is the lower one in it.
    let mut pieces: Vec<(Poly, bool, bool)> = Vec::new();
    for (k, s) in all.iter().enumerate() {
        crate::work::tick(s.plan.len());
        for p in &s.plan {
            let p = out_of(p);
            if area(&p) > POINT_EPS_SQ {
                let low = s.under && p.iter().any(|(q, _)| s.above(*q) < -s.drawn);
                pieces.push((p, k == 0, low));
            }
        }
        if k == 0 && pieces.is_empty() {
            return Vec::new();
        }
    }
    let mut reached: Vec<bool> = pieces.iter().map(|p| p.2).collect();
    let mut next: Vec<usize> = (0..pieces.len()).filter(|&i| reached[i]).collect();
    while let Some(i) = next.pop() {
        crate::work::tick(pieces.len());
        for j in 0..pieces.len() {
            if !reached[j] && touch(&pieces[i].0, &pieces[j].0) {
                reached[j] = true;
                next.push(j);
            }
        }
    }
    (pieces.into_iter().zip(reached))
        .filter(|((_, mine, _), reached)| *mine && *reached)
        .map(|((p, ..), _)| p)
        .collect()
}

/// The stretches of wall `v` of `pa` that stand in `pb` or within `DRAWN_EPS` of
/// its wall, each with the plan beyond an end of the wall where it reaches that
/// end: from where to where along the wall.
fn standing_in(pa: &Part, v: usize, pb: &Part) -> Vec<(f64, f64)> {
    let (a, b) = (pa.walls[v], pa.walls[(v + 1) % pa.walls.len()]);
    let Some(u) = (b - a).unit() else {
        return Vec::new();
    };
    let len = (b - a).len();
    let inside = u.left() * (DRAWN_EPS + SURFACE_EPS);
    crate::work::tick(pb.wall_tris.len());
    let mut found: Vec<(f64, f64)> = (pb.wall_tris.iter())
        .filter_map(|(t, _)| segment_within_convex(a + inside, b + inside, t))
        .map(|(p, q)| (u.dot(p - a), u.dot(q - a)))
        .collect();
    found.sort_by(|x, y| x.0.total_cmp(&y.0));
    let mut out: Vec<(f64, f64)> = Vec::new();
    for (lo, hi) in found {
        match out.last_mut() {
            Some(last) if lo <= last.1 + POINT_EPS_X16 => last.1 = last.1.max(hi),
            _ => out.push((lo, hi)),
        }
    }
    // A wall that only ends at the other building's does not stand there.
    out.retain(|(lo, hi)| hi - lo > DRAWN_EPS);
    for (lo, hi) in &mut out {
        if *lo <= DRAWN_EPS {
            *lo = f64::NEG_INFINITY;
        }
        if *hi >= len - DRAWN_EPS {
            *hi = f64::INFINITY;
        }
    }
    out
}

/// The overhangs of two faces cross each other, or one of them ends under the
/// other as a wall's whole overhang does, of eaves within `near` of each other in
/// height.
fn cross_somewhere(pa: &Part, fi: usize, pb: &Part, gi: usize, near: f64) -> bool {
    crosses(pa, fi, pb, gi)
        || !under_as_a_whole(pa, fi, pb, gi, near).is_empty()
        || !under_as_a_whole(pb, gi, pa, fi, near).is_empty()
}

/// Two convex outlines have a side in common, or a part of one.
fn touch(a: &Poly, b: &Poly) -> bool {
    if apart(&span(a), &span(b), POINT_EPS_X16) {
        return false;
    }
    let sides = |p: &Poly| -> Vec<(V2, V2)> {
        (0..p.len())
            .map(|i| (p[i].0, p[(i + 1) % p.len()].0))
            .collect()
    };
    crate::work::tick(a.len() * b.len());
    let of_b = sides(b);
    sides(a).iter().any(|&(p, q)| {
        let Some(u) = (q - p).unit() else {
            return false;
        };
        of_b.iter().any(|&(r, s)| {
            let (x, y) = (u.dot(r - p), u.dot(s - p));
            u.cross(r - p).abs() <= POINT_EPS_X16
                && u.cross(s - p).abs() <= POINT_EPS_X16
                && x.max(y).min((q - p).len()) - x.min(y).max(0.0) > POINT_EPS
        })
    })
}

/// Two planes of one pitch whose eaves run the same way but for a small
/// angle, as a ridge runs along a wall (`RIDGE_TURN`): the fronts of two
/// buildings meant in one line, one of them a little askew.
fn askew(a: &Plane, b: &Plane) -> bool {
    let (l, m) = (a.g.len(), b.g.len());
    (l - m).abs() <= SURFACE_EPS && along(a, b, 1.0)
}

/// The slopes of `a` and `b` run the same way (`way` 1) or against each
/// other (-1) but for a small angle, as a ridge runs along a wall
/// (`RIDGE_TURN`).
fn along(a: &Plane, b: &Plane, way: f64) -> bool {
    way * a.g.dot(b.g) > 0.0 && a.g.cross(b.g).abs() <= RIDGE_TURN * a.g.len() * b.g.len()
}

/// Face `fi` of the building `pa` and face `gi` of the building `pb` are one
/// surface as drawn though not parallel: one front drawn a little askew
/// ([`askew`]), nowhere more than `DRAWN_EPS` apart, measured square, over the
/// plan they have in common. Only of two buildings beside each other: neither
/// stands with the centre of its walls inside the other's.
pub(super) fn one_askew_surface(pa: &Part, fi: usize, pb: &Part, gi: usize) -> bool {
    let (plane, gplane) = (&pa.faces[fi].1, &pb.faces[gi].1);
    if pa.above.is_some() || pb.above.is_some() || !askew(plane, gplane) {
        return false;
    }
    let on = |p: &Part, q: &Part| {
        p.middle
            .is_some_and(|m| locate(&q.walls, m) != Where::Outside)
    };
    if on(pa, pb) || on(pb, pa) {
        return false;
    }
    let drawn = DRAWN_EPS * (1.0 + plane.g.dot(plane.g)).sqrt();
    let mut shared = 0.0;
    for t in &pa.whole[fi] {
        for c in &pb.whole[gi] {
            crate::work::tick(t.len() * c.len());
            let both = common(t, c);
            if both
                .iter()
                .any(|(q, _)| (gplane.at(*q) - plane.at(*q)).abs() > drawn)
            {
                return false;
            }
            shared += area(&both);
        }
    }
    shared > POINT_EPS_SQ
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
                && cross_somewhere(pa, fi, pb, gi, below)
            {
                out.push((walls, gap));
            }
        }
    }
    out
}

/// Puts the eaves of the buildings `parts` that are level as drawn on one level,
/// in the groups of MODEL-008 as the eaves of one house: of the overhangs of
/// buildings side by side, in a row of them too, that cross each other each eave is
/// level with the lowest of its group, and two steps of 4 mm do not add up
/// (MODEL-018). Only eaves within twice `DRAWN_EPS` of each other can be in
/// question.
pub(super) fn on_one_level(parts: &mut [Part]) {
    let near = 2.0 * (DRAWN_EPS + LEVEL_SLACK);
    let mut eaves: Vec<(f64, usize, usize)> = (parts.iter().enumerate())
        .flat_map(|(k, p)| p.eave.iter().enumerate().map(move |(f, z)| (*z, k, f)))
        .filter(|(z, ..)| z.is_finite())
        .collect();
    crate::work::tick(eaves.len());
    eaves.sort_by(|x, y| x.0.total_cmp(&y.0));
    // Where no two heights are near and not the same there is nothing to ask.
    let asked = |w: &[(f64, usize, usize)]| w[1].0 > w[0].0 && w[1].0 - w[0].0 <= near;
    if !eaves.windows(2).any(asked) {
        return;
    }
    // The row each building is in, and the eaves whose overhangs cross.
    let mut row: Vec<usize> = (0..parts.len()).collect();
    let mut cross = vec![false; eaves.len()];
    for (i, &(z, a, f)) in eaves.iter().enumerate() {
        for (j, &(_, b, g)) in eaves.iter().enumerate().skip(i + 1) {
            crate::work::tick(1);
            if eaves[j].0 - z > near {
                break;
            }
            let known = row[a] == row[b] && cross[i] && cross[j];
            if a == b
                || known
                || apart(&parts[a].boxes[f], &parts[b].boxes[g], 0.0)
                || !cross_somewhere(&parts[a], f, &parts[b], g, DRAWN_EPS + LEVEL_SLACK)
            {
                continue;
            }
            (cross[i], cross[j]) = (true, true);
            let (from, to) = (row[b], row[a]);
            crate::work::tick(row.len());
            for r in row.iter_mut().filter(|r| **r == from) {
                *r = to;
            }
        }
    }
    let mut rows: BTreeMap<usize, Vec<(f64, usize, usize)>> = BTreeMap::new();
    for (e, _) in eaves.iter().zip(cross).filter(|(_, cross)| *cross) {
        rows.entry(row[e.1]).or_default().push(*e);
    }
    for of in rows.values() {
        let heights: Vec<f64> = of.iter().map(|e| e.0).collect();
        for (&(_, k, f), z) in of.iter().zip(on_the_lowest(&heights)) {
            parts[k].level[f] = z;
        }
    }
}

/// The overhang of face `fi` of `pa` ends where the overhang of face `gi`
/// of `pb` lies above it: of two dormers always, whether or not they cross
/// and whatever the heights of their eaves (a dormer's overhang counts
/// only where no roof of another dormer lies above it); of two buildings
/// where they cross each other from eaves level as drawn, on one level of
/// [`on_one_level`] (MODEL-018; two
/// dormers wall to wall with eaves a millimetre apart met only over their
/// walls; decided: asked face pair by face pair whether they cross, a
/// strip stopped in the air under the other dormer's ridge, an island of
/// overhang stayed beyond the gutter, and the roof jumped where two
/// overhangs started to cross).
pub(super) fn overhangs_meet(pa: &Part, fi: usize, pb: &Part, gi: usize) -> bool {
    let dormers = pa.above.is_some() && pb.above.is_some();
    dormers || (on_a_level(pa, fi, pb, gi) && crosses(pa, fi, pb, gi))
}

fn on_a_level(pa: &Part, fi: usize, pb: &Part, gi: usize) -> bool {
    match (pa.above, pb.above) {
        (None, None) => pa.level[fi] == pb.level[gi],
        _ => level(pa.eave[fi], pb.eave[gi]),
    }
}

/// Where the overhangs of the two faces do not meet ([`overhangs_meet`]): the
/// plan over which that of face `fi` of `pa` ends under that of face `gi` of `pb`
/// all the same, because the overhangs of their walls cross in another plane
/// ([`under_as_a_whole`]). Found once for every two faces.
pub(super) fn ends_under(pa: &Part, fi: usize, pb: &Part, gi: usize) -> Rc<Vec<Poly>> {
    let key = (fi, pb.k, gi);
    if let Some(known) = pa.ends_under.borrow().get(&key) {
        return known.clone();
    }
    let found = Rc::new(if on_a_level(pa, fi, pb, gi) {
        under_as_a_whole(pa, fi, pb, gi, DRAWN_EPS + LEVEL_SLACK)
    } else {
        Vec::new()
    });
    pa.ends_under.borrow_mut().insert(key, found.clone());
    found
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
