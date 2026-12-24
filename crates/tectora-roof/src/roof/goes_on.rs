//! What has come in under one overhang goes on under the one beside it
//! (MODEL-017).

use super::*;

/// The walls' plan, and with it where a wall's plane may be roof.
pub(super) struct Grounds<'a> {
    groups: &'a [Group],
    /// The plan of the walls, as convex pieces.
    pub(super) inside: Vec<Poly>,
    /// The recesses that the overhangs of their sides close.
    recesses: Vec<Band>,
    /// The strips in front of the gables: over them the roof inside goes on.
    gables: Vec<Band>,
}

impl<'a> Grounds<'a> {
    pub(super) fn of(groups: &'a [Group]) -> Result<Self, RoofError> {
        let plan = clean(&groups.iter().map(|g| g.a).collect::<Vec<_>>());
        let m = groups.len();
        let len = |k: usize| (groups[k % m].b - groups[k % m].a).len();
        let gable = |g: &&Group| !g.point && g.profile.first_knot().is_none();
        crate::work::tick(m);
        Ok(Grounds {
            groups,
            inside: triangles(&plan, |_| Tag::Inner)?,
            recesses: (0..m)
                .filter(|&g| recess_closed(groups, g))
                .map(|g| strip_before(&groups[g], len(g + m - 1).min(len(g + 1))))
                .collect(),
            gables: (groups.iter().filter(gable))
                .map(|g| strip_before(g, g.overhang))
                .collect(),
        })
    }

    /// The eave height of a wall's plane; `None` for a wall without an eave.
    fn eave(&self, wall: usize) -> Option<f64> {
        let g = self.groups.iter().find(|g| g.lead == wall && g.eave_wall)?;
        g.profile.first_knot()
    }

    /// What of `rest` lies in front of the wall of the plane `wall`, taken out
    /// of `rest`.
    fn in_front(&self, wall: usize, rest: &mut Vec<Poly>) -> Vec<Poly> {
        let mut found: Vec<Poly> = Vec::new();
        for g in self.groups.iter().filter(|g| carries(g, wall)) {
            let (n, c) = (g.u.left(), g.u.left().dot(g.a));
            found.extend(rest.iter().map(|r| clip(r, n, c, Tag::Inner)));
            *rest = rest.iter().map(|r| clip(r, -n, -c, Tag::Inner)).collect();
        }
        found
    }

    /// The strips the plane of `wall` wraps into behind its own wall line, of
    /// the eave walls round an outside corner of it and in line beyond that
    /// one, each with the eave of its wall: the plane lies in that overhang.
    fn wraps(&self, wall: usize) -> Vec<(Band, f64)> {
        let m = self.groups.len();
        let mut found = Vec::new();
        for (i, g) in self.groups.iter().enumerate() {
            if !carries(g, wall) {
                continue;
            }
            for step in [1, m - 1] {
                let side = if step == 1 { 1.0 } else { -1.0 };
                let mut first: Option<&Group> = None;
                for k in (1..m).map(|n| (i + n * step) % m) {
                    crate::work::tick(1);
                    let o = &self.groups[k];
                    if o.point {
                        continue;
                    }
                    let in_line = first.is_none_or(|f| {
                        same_direction(f.u, o.u) && f.u.left().dot(o.a - f.a).abs() <= POINT_EPS
                    });
                    if g.u.cross(o.u) * side <= PARALLEL_EPS || !in_line {
                        break;
                    }
                    first.get_or_insert(o);
                    if let Some(z) = o.profile.first_knot().filter(|_| o.eave_wall) {
                        found.push((strip_before(o, o.overhang), z));
                    }
                }
            }
        }
        found
    }

    /// The parts of `u` in which its plane may go on under the overhang over
    /// it, and the rest of it. Inside the walls and in a recess the overhangs
    /// close it may under every overhang: what lies over it there closes the
    /// overhang of a higher eave. Elsewhere outside only where its plane is
    /// roof, in front of its own wall, round a corner of it or over a gable:
    /// past the line of another wall it is none. And there only under the
    /// overhang of a higher eave, or a plane that is no roof there itself.
    fn parted(&self, u: &Under) -> (Vec<Poly>, Vec<Poly>) {
        let (Some(by), Some(own)) = (self.eave(u.by), self.eave(u.plane.0)) else {
            return (Vec::new(), vec![u.poly.clone()]);
        };
        let higher = |z: f64| z > own + DRAWN_EPS;
        let mut may: Vec<Poly> = Vec::new();
        let mut rest = vec![u.poly.clone()];
        for x in &self.inside {
            may.push(common(&u.poly, x));
            rest = rest.iter().flat_map(|r| cut_out(r, x)).collect();
        }
        for b in &self.recesses {
            may.extend(within(b, &mut rest));
        }
        // Which of it lies under a higher eave, and which not at all.
        let (mut under, mut off): (Vec<Poly>, Vec<Poly>) = (Vec::new(), Vec::new());
        for (b, eave) in self.wraps(u.by) {
            let found = within(&b, &mut rest);
            if higher(eave) {
                under.extend(found);
            } else {
                off.extend(found);
            }
        }
        if !higher(by) {
            off.extend(self.in_front(u.by, &mut rest));
            for b in &self.gables {
                off.extend(within(b, &mut rest));
            }
        }
        under.append(&mut rest);
        // Of that, where its own plane is roof.
        may.extend(self.in_front(u.plane.0, &mut under));
        for b in (self.wraps(u.plane.0).iter().map(|(b, _)| b)).chain(&self.gables) {
            may.extend(within(b, &mut under));
        }
        off.append(&mut under);
        may.retain(|x| area(x) > POINT_EPS_SQ);
        off.retain(|x| area(x) > POINT_EPS_SQ);
        if off.is_empty() {
            may = vec![u.poly.clone()];
        }
        (may, off)
    }
}

/// Whether the plane `wall` is that of the group `g`.
fn carries(g: &Group, wall: usize) -> bool {
    g.lead == wall && g.eave_wall && !g.point
}

/// What of `rest` lies in the strip `b`, taken out of `rest`.
fn within(b: &Band, rest: &mut Vec<Poly>) -> Vec<Poly> {
    let (found, beyond): (Vec<Poly>, Vec<Vec<Poly>>) = rest.iter().map(|r| b.split(r)).unzip();
    *rest = beyond.into_iter().flatten().collect();
    found
}

/// The strip in front of a wall, as long as the wall and `deep`.
fn strip_before(g: &Group, deep: f64) -> Band {
    let n = g.u.left();
    Band {
        n,
        lo: n.dot(g.a) - deep,
        hi: n.dot(g.a),
        from: -g.u.dot(g.b),
        to: -g.u.dot(g.a),
    }
}

/// Lets what of a plane `came_in` under the overhangs of the lower eave
/// heights go on under one beside it: the overhangs of two eave heights are
/// one roof over the lower one (MODEL-017). A piece of `under` that may go
/// on in a part only (`Grounds::parted`) is parted.
pub(super) fn go_on(
    under: &mut Vec<Under>,
    stays: &mut Vec<bool>,
    came_in: &CameIn,
    grounds: &Grounds,
) {
    // The pieces that may go on, not reached yet.
    let mut may: Vec<usize> = Vec::new();
    for k in 0..under.len() {
        crate::work::tick(came_in.len());
        if stays[k] || !came_in.iter().any(|(plane, _)| *plane == under[k].plane) {
            continue;
        }
        let (on, rest) = grounds.parted(&under[k]);
        if on.is_empty() {
            continue;
        }
        // The first part takes the place of the whole.
        may.push(k);
        may.extend(under.len()..under.len() + on.len() - 1);
        let mut parts: Vec<Under> = (on.into_iter().chain(rest))
            .map(|poly| under[k].part_of(poly))
            .collect();
        under[k] = parts.remove(0);
        under.extend(parts);
        stays.resize(under.len(), false);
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
