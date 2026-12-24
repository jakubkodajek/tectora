//! The overhang parts of a roof and their bands (MODEL-017).

use super::*;

/// A piece of the roof's surface while the roof is put together from
/// several sweeps (MODEL-017).
pub(super) struct Part {
    pub(super) wall: usize,
    pub(super) segment: usize,
    pub(super) slope: f64,
    pub(super) plane: Plane,
    /// Its outline in plan, counter-clockwise.
    pub(super) plan: Vec<V2>,
    /// The face as its sweep made it, while nothing is cut off it.
    pub(super) whole: Option<Vec<[f64; 3]>>,
    /// 0: the roof below the overhangs; `k`: an overhang of the `k`-th
    /// eave height.
    pub(super) layer: usize,
}

impl Part {
    pub(super) fn of(f: &Face, layer: usize) -> Result<Option<Part>, RoofError> {
        let plan = clean(
            &f.polygon
                .iter()
                .map(|p| V2::new(p[0], p[1]))
                .collect::<Vec<_>>(),
        );
        if plan.len() < 3 {
            return Ok(None);
        }
        let plane = Plane::of(&f.polygon).ok_or(RoofError::Internal("a face has no plane"))?;
        Ok(Some(Part {
            wall: f.wall,
            segment: f.segment,
            slope: f.slope,
            plane,
            plan,
            whole: Some(f.polygon.clone()),
            layer,
        }))
    }

    /// The piece as convex pieces.
    pub(super) fn convex(&self) -> Result<Vec<Poly>, RoofError> {
        if self.whole.is_none() {
            return Ok(vec![self.plan.iter().map(|q| (*q, Tag::Inner)).collect()]);
        }
        triangles(&self.plan, |_| Tag::Inner)
    }

    /// The same piece with another outline.
    pub(super) fn cut(&self, plan: &Poly) -> Part {
        Part {
            plan: plan.iter().map(|(q, _)| *q).collect(),
            whole: None,
            ..*self
        }
    }

    pub(super) fn bounds(&self) -> [f64; 4] {
        boxed(&self.plan)
    }

    pub(super) fn face(&self) -> Face {
        let polygon: Vec<[f64; 3]> = match &self.whole {
            Some(p) => p.clone(),
            None => self
                .plan
                .iter()
                .map(|q| [q.x, q.y, self.plane.at(*q)])
                .collect(),
        };
        Face {
            wall: self.wall,
            segment: self.segment,
            slope: self.slope,
            area: area3(&polygon),
            polygon,
        }
    }
}

/// Two planes are one over the points `at`: heights and pitches come with
/// four decimals (`SEAM_EPS`).
pub(super) fn one_plane_at_points(a: &Plane, b: &Plane, at: &[V2]) -> bool {
    at.iter().all(|q| (a.at(*q) - b.at(*q)).abs() <= SEAM_EPS)
}

/// Two planes are one as drawn: parallel, and no more than `DRAWN_EPS`
/// apart (MODEL-013).
pub(super) fn one_as_drawn(a: &Plane, b: &Plane) -> bool {
    (a.g - b.g).len() <= SEAM_EPS && (a.c - b.c).abs() <= DRAWN_EPS
}

/// The part of the convex `poly` where `upper` lies more than `by` above
/// `lower` (with a negative `by`: not more than that below it).
pub(super) fn where_above(poly: &Poly, upper: &Plane, lower: &Plane, by: f64) -> Poly {
    let d = upper.g - lower.g;
    let l = d.len();
    if l <= PARALLEL_EPS {
        return if upper.c - lower.c > by {
            poly.clone()
        } else {
            Vec::new()
        };
    }
    // upper - lower = d·p + dc > by  <=>  -d·p <= dc - by
    clip(
        poly,
        d * (-1.0 / l),
        (upper.c - lower.c - by) / l,
        Tag::Inner,
    )
}

/// The own strip of group `k`: between its wall line and its eave line,
/// along it as far as the overhangs of the walls beside it (MODEL-017).
pub(super) fn own_strip(groups: &[Group], k: usize) -> Band {
    let m = groups.len();
    let g = &groups[k];
    let (before, after) = (&groups[(k + m - 1) % m], &groups[(k + 1) % m]);
    let n = g.u.left();
    Band {
        n,
        lo: n.dot(g.a) - g.overhang,
        hi: n.dot(g.a),
        from: -(g.u.dot(g.b) + after.overhang),
        to: -(g.u.dot(g.a) - before.overhang),
    }
}

/// The walls with a higher eave whose own strip holds the whole eave line
/// of group `k`: their overhangs pass it (MODEL-017). One predicate for
/// the roof's bound over the wall lines and for the own strips.
pub(super) fn passers(groups: &[Group], k: usize) -> Vec<usize> {
    let g = &groups[k];
    let eave = |g: &Group| g.profile.first_knot().filter(|_| g.eave_wall);
    let n = g.u.left();
    let ends = [g.a - n * g.overhang, g.b - n * g.overhang];
    (0..groups.len())
        .filter(|&h| {
            let o = &groups[h];
            h != k
                && !o.point
                && o.overhang > POINT_EPS
                && eave(o)
                    .zip(eave(g))
                    .is_some_and(|(zh, zk)| zh > zk + LEVEL_EPS)
                && {
                    let b = own_strip(groups, h);
                    ends.iter().all(|&p| b.holds(p))
                }
        })
        .collect()
}

/// The strip between the wall line and the eave line of a wall that
/// stands back, `lo <= n·p <= hi` with the eave line at `lo`, along one
/// stretch of that line: `from <= n x p <= to`.
#[derive(Clone)]
pub(super) struct Band {
    pub(super) n: V2,
    pub(super) lo: f64,
    pub(super) hi: f64,
    pub(super) from: f64,
    pub(super) to: f64,
}

impl Band {
    /// Whether the point `p` lies in the band.
    pub(super) fn holds(&self, p: V2) -> bool {
        let (d, t) = (self.n.dot(p), self.n.left().dot(p));
        d >= self.lo - POINT_EPS
            && d <= self.hi + POINT_EPS
            && t >= self.from - POINT_EPS
            && t <= self.to + POINT_EPS
    }

    /// What of `x` lies in the band, and the rest of it.
    pub(super) fn split(&self, x: &Poly) -> (Poly, Vec<Poly>) {
        let t = self.n.left();
        let strip = clip(
            &clip(x, self.n, self.hi, Tag::Inner),
            -self.n,
            -self.lo,
            Tag::Inner,
        );
        let mut rest = vec![
            clip(x, -self.n, -self.hi, Tag::Inner),
            clip(x, self.n, self.lo, Tag::Inner),
        ];
        // Each end bounds it by itself: a strip may end at one end of
        // its wall and go on round the other.
        let mut within = strip;
        if self.to.is_finite() {
            rest.push(clip(&within, -t, -self.to, Tag::Inner));
            within = clip(&within, t, self.to, Tag::Inner);
        }
        if self.from.is_finite() {
            rest.push(clip(&within, t, self.from, Tag::Inner));
            within = clip(&within, -t, -self.from, Tag::Inner);
        }
        rest.retain(|r| !r.is_empty());
        (within, rest)
    }
}

/// A plane's piece under the overhangs, and whether it comes in under their
/// edge: along a stretch of that edge it is below the overhang. Planes that
/// only meet there, as two from eaves at one height do at the corner of
/// their eave lines, do not lie over each other.
struct Under {
    part: usize,
    by: usize,
    plane: PlaneOf,
    poly: Poly,
    at_edge: bool,
}

/// A plane of a layer: its wall, the segment of its profile, the layer.
type PlaneOf = (usize, usize, usize);

/// What of the lower planes has come in under the overhangs of the eave
/// heights so far.
pub(super) type CameIn = Vec<(PlaneOf, Poly)>;

/// The eave height of a wall's plane and its wall line, a point of it and its
/// direction; `None` for a wall without an eave.
pub(super) type EaveOf<'a> = dyn Fn(usize) -> Option<(f64, V2, V2)> + 'a;

/// Whether `q` lies on the eave line of the band `b`.
fn on_eave(b: &Band, q: V2) -> bool {
    (b.n.dot(q) - b.lo).abs() <= POINT_EPS_X16
}

/// Where `q` lies along the band `b`.
fn along_eave(b: &Band, q: V2) -> f64 {
    b.n.cross(q)
}

/// Adds the overhangs of one eave height to `parts` (MODEL-017): what the
/// sweep `over` has within `bands` that the roof does not have yet. Under
/// one of them stays only what comes in under its edge, or goes on there
/// from what has come in under a lower one beside it (`came_in`).
#[allow(clippy::too_many_arguments)]
pub(super) fn overhangs(
    parts: &mut Vec<Part>,
    over: &Roof,
    bands: &[Band],
    later: &[Band],
    own: &[usize],
    beside: &[Beside],
    own_strips: &[Vec<(usize, Band, Vec<usize>)>],
    came_in: &mut CameIn,
    eave: &EaveOf,
    layer: usize,
) -> Result<Vec<Line>, RoofError> {
    let mut new = new_pieces(parts, over, bands, later, own, layer)?;
    // Over a lower roof that runs in under the overhang of a wall, the
    // overhang is that wall's own plane. The sweep of its height puts the
    // plane of a wall parallel to it there where the lower wall has no
    // side in the eave outline; that plane lies beside the wall's, not
    // over the lower roof. `carried` names the pieces of the wall's plane
    // put there, and the lower walls they lie over.
    let mut put: Vec<(Part, &[usize])> = Vec::new();
    let mut drawn: Vec<Line> = Vec::new();
    for b in beside {
        carry_beside(parts, over, b, layer, &mut new, &mut put, &mut drawn)?;
    }
    let mut carried: Vec<(usize, &[usize])> = Vec::with_capacity(put.len());
    for (piece, lower) in put {
        carried.push((new.len(), lower));
        new.push(piece);
    }
    let edges = eave_edges(over, bands);
    let dives = dives_of(over);
    let mut under = unders(parts, &new, &carried, &edges, &dives, bands)?;
    let mut stays = stays_of(&under);
    go_on(&mut under, &mut stays, came_in, eave);
    came_in.extend(
        (under.iter().zip(&stays))
            .filter(|(_, stays)| **stays)
            .map(|(u, _)| (u.plane, u.poly.clone())),
    );
    cut_under(parts, new, &under, &stays, own_strips, over)?;
    Ok(drawn)
}

/// The pieces of the faces of `over` within `bands` that the roof's
/// `parts` do not have yet; refused where one ends above a lower part.
fn new_pieces(
    parts: &[Part],
    over: &Roof,
    bands: &[Band],
    later: &[Band],
    own: &[usize],
    layer: usize,
) -> Result<Vec<Part>, RoofError> {
    let mut new: Vec<Part> = Vec::new();
    for f in &over.faces {
        crate::work::tick(bands.len() + later.len() + parts.len());
        let Some(whole) = Part::of(f, layer)? else {
            continue;
        };
        // What of the face lies within the bands, every point once.
        let mut found: Vec<Poly> = Vec::new();
        let mut rest = whole.convex()?;
        for b in bands {
            let mut outside = Vec::with_capacity(rest.len());
            for x in &rest {
                let (within, beyond) = b.split(x);
                if within.is_empty() {
                    outside.push(x.clone());
                    continue;
                }
                found.push(within);
                outside.extend(beyond);
            }
            rest = outside;
        }
        // What lies between the wall line and the eave line of a higher
        // wall too is taken with that wall's height, from the sweep in
        // which both stand on their eave lines; but for the planes of
        // the walls of this height, whose overhangs run on under it.
        let later: &[Band] = if own.contains(&f.wall) { &[] } else { later };
        for b in later {
            found = found.iter().flat_map(|x| b.split(x).1).collect();
        }
        if found.is_empty() {
            continue;
        }
        // Without what the roof has of this plane already.
        for s in parts.iter() {
            if !one_plane_at_points(&s.plane, &whole.plane, &s.plan)
                || apart(&s.bounds(), &whole.bounds(), POINT_EPS)
            {
                continue;
            }
            for c in s.convex()? {
                found = found.iter().flat_map(|x| cut_out(x, &c)).collect();
            }
        }
        // An overhang lies above whatever is under it.
        for x in &found {
            crate::work::tick(parts.len());
            let at: Vec<V2> = x.iter().map(|(q, _)| *q).collect();
            for s in parts.iter() {
                if apart(&s.bounds(), &boxed(&at), POINT_EPS)
                    || one_plane_at_points(&s.plane, &whole.plane, &at)
                {
                    continue;
                }
                for c in s.convex()? {
                    let both = common(x, &c);
                    if both.is_empty() {
                        continue;
                    }
                    let under = where_above(&both, &s.plane, &whole.plane, SEAM_EPS);
                    if area(&under) > BESIDE_EPS_SQ
                        && under
                            .iter()
                            .any(|(q, _)| s.plane.at(*q) - whole.plane.at(*q) > 2.0 * BESIDE_EPS)
                    {
                        return Err(RoofError::NotCovered(Refusal::Ends));
                    }
                }
            }
        }
        new.extend(found.iter().map(|x| whole.cut(x)));
    }
    Ok(new)
}

/// The pieces of `new` of a plane parallel to the wall `b` that lie over
/// the lower roof beside it, with the wall's own plane carried there into
/// `put` (with the lower walls it lies over) and its sides into `drawn`.
fn carry_beside<'b>(
    parts: &[Part],
    over: &Roof,
    b: &'b Beside,
    layer: usize,
    new: &mut Vec<Part>,
    put: &mut Vec<(Part, &'b [usize])>,
    drawn: &mut Vec<Line>,
) -> Result<(), RoofError> {
    // The wall's surface segment by segment: each segment's plane
    // between the heights of its knots (MODEL-006).
    let mut segments: Vec<(Part, f64, f64)> = Vec::new();
    for face in over.faces.iter().filter(|f| f.wall == b.own) {
        if segments.iter().any(|(s, _, _)| s.segment == face.segment) {
            continue;
        }
        let Some(wall) = Part::of(face, layer)? else {
            continue;
        };
        let lo = face
            .segment
            .checked_sub(1)
            .filter(|k| *k >= 1)
            .and_then(|k| b.knots.get(k))
            .copied()
            .unwrap_or(f64::NEG_INFINITY);
        let hi = b.knots.get(face.segment).copied().unwrap_or(f64::INFINITY);
        segments.push((wall, lo, hi));
    }
    segments.sort_by_key(|(s, _, _)| s.segment);
    let Some(eave) = segments.first().map(|(s, _, _)| s.plane) else {
        return Ok(());
    };
    let mut kept: Vec<Part> = Vec::with_capacity(new.len());
    crate::work::tick(new.len() * (1 + parts.len()));
    for r in new.drain(..) {
        if !b.parallel.contains(&r.wall) {
            kept.push(r);
            continue;
        }
        // A parallel plane no more than `DRAWN_EPS` from the wall's
        // is the wall's own as drawn (MODEL-013): carried over the
        // lower roof as it is, it parts nothing from the wall's. Only
        // where the wall's surface is that one plane: a pitch break
        // above the eave is the wall's own (MODEL-006).
        let as_drawn = one_as_drawn(&r.plane, &eave) && b.knots.len() <= 1;
        let itself: [(Part, f64, f64); 1];
        let segments: &[(Part, f64, f64)] = if as_drawn {
            let whole: Poly = r.plan.iter().map(|q| (*q, Tag::Inner)).collect();
            itself = [(r.cut(&whole), f64::NEG_INFINITY, f64::INFINITY)];
            &itself
        } else {
            &segments
        };
        let mut moved = false;
        let mut rest = r.convex()?;
        for s in parts
            .iter()
            .filter(|s| s.layer == 0 && b.lower.contains(&s.wall))
        {
            if apart(&s.bounds(), &r.bounds(), POINT_EPS) {
                continue;
            }
            for c in s.convex()? {
                let mut left = Vec::with_capacity(rest.len());
                for x in &rest {
                    let both = common(x, &c);
                    if area(&both) <= BESIDE_EPS_SQ {
                        left.push(x.clone());
                        continue;
                    }
                    // The parallel plane goes over all of the lower
                    // face: it lies beside the overhang. The wall's
                    // own plane is put where it is above the lower
                    // roof; elsewhere the lower roof is open.
                    left.extend(cut_out(x, &both));
                    moved = true;
                    for (wall, lo, hi) in segments {
                        let flat = |z: f64| Plane {
                            g: V2::new(0.0, 0.0),
                            c: z,
                        };
                        let mut zone = where_above(&both, &wall.plane, &s.plane, 0.0);
                        if lo.is_finite() {
                            zone = where_above(&zone, &wall.plane, &flat(*lo), 0.0);
                        }
                        if hi.is_finite() {
                            zone = where_above(&zone, &flat(*hi), &wall.plane, 0.0);
                        }
                        if area(&zone) <= BESIDE_EPS_SQ {
                            continue;
                        }
                        edges_of(&zone, wall, *lo, b, s, drawn);
                        put.push((wall.cut(&zone), &b.lower));
                    }
                }
                rest = left;
            }
        }
        // Within the wall's own strip the overhang is the wall's own
        // surface, built as drawn: where its segment above a pitch
        // break rises over the parallel plane, that plane does not
        // come in under it (MODEL-006, MODEL-017).
        if !as_drawn && b.knots.len() > 1 {
            let mut left = Vec::with_capacity(rest.len());
            for x in &rest {
                crate::work::tick(segments.len());
                let (within, beyond) = b.band.split(x);
                if area(&within) <= BESIDE_EPS_SQ {
                    left.push(x.clone());
                    continue;
                }
                left.extend(beyond);
                moved = true;
                for (wall, lo, hi) in segments {
                    let flat = |z: f64| Plane {
                        g: V2::new(0.0, 0.0),
                        c: z,
                    };
                    let mut zone = within.clone();
                    if lo.is_finite() {
                        zone = where_above(&zone, &wall.plane, &flat(*lo), 0.0);
                    }
                    if hi.is_finite() {
                        zone = where_above(&zone, &flat(*hi), &wall.plane, 0.0);
                    }
                    if area(&zone) > BESIDE_EPS_SQ {
                        put.push((wall.cut(&zone), &[]));
                    }
                }
            }
            rest = left;
        }
        if moved {
            kept.extend(
                rest.iter()
                    .filter(|x| area(x) > BESIDE_EPS_SQ)
                    .map(|x| r.cut(x)),
            );
        } else {
            kept.push(r);
        }
    }
    *new = kept;
    Ok(())
}

/// The edges of the overhangs: the stretches of the walls' eave lines
/// along which their sweep has a line, each as (band, from, to) along the
/// band.
fn eave_edges(over: &Roof, bands: &[Band]) -> Vec<(usize, f64, f64)> {
    let mut edges: Vec<(usize, f64, f64)> = Vec::new();
    for l in &over.lines {
        crate::work::tick(bands.len());
        let (p, q) = (V2::new(l.a[0], l.a[1]), V2::new(l.b[0], l.b[1]));
        for (k, b) in bands.iter().enumerate() {
            if on_eave(b, p) && on_eave(b, q) {
                let (s, t) = (along_eave(b, p), along_eave(b, q));
                edges.push((k, s.min(t), s.max(t)));
            }
        }
    }
    edges
}

/// The level valleys of the sweep `over`: along them the front of a lower
/// roof goes on beneath the overhang that meets it there (MODEL-017).
fn dives_of(over: &Roof) -> Vec<(V2, V2)> {
    crate::work::tick(over.lines.len());
    over.lines
        .iter()
        .filter(|l| l.kind == LineKind::Valley && same_height(l.a[2], l.b[2]))
        .map(|l| (V2::new(l.a[0], l.a[1]), V2::new(l.b[0], l.b[1])))
        .collect()
}

/// Whether the edge `a`-`b` lies along one of the level valleys `dives`
/// for longer than a point (MODEL-013).
fn on_dive(dives: &[(V2, V2)], a: V2, b: V2) -> bool {
    let len = (b - a).len();
    len > BESIDE_EPS
        && dives.iter().any(|&(p, q)| {
            let u = (b - a) * (1.0 / len);
            let off = |x: V2| u.cross(x - a).abs() <= POINT_EPS_X16;
            let (s, t) = (u.dot(p - a), u.dot(q - a));
            off(p) && off(q) && s.max(t).min(len) - s.min(t).max(0.0) > BESIDE_EPS
        })
}

/// What each of the roof's `parts` has under the pieces `new`, and
/// whether it comes in under their edge, or goes on beneath them from a
/// level valley (`dives`).
fn unders(
    parts: &[Part],
    new: &[Part],
    carried: &[(usize, &[usize])],
    edges: &[(usize, f64, f64)],
    dives: &[(V2, V2)],
    bands: &[Band],
) -> Result<Vec<Under>, RoofError> {
    let mut under: Vec<Under> = Vec::new();
    for (i, s) in parts.iter().enumerate() {
        crate::work::tick(new.len());
        let mut pieces: Option<Vec<Poly>> = None;
        for r in new {
            if apart(&s.bounds(), &r.bounds(), POINT_EPS) {
                continue;
            }
            let poly: Poly = r.plan.iter().map(|q| (*q, Tag::Inner)).collect();
            // Also where the two are at one height: the valley of the
            // overhang with a plane it meets.
            let covered = where_above(&poly, &r.plane, &s.plane, -SEAM_EPS);
            if covered.is_empty() {
                continue;
            }
            if pieces.is_none() {
                pieces = Some(s.convex()?);
            }
            for c in pieces.iter().flatten() {
                let both = common(c, &covered);
                if area(&both) <= POINT_EPS_SQ {
                    continue;
                }
                let m = both.len();
                // Each side is looked for among the valleys and the edges.
                crate::work::tick(m * (dives.len() + edges.len()));
                let carries = carried
                    .iter()
                    .any(|(k, lower)| std::ptr::eq(r, &new[*k]) && lower.contains(&s.wall));
                let at_edge = carries
                    || (0..m).any(|k| on_dive(dives, both[k].0, both[(k + 1) % m].0))
                    || (0..m).any(|k| {
                        let (a, b) = (both[k].0, both[(k + 1) % m].0);
                        [a, b]
                            .iter()
                            .any(|q| r.plane.at(*q) - s.plane.at(*q) > 2.0 * SEAM_EPS)
                            && edges.iter().any(|&(e, from, to)| {
                                let band = &bands[e];
                                on_eave(band, a) && on_eave(band, b) && {
                                    let (s, t) = (along_eave(band, a), along_eave(band, b));
                                    s.max(t).min(to) - s.min(t).max(from) > BESIDE_EPS
                                }
                            })
                    });
                under.push(Under {
                    part: i,
                    by: r.wall,
                    plane: (s.wall, s.segment, s.layer),
                    poly: both,
                    at_edge,
                });
            }
        }
    }
    Ok(under)
}

/// Whether each of `under` stays under the overhang: what one plane has
/// there side by side comes in together.
fn stays_of(under: &[Under]) -> Vec<bool> {
    let mut group: Vec<usize> = (0..under.len()).collect();
    let boxes: Vec<[f64; 4]> = under
        .iter()
        .map(|u| boxed(&u.poly.iter().map(|(q, _)| *q).collect::<Vec<_>>()))
        .collect();
    for i in 0..under.len() {
        crate::work::tick(under.len());
        for j in i + 1..under.len() {
            if under[i].plane == under[j].plane
                && !apart(&boxes[i], &boxes[j], POINT_EPS)
                && share_a_side(&under[i].poly, &under[j].poly)
            {
                let (a, b) = (sets::root(&mut group, i), sets::root(&mut group, j));
                group[a] = b;
            }
        }
    }
    let mut comes_in = vec![false; under.len()];
    for (k, u) in under.iter().enumerate() {
        if u.at_edge {
            let g = sets::root(&mut group, k);
            comes_in[g] = true;
        }
    }
    let stays: Vec<bool> = (0..under.len())
        .map(|k| {
            let g = sets::root(&mut group, k);
            comes_in[g]
        })
        .collect();
    stays
}

/// Lets what of a plane `came_in` under the overhangs of the lower eave
/// heights go on under one beside it: the overhangs of two eave heights are
/// one roof over the lower one (MODEL-017). The overhang of an eave at the
/// plane's own height never lies over it; a plane from such an eave may do
/// behind its wall line, where it closes the overhang of the higher eave, so
/// a piece of `under` on both sides of that line is parted there.
fn go_on(under: &mut Vec<Under>, stays: &mut Vec<bool>, came_in: &CameIn, eave: &EaveOf) {
    // The pieces that may go on, not reached yet.
    let mut may: Vec<usize> = Vec::new();
    for k in 0..under.len() {
        crate::work::tick(came_in.len());
        let u = &under[k];
        if stays[k] || !came_in.iter().any(|(plane, _)| *plane == u.plane) {
            continue;
        }
        let (Some((by, a, along)), Some((own, _, _))) = (eave(u.by), eave(u.plane.0)) else {
            continue;
        };
        if by > own + DRAWN_EPS {
            may.push(k);
            continue;
        }
        let (n, at) = (along.left(), along.left().dot(a));
        let behind = clip(&u.poly, -n, -at, Tag::Inner);
        if area(&behind) <= POINT_EPS_SQ {
            continue;
        }
        let front = clip(&u.poly, n, at, Tag::Inner);
        may.push(k);
        if area(&front) > POINT_EPS_SQ {
            let front = Under {
                poly: front,
                ..under[k]
            };
            under[k].poly = behind;
            under.push(front);
            stays.push(false);
        }
    }
    let share = |plane: PlaneOf, a: &Poly, u: &Under| plane == u.plane && share_a_side(a, &u.poly);
    crate::work::tick(may.len() * came_in.len());
    let (mut on, mut rest): (Vec<usize>, Vec<usize>) = (may.into_iter())
        .partition(|&k| (came_in.iter()).any(|(plane, poly)| share(*plane, poly, &under[k])));
    while let Some(k) = on.pop() {
        crate::work::tick(rest.len());
        stays[k] = true;
        let (next, left) =
            (rest.into_iter()).partition(|&j| share(under[k].plane, &under[k].poly, &under[j]));
        rest = left;
        on.extend::<Vec<usize>>(next);
    }
}

/// The roof's `parts` without what goes under the overhangs, and the
/// pieces `new`.
fn cut_under(
    parts: &mut Vec<Part>,
    new: Vec<Part>,
    under: &[Under],
    stays: &[bool],
    own_strips: &[Vec<(usize, Band, Vec<usize>)>],
    over: &Roof,
) -> Result<(), RoofError> {
    let mut out: Vec<Part> = Vec::with_capacity(parts.len() + new.len());
    for (i, s) in parts.drain(..).enumerate() {
        crate::work::tick(under.len());
        // What of the plane lies within its own wall's strip stays under
        // the overhang that covers it there (MODEL-017).
        let strips: Vec<&(usize, Band, Vec<usize>)> = own_strips
            .get(s.layer)
            .into_iter()
            .flatten()
            .filter(|(l, _, _)| *l == s.wall)
            .collect();
        let cutters: Vec<Poly> = under
            .iter()
            .zip(stays)
            .filter(|(u, stays)| u.part == i && !**stays)
            .flat_map(|(u, _)| {
                let mut rest = vec![u.poly.clone()];
                for (_, b, by) in &strips {
                    if by.iter().any(|&h| over.lead.get(h) == Some(&u.by)) {
                        rest = rest.iter().flat_map(|x| b.split(x).1).collect();
                    }
                }
                rest.retain(|x| area(x).abs() > POINT_EPS_SQ);
                rest
            })
            .collect();
        if cutters.is_empty() {
            out.push(s);
            continue;
        }
        let mut pieces = s.convex()?;
        let before: f64 = pieces.iter().map(area).sum();
        for c in &cutters {
            pieces = pieces.iter().flat_map(|x| cut_out(x, c)).collect();
        }
        let after: f64 = pieces.iter().map(area).sum();
        if before - after <= BESIDE_EPS_SQ {
            out.push(s);
        } else {
            out.extend(pieces.iter().map(|x| s.cut(x)));
        }
    }
    out.extend(new);
    *parts = out;
    Ok(())
}

/// The sides of a piece of a wall's own plane carried over a lower roof
/// (MODEL-017), as lines: where the wall's plane and the lower plane are
/// at one height a valley, level at its foot an eave (a break where the
/// piece is of a segment above the eave, `lo`), otherwise a verge. Those
/// that lie beside more of the plane are no lines of the roof and are
/// dropped where the lines are put together.
pub(super) fn edges_of(
    x: &Poly,
    wall: &Part,
    lo: f64,
    b: &Beside,
    lower: &Part,
    out: &mut Vec<Line>,
) {
    let plane = &wall.plane;
    let m = x.len();
    let ccw = area(x) > 0.0;
    for i in 0..m {
        let (p, q) = (x[i].0, x[(i + 1) % m].0);
        let Some(d) = (q - p).unit() else { continue };
        if (q - p).len() <= POINT_EPS {
            continue;
        }
        let (zp, zq) = (plane.at(p), plane.at(q));
        // The inside of the piece lies on this side of the edge.
        let inward = if ccw { d.left() } else { -d.left() };
        let level_with =
            |o: &Plane| (zp - o.at(p)).abs() <= SURFACE_EPS && (zq - o.at(q)).abs() <= SURFACE_EPS;
        if level_with(&lower.plane) && !flat(zq - zp, (q - p).len()) {
            let (a, b2) = if zp <= zq {
                ((p, zp), (q, zq))
            } else {
                ((q, zq), (p, zp))
            };
            out.push(Line {
                kind: LineKind::Valley,
                a: [a.0.x, a.0.y, a.1],
                b: [b2.0.x, b2.0.y, b2.1],
                walls: [Some(b.own), Some(lower.wall)],
            });
            continue;
        }
        let kind = if flat(zq - zp, (q - p).len()) {
            if plane.g.dot(inward) <= 0.0 {
                continue;
            }
            if lo.is_finite() && (zp - lo).abs() <= SEAM_EPS {
                LineKind::Break
            } else {
                LineKind::Eave
            }
        } else if d.dot(b.u).abs() <= PARALLEL_EPS.sqrt() {
            if inward.dot(b.u) > 0.0 {
                LineKind::VergeLeft
            } else {
                LineKind::VergeRight
            }
        } else {
            LineKind::VergeOblique
        };
        out.push(Line {
            kind,
            a: [p.x, p.y, zp],
            b: [q.x, q.y, zq],
            walls: [Some(b.own), None],
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    /// The plan `[0, 1] x [0, 1]`, level at the height `z`.
    fn level_piece(wall: usize, z: f64, layer: usize) -> Part {
        let plan: Vec<V2> = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)]
            .map(|(x, y)| V2::new(x, y))
            .to_vec();
        let at: Vec<[f64; 3]> = plan.iter().map(|q| [q.x, q.y, z]).collect();
        Part {
            wall,
            segment: 1,
            slope: 0.0,
            plane: Plane::of(&at).unwrap(),
            plan,
            whole: None,
            layer,
        }
    }

    /// INP-004: ten overhangs over one lower face, each piece with its four
    /// sides looked for among 100,000 level valleys, are 4 million steps, and
    /// all of them are counted. Where the caller's bound is a million, the
    /// look stops there: no more than one piece (400,000 steps) and one
    /// batch over it.
    #[test]
    fn looking_for_the_level_valleys_is_counted_and_stops_at_the_bound() {
        static STEPS: AtomicU64 = AtomicU64::new(0);
        static STOPPED: AtomicU64 = AtomicU64::new(0);
        fn charge(n: u64) {
            STEPS.fetch_add(n, Ordering::Relaxed);
        }
        fn stop_at_a_million(n: u64) {
            if STOPPED.fetch_add(n, Ordering::Relaxed) + n > 1_000_000 {
                std::panic::resume_unwind(Box::new("over the bound"));
            }
        }
        let lower = [level_piece(0, 0.0, 0)];
        let over: Vec<Part> = (0..10).map(|_| level_piece(1, 1.0, 1)).collect();
        let dives: Vec<(V2, V2)> = (0..100_000)
            .map(|k| f64::from(k) + 5.0)
            .map(|x| (V2::new(x, 5.0), V2::new(x, 6.0)))
            .collect();
        let look = || unders(&lower, &over, &[], &[], &dives, &[]).map(|u| u.len());
        assert_eq!(crate::work::metered(charge, look), Ok(10));
        let steps = STEPS.load(Ordering::Relaxed);
        assert!(steps >= 4_000_000, "{steps}");
        let stopped = std::panic::catch_unwind(|| crate::work::metered(stop_at_a_million, look));
        assert!(stopped.is_err());
        let steps = STOPPED.load(Ordering::Relaxed);
        assert!(steps <= 1_500_000, "{steps}");
    }
}
