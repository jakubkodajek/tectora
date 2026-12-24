//! What a finished roof of the sweeps leaves out of the declared overhangs, a
//! piece without any roof or one of two roofs over each other: refused, put
//! right from the definition or named, never passed over in silence
//! (`MODEL-017`, `MODEL-024`).

use super::*;

/// What is left of the declared overhang straight in front of the wall `g`
/// outside the plans `roofed`, as convex pieces.
pub(super) fn front_left(g: &Group, roofed: &[Poly]) -> Vec<Poly> {
    uncovered(front(g), roofed)
}

/// The strip of the declared overhang straight in front of the wall `g`.
fn front(g: &Group) -> Poly {
    let f = Frame::of(g);
    f.rect(0.0, f.len, -g.overhang, 0.0)
}

/// The strip of the wall `i` as far as the eave outline goes round its outside
/// corners (`MODEL-002`): where a neighbour with its eave at the same height
/// has the smaller overhang and the corner is wider than a right angle, the
/// neighbour's eave line cuts the end off the strip.
fn mitred_front(groups: &[Group], i: usize) -> Poly {
    let (g, m) = (&groups[i], groups.len());
    let level = |o: &Group| {
        o.eave_wall
            && match (o.profile.first_knot(), g.profile.first_knot()) {
                (Some(a), Some(b)) => crate::predicates::level(a, b),
                _ => false,
            }
    };
    let (h, k) = (&groups[(i + m - 1) % m], &groups[(i + 1) % m]);
    [(h, convex(h, g)), (k, convex(g, k))]
        .iter()
        .filter(|(o, corner)| *corner && level(o))
        .fold(front(g), |x, (o, _)| {
            Frame::of(o).d_at_least(&x, -o.overhang)
        })
}

/// What is left of the convex `front` outside the plans `roofed`.
fn uncovered(front: Poly, roofed: &[Poly]) -> Vec<Poly> {
    if front.is_empty() {
        return Vec::new();
    }
    let bounds = boxed(&front.iter().map(|(q, _)| *q).collect::<Vec<_>>());
    let mut rest = vec![front];
    for x in roofed {
        if apart(&poly_bounds(std::slice::from_ref(x)), &bounds, POINT_EPS) {
            continue;
        }
        crate::work::tick(rest.len());
        rest = rest.iter().flat_map(|r| cut_out(r, x)).collect();
        if rest.is_empty() {
            break;
        }
    }
    rest
}

/// Whether the convex `x` is wider than `DRAWN_EPS` in every direction: a
/// narrower strip is no roof as drawn, and is not missed.
fn wide(x: &Poly) -> bool {
    let n = x.len();
    n > 2
        && (0..n).all(|i| {
            let (a, b) = (x[i].0, x[(i + 1) % n].0);
            (b - a)
                .unit()
                .is_none_or(|u| x.iter().any(|(q, _)| u.cross(*q - a).abs() > DRAWN_EPS))
        })
}

/// The lead walls with a piece of their declared overhang, `strip` for the
/// wall of an index, without roof on `roof` that it does not name yet. A face
/// that cannot be cut into triangles roofs nothing here: a wall is rather
/// named than passed over.
fn bare_walls(groups: &[Group], roof: &Roof, strip: impl Fn(usize) -> Poly) -> Vec<usize> {
    let mut roofed: Vec<Poly> = Vec::new();
    for f in &roof.faces {
        let Ok(Some(p)) = Part::of(f, 0) else {
            continue;
        };
        roofed.extend(triangles(&p.plan, |_| Tag::Inner).unwrap_or_default());
    }
    crate::work::tick(groups.len() * roofed.len());
    let mut bare: Vec<usize> = groups
        .iter()
        .enumerate()
        .filter(|(_, g)| !g.point && g.overhang > POINT_EPS)
        .map(|(i, g)| (i, roof.lead.get(g.lead).copied().unwrap_or(g.lead)))
        .filter(|(_, lead)| !roof.without_overhang.contains(lead))
        .filter(|&(i, _)| !recess_closed(groups, i))
        .filter(|&(i, _)| uncovered(strip(i), &roofed).iter().any(wide))
        .map(|(_, lead)| lead)
        .collect();
    bare.sort_unstable();
    bare.dedup();
    bare
}

/// The lead walls with a piece of their declared overhang that only the plane of a
/// wall across from it roofs: that plane passes under the start of the wall's own
/// over its line and the two close in front of it, so what lies there behind the
/// ridge is no roof of this wall (`MODEL-024`), as in a house so shallow that its
/// roof closes below the wall. From eaves that are level it is one: there the two
/// planes are the roof of the eave outline (`MODEL-002`).
fn overrun(groups: &[Group], roof: &Roof) -> Result<Vec<usize>, RoofError> {
    let faces = pieces(roof)?;
    let lead_of = |g: &Group| roof.lead.get(g.lead).copied().unwrap_or(g.lead);
    let mut out = Vec::new();
    for (i, g) in groups.iter().enumerate() {
        crate::work::tick(groups.len() + faces.len());
        let n = g.u.left();
        // The walls across from it, behind it, with an eave at another height.
        let eave = |o: &Group| o.profile.first_knot();
        let apart = |o: &Group| (eave(o).zip(eave(g))).is_some_and(|(y, z)| !level(y, z));
        let across: Vec<usize> = groups
            .iter()
            .filter(|o| o.eave_wall && !o.point && opposite(o.u, g.u))
            .filter(|o| n.dot(o.a - g.a) > POINT_EPS && apart(o))
            .map(lead_of)
            .collect();
        let asked = g.eave_wall && !g.point && g.overhang > POINT_EPS;
        if !asked || across.is_empty() || recess_closed(groups, i) {
            continue;
        }
        let Some((_, start, _)) = g.profile.delayed(g.overhang) else {
            continue;
        };
        let runs_out =
            |(wall, plane, _): &&Faced| across.contains(wall) && plane.at(g.a) < start - DRAWN_EPS;
        let (over, others): (Vec<&Faced>, Vec<&Faced>) = faces.iter().partition(runs_out);
        let others: Vec<Poly> = others.into_iter().map(|f| f.2.clone()).collect();
        let strip = front(g);
        let ran = |f: &&Faced| uncovered(common(&strip, &f.2), &others).iter().any(wide);
        if over.iter().any(ran) {
            out.push(lead_of(g));
        }
    }
    Ok(out)
}

/// A convex piece of a face: the lead wall of its plane, the plane, the plan.
pub(super) type Faced = (usize, Plane, Poly);

/// The faces of a finished roof as convex pieces.
fn pieces(roof: &Roof) -> Result<Vec<Faced>, RoofError> {
    let mut out = Vec::new();
    for f in &roof.faces {
        if let Some(p) = Part::of(f, 0)? {
            out.extend(p.convex()?.into_iter().map(|x| (p.wall, p.plane, x)));
        }
    }
    Ok(out)
}

/// What is left of the convex `x`, of the plane `plane`, outside the pieces
/// `there` of one plane with it as drawn, as pieces wider than `DRAWN_EPS`.
fn left_of(x: Poly, plane: &Plane, there: &[Faced]) -> Vec<Poly> {
    crate::work::tick(there.len());
    let same: Vec<Poly> = there
        .iter()
        .filter(|(_, p, _)| one_as_drawn(p, plane))
        .map(|(_, _, y)| y.clone())
        .collect();
    let mut rest = uncovered(x, &same);
    rest.retain(wide);
    rest
}

/// Whether the roof `there` lacks a piece that `all` has.
fn lacks_a_face(all: &[Faced], there: &[Faced]) -> bool {
    all.iter()
        .any(|(_, plane, x)| !left_of(x.clone(), plane, there).is_empty())
}

/// The places on the convex `x`, wider than `DRAWN_EPS`, over which fewer of
/// the pieces `there` lie over each other than of `all`: of each, whether one of
/// `there` lies over it at all.
fn fewer_layers(all: &[Faced], there: &[Faced], x: Poly) -> Vec<bool> {
    let bounds = poly_bounds(std::slice::from_ref(&x));
    // Per place how many of `all` and of `there` lie over it.
    let mut places = vec![(x, [0, 0])];
    for (side, on) in [all, there].into_iter().enumerate() {
        crate::work::tick(on.len());
        for (_, _, y) in on {
            if apart(&poly_bounds(std::slice::from_ref(y)), &bounds, POINT_EPS) {
                continue;
            }
            crate::work::tick(places.len());
            let mut cut = Vec::with_capacity(places.len());
            for (place, n) in places {
                cut.extend(cut_out(&place, y).into_iter().map(|r| (r, n)));
                let mut n = n;
                n[side] += 1;
                cut.push((common(&place, y), n));
            }
            cut.retain(|(place, _)| wide(place));
            places = cut;
        }
    }
    let fewer = places.iter().filter(|(_, [of_all, given])| given < of_all);
    fewer.map(|(_, [_, given])| *given > 0).collect()
}

/// The places where the roof `there` lacks a roof that `all` has, wider than
/// `DRAWN_EPS`: of each, whether `there` has another roof over it, or none and the
/// place is bare. A piece of a face of `all` is missing on it, and fewer roofs lie
/// over each other there; where only another plane lies there nothing is lacking.
/// Each piece is asked by itself: what `there` has too much elsewhere does not
/// make up for it.
fn lacking(all: &[Faced], there: &[Faced]) -> Vec<bool> {
    all.iter()
        .flat_map(|(_, plane, x)| left_of(x.clone(), plane, there))
        .flat_map(|y| fewer_layers(all, there, y))
        .collect()
}

/// The lead walls of the pieces that `roof` lacks outside the walls or straight
/// in front of one, by the definition's roof laid round its own faces inside
/// them ([`laid_round`]).
#[derive(Default)]
struct Missing {
    /// Over or under another roof ([`fewer_layers`]).
    under: Vec<usize>,
    /// Where no roof lies.
    bare: Vec<usize>,
}

fn missing_layers(groups: &[Group], roof: &Roof) -> Result<Missing, RoofError> {
    let there = pieces(roof)?;
    let all = laid_round(groups, roof, &there)?;
    let walls = within_walls(groups)?;
    let strips: Vec<Poly> = groups
        .iter()
        .filter(|g| !g.point && g.overhang > POINT_EPS)
        .map(front)
        .collect();
    let mut out = Missing::default();
    for (wall, plane, x) in &all {
        for y in left_of(x.clone(), plane, &there) {
            crate::work::tick(strips.len());
            let mut asked: Vec<Poly> = strips.iter().map(|s| common(&y, s)).collect();
            asked.extend(uncovered(y, &walls));
            asked.retain(wide);
            for roofed in (asked.into_iter()).flat_map(|z| fewer_layers(&all, &there, z)) {
                match roofed {
                    true => out.under.push(*wall),
                    false => out.bare.push(*wall),
                }
            }
        }
    }
    for walls in [&mut out.under, &mut out.bare] {
        walls.sort_unstable();
        walls.dedup();
    }
    Ok(out)
}

/// The sweep's `roof` of a building in the scope of the definition, where the
/// definition leaves something undecided, given only whole (`MODEL-017`). It
/// is refused by name where it leaves a piece of a declared overhang without
/// roof and does not name its wall. Where it lacks a roof that the definition
/// has ([`lacking`]), the definition's roof is the answer if it leaves nothing
/// bare itself and has all of the sweep's faces too. It also is where it is
/// `undecided` only for a piece of an overhang that rule 2 drops and the sweep's
/// lacks one of two roofs over each other: a plane that its walls do not carry, or
/// a crossing in front of a gable, may itself be the roof the sweep lacks.
/// Otherwise a roof that lacks one of two is refused by that name, and one with a
/// bare place, whose wall it names, is given. Of a definition's roof that fails its own check the pieces outside the
/// walls are asked ([`missing_layers`]).
pub(in crate::roof) fn whole(
    groups: &[Group],
    lead: &[usize],
    roof: Roof,
    undecided: &RoofError,
) -> Result<Roof, RoofError> {
    let short = |r: &Roof| !bare_walls(groups, r, |i| front(&groups[i])).is_empty();
    if short(&roof) {
        return Err(RoofError::NotCovered(Refusal::LeftBare));
    }
    let full = match roof_direct(groups, lead, Doubt::Build) {
        Err(RoofError::Unsound { .. } | RoofError::NotCovered(Refusal::NotOutline)) => {
            let missing = missing_layers(groups, &roof)?;
            return match (&missing.under[..], &missing.bare[..]) {
                ([], []) => Ok(roof),
                ([], _) => Err(RoofError::NotCovered(Refusal::LeftBare)),
                _ => Err(RoofError::NotCovered(Refusal::LayerMissing)),
            };
        }
        out => out?,
    };
    let (all, there) = (pieces(&full)?, pieces(&roof)?);
    let missing = lacking(&all, &there);
    if missing.is_empty() {
        return Ok(roof);
    }
    let layer = missing.contains(&true);
    let dropped = matches!(undecided, RoofError::NotCovered(Refusal::LeftBare));
    let decides = layer && dropped || !lacks_a_face(&there, &all);
    match (decides && !short(&full), layer) {
        (true, _) => Ok(full),
        (false, true) => Err(RoofError::NotCovered(Refusal::LayerMissing)),
        (false, false) => Ok(roof),
    }
}

/// The sweep's `roof` of a building out of that scope, every wall named with a
/// piece of its declared overhang without roof or with none of its own
/// ([`overrun`]) (`without_overhang`), and every
/// wall whose plane is missing over or under another roof in one
/// (`layer_left_out`, `MODEL-024`). The latter, and the band carried past a wall's
/// end where no roof lies, is asked only of buildings out of the scope for the
/// eaves or pitches at an inside corner or a joint ([`apart_inside`]).
pub(in crate::roof) fn named(groups: &[Group], mut roof: Roof) -> Roof {
    let bare = bare_walls(groups, &roof, |i| mitred_front(groups, i));
    if apart_inside(groups) {
        let missing = missing_layers(groups, &roof).unwrap_or_default();
        roof.layer_left_out = missing.under;
        roof.without_overhang.extend(missing.bare);
    }
    let overrun = overrun(groups, &roof).unwrap_or_default();
    roof.without_overhang
        .extend(bare.into_iter().chain(overrun));
    roof.without_overhang.sort_unstable();
    roof.without_overhang.dedup();
    roof
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(x0: f64, x1: f64, height: f64) -> Faced {
        let plan = [(x0, 0.0), (x1, 0.0), (x1, 1.0), (x0, 1.0)]
            .iter()
            .map(|&(x, y)| (V2::new(x, y), Tag::Inner))
            .collect();
        let g = V2::new(0.0, 0.0);
        (0, Plane { g, c: height }, plan)
    }

    #[test]
    fn a_roof_too_much_beside_one_that_is_missing_does_not_make_up_for_it() {
        // Two roofs over the left half and one over the right, against one
        // and two: three square metres on both.
        let all = [flat(0.0, 2.0, 1.0), flat(0.0, 1.0, 2.0)];
        let there = [flat(0.0, 2.0, 3.0), flat(1.0, 2.0, 2.0)];
        assert!(lacking(&all, &there).contains(&true) && lacking(&there, &all).contains(&true));
        // Another plane in the place of one is no roof missing.
        let other = [flat(0.0, 2.0, 3.0), flat(0.0, 1.0, 2.0)];
        assert!(lacking(&all, &other).is_empty() && lacks_a_face(&all, &other));
        // Nor is what is narrower than two walls are drawn apart.
        let nearly = [flat(0.0, 2.0, 1.0), flat(0.0, 0.996, 2.0)];
        assert!(lacking(&all, &nearly).is_empty() && !lacks_a_face(&all, &nearly));
        // Where no roof lies the place is bare, and lacks none under another.
        let bare = lacking(&all, &[flat(1.0, 2.0, 1.0)]);
        assert!(!bare.is_empty() && !bare.contains(&true));
    }
}
