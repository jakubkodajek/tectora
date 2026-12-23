//! The declared overhangs a finished roof leaves without roof: refused or
//! named, never passed over in silence (`MODEL-017`, `MODEL-024`).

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
/// wall of an index, without roof on `roof` that it does not name yet. A face that cannot be cut into
/// triangles roofs nothing here: a wall is rather named than passed over.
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

/// The sweep's `roof` of a building in the scope of the definition, given
/// only whole (`MODEL-017`): refused by name where it leaves a piece of a
/// declared overhang without roof and does not name its wall.
pub(in crate::roof) fn whole(groups: &[Group], roof: Roof) -> Result<Roof, RoofError> {
    match bare_walls(groups, &roof, |i| front(&groups[i])).is_empty() {
        true => Ok(roof),
        false => Err(RoofError::NotCovered(Refusal::LeftBare)),
    }
}

/// The sweep's `roof` of a building out of that scope, every wall with a
/// piece of its declared overhang without roof named (`MODEL-024`).
pub(in crate::roof) fn named(groups: &[Group], mut roof: Roof) -> Roof {
    let bare = bare_walls(groups, &roof, |i| mitred_front(groups, i));
    roof.without_overhang.extend(bare);
    roof.without_overhang.sort_unstable();
    roof
}
