//! What a finished roof of the sweeps leaves out of the declared overhangs, a
//! piece without any roof or one of two roofs over each other: refused, put
//! right from the definition or named, never passed over in silence
//! (`MODEL-017`, `MODEL-024`).

use super::*;
use crate::predicates::TWICE_EPS;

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
                (Some(a), Some(b)) => (a - b).abs() <= DRAWN_EPS,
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

/// The faces of a finished roof as convex pieces: lead wall, plane, plan.
fn pieces(roof: &Roof) -> Result<Vec<(usize, Plane, Poly)>, RoofError> {
    let mut out = Vec::new();
    for f in &roof.faces {
        if let Some(p) = Part::of(f, 0)? {
            out.extend(p.convex()?.into_iter().map(|x| (p.wall, p.plane, x)));
        }
    }
    Ok(out)
}

/// The lead walls of the faces of `full` of which a piece is missing on
/// `roof`: no face of one plane with it as drawn lies there. What is narrower
/// than `DRAWN_EPS` is not missed.
fn missing(full: &Roof, roof: &Roof) -> Result<Vec<usize>, RoofError> {
    let there = pieces(roof)?;
    let mut out = Vec::new();
    for (wall, plane, x) in pieces(full)? {
        crate::work::tick(there.len());
        let same: Vec<Poly> = there
            .iter()
            .filter(|(_, p, _)| one_as_drawn(p, &plane))
            .map(|(_, _, y)| y.clone())
            .collect();
        if uncovered(x, &same).iter().any(wide) {
            out.push(wall);
        }
    }
    out.sort_unstable();
    out.dedup();
    Ok(out)
}

/// The lead walls of the faces that `roof` lacks over or under another one
/// within the strips of the declared overhangs: a piece of a face of `full`
/// is missing there, and `full` has more roofs over each other on it. Where
/// only another plane lies there nothing is lacking.
fn missing_layers(groups: &[Group], full: &Roof, roof: &Roof) -> Result<Vec<usize>, RoofError> {
    let (all, there) = (pieces(full)?, pieces(roof)?);
    let layers = |on: &[(usize, Plane, Poly)], x: &Poly| {
        crate::work::tick(on.len());
        on.iter().map(|(_, _, y)| area(&common(x, y))).sum::<f64>()
    };
    let mut out = Vec::new();
    for g in groups.iter().filter(|g| !g.point && g.overhang > POINT_EPS) {
        let strip = front(g);
        for (wall, plane, x) in &all {
            let x = common(x, &strip);
            if area(&x) <= POINT_EPS_SQ || out.contains(wall) {
                continue;
            }
            let same: Vec<Poly> = there
                .iter()
                .filter(|(_, p, _)| one_as_drawn(p, plane))
                .map(|(_, _, y)| y.clone())
                .collect();
            let lacks = |y: &Poly| wide(y) && layers(&all, y) - layers(&there, y) > TWICE_EPS;
            if uncovered(x, &same).iter().any(lacks) {
                out.push(*wall);
            }
        }
    }
    Ok(out)
}

/// Whether `full` roofs more of its plan twice than `roof`, by more than
/// `TWICE_EPS`: `roof` lacks one of two roofs that lie over each other.
fn roofs_more_twice(full: &Roof, roof: &Roof) -> bool {
    full.under_overhangs - roof.under_overhangs > TWICE_EPS
}

/// The sweep's `roof` of a building in the scope of the definition, where the
/// definition leaves something undecided, given only whole (`MODEL-017`). It
/// is refused by name where it leaves a piece of a declared overhang without
/// roof and does not name its wall. Where it lacks one of two roofs that the
/// definition has over each other, the definition's roof is the answer if it
/// has all of the sweep's faces: then the two agree where the definition
/// leaves it open, and only the missing roof tells them apart. Otherwise the
/// roof is refused by the name of what it lacks. A definition's roof that fails
/// its own check is nothing to compare with: the sweep's is given, as it passes
/// its checks (`answer`).
pub(in crate::roof) fn whole(
    groups: &[Group],
    lead: &[usize],
    roof: Roof,
) -> Result<Roof, RoofError> {
    let short = |r: &Roof| !bare_walls(groups, r, |i| front(&groups[i])).is_empty();
    if short(&roof) {
        return Err(RoofError::NotCovered(Refusal::LeftBare));
    }
    let full = match roof_direct(groups, lead, Doubt::Build) {
        Err(RoofError::Unsound { .. } | RoofError::NotCovered(Refusal::NotOutline)) => {
            return Ok(roof);
        }
        out => out?,
    };
    if !roofs_more_twice(&full, &roof) || missing(&full, &roof)?.is_empty() {
        return Ok(roof);
    }
    match short(&full) || !missing(&roof, &full)?.is_empty() {
        true => Err(RoofError::NotCovered(Refusal::LayerMissing)),
        false => Ok(full),
    }
}

/// The sweep's `roof` of a building out of that scope, every wall named with a
/// piece of its declared overhang without roof, or whose plane is missing over
/// or under another roof in a declared overhang (`MODEL-024`). Where the
/// definition has two roofs over each other is asked only of buildings out of
/// its scope for the eaves or pitches at an inside corner or a joint
/// ([`apart_inside`]), and only where it leaves nothing undecided.
pub(in crate::roof) fn named(groups: &[Group], lead: &[usize], mut roof: Roof) -> Roof {
    let mut lacks = bare_walls(groups, &roof, |i| mitred_front(groups, i));
    if apart_inside(groups)
        && let Ok(full) = roof_direct(groups, lead, Doubt::Refuse)
    {
        lacks.extend(missing_layers(groups, &full, &roof).unwrap_or_default());
    }
    roof.without_overhang.extend(lacks);
    roof.without_overhang.sort_unstable();
    roof.without_overhang.dedup();
    roof
}
