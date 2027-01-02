//! What a finished roof of the sweeps leaves out of the declared overhangs, a
//! piece without any roof or one of two roofs over each other: refused, put
//! right from the definition or named, never passed over in silence
//! (`MODEL-017`, `MODEL-024`).

use super::*;

/// What is left of the declared overhang straight in front of the wall `i`
/// outside the plans `roofed`, as convex pieces.
pub(super) fn front_left(groups: &[Group], i: usize, roofed: &[Poly]) -> Vec<Poly> {
    uncovered(front(groups, i), roofed)
}

/// The Front of the wall `i` (`MODEL-017`): the strip of its declared overhang
/// straight in front of it, as far as the eave outline goes ([`in_outline`]).
fn front(groups: &[Group], i: usize) -> Poly {
    let f = Frame::of(&groups[i]);
    in_outline(groups, i, f.rect(0.0, f.len, -groups[i].overhang, 0.0))
}

/// The strip of the wall `i` as far as the eave lines go of the neighbours round
/// outside corners whose eaves are level with its own.
fn raised_front(groups: &[Group], i: usize) -> Poly {
    let (g, m) = (&groups[i], groups.len());
    let f = Frame::of(g);
    let eave = |o: &Group| o.profile.first_knot().filter(|_| o.eave_wall);
    let level =
        |o: &Group| (eave(o).zip(eave(g))).is_some_and(|(a, b)| crate::predicates::level(a, b));
    let (h, k) = (&groups[(i + m - 1) % m], &groups[(i + 1) % m]);
    [(h, convex(h, g)), (k, convex(g, k))]
        .iter()
        .filter(|(o, corner)| *corner && level(o))
        .fold(f.rect(0.0, f.len, -g.overhang, 0.0), |x, (o, _)| {
            Frame::of(o).d_at_least(&x, -o.overhang)
        })
}

/// What of `x`, in front of the wall `i`, lies within the eave outline round its
/// outside corners (`MODEL-002`): where the corner is wider than a right angle
/// and the neighbour has the smaller overhang, the neighbour's eave line cuts the
/// end off the wall's strip.
pub(super) fn in_outline(groups: &[Group], i: usize, x: Poly) -> Poly {
    let (g, m) = (&groups[i], groups.len());
    let (h, k) = (&groups[(i + m - 1) % m], &groups[(i + 1) % m]);
    [(h, convex(h, g)), (k, convex(g, k))]
        .iter()
        .filter(|(o, corner)| *corner && o.u.dot(g.u) > SQUARE_EPS)
        .fold(x, |x, (o, _)| Frame::of(o).d_at_least(&x, -o.overhang))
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

/// Whether the plan that the convex `pieces` cover side by side is wider than
/// `DRAWN_EPS` somewhere: a circle of more than that across fits in it. A narrower
/// strip is no roof as drawn, and is not missed. It is asked of the pieces
/// together, for how a plan falls into them depends on where the outline starts and
/// on its hand (`MODEL-012`). One drawn as wide as that is not wider in any pose,
/// whatever turning the plan leaves of its digits.
pub(super) fn wide(pieces: &[Poly]) -> bool {
    // A cut keeps what lies within `POINT_EPS` of its line.
    let r = DRAWN_EPS * 0.5 + 2.0 * POINT_EPS;
    let sides = |x: &Poly| {
        let n = x.len();
        (0..n)
            .map(|i| (x[i].0, x[(i + 1) % n].0))
            .collect::<Vec<_>>()
    };
    let round = |x: &Poly| {
        !sides(x)
            .into_iter()
            .fold(x.clone(), |rest, (a, b)| {
                let Some(u) = (b - a).unit() else {
                    return rest;
                };
                let n = u.left() * -1.0;
                clip(&rest, n, n.dot(a) - r, Tag::Inner)
            })
            .is_empty()
    };
    if pieces.iter().any(round) {
        return true;
    }
    if pieces.len() < 2 {
        return false;
    }
    // The sides of the plan they cover together, and what of the plan is not
    // within `r` of one.
    let mut near = Vec::new();
    for (k, x) in pieces.iter().enumerate() {
        crate::work::tick(x.len() * pieces.len());
        for (a, b) in sides(x) {
            let Some(u) = (b - a).unit() else { continue };
            let len = (b - a).len();
            let mut shared: Vec<(f64, f64)> = Vec::new();
            for (_, y) in pieces.iter().enumerate().filter(|(o, _)| *o != k) {
                shared.extend(sides(y).into_iter().filter_map(|(c, d)| {
                    let on = |q: V2| u.cross(q - a).abs() <= BESIDE_EPS;
                    let (from, to) = (u.dot(d - a), u.dot(c - a));
                    (on(c) && on(d) && from < to).then_some((from, to))
                }));
            }
            shared.sort_by(|p, q| p.0.total_cmp(&q.0));
            shared.push((len, len));
            let mut at = 0.0;
            for (from, to) in shared {
                if from.min(len) - at > BESIDE_EPS {
                    let (p, q) = (
                        a + u * (at - 2.0 * BESIDE_EPS),
                        a + u * (from.min(len) + 2.0 * BESIDE_EPS),
                    );
                    let n = u.left() * r;
                    near.push(
                        [p - n, q - n, q + n, p + n]
                            .map(|q| (q, Tag::Inner))
                            .to_vec(),
                    );
                }
                at = to.max(at);
            }
        }
    }
    pieces
        .iter()
        .any(|x| !uncovered(x.clone(), &near).is_empty())
}

/// The lead walls with a piece of their declared overhang ([`front`])
/// without roof on `roof` that it does not name yet, in the scope of the
/// definition and out of it. A face
/// that cannot be cut into triangles roofs nothing here: a wall is rather
/// named than passed over.
fn bare_walls(groups: &[Group], roof: &Roof) -> Vec<usize> {
    let mut roofed: Vec<Poly> = Vec::new();
    for f in &roof.faces {
        let Ok(Some(p)) = Part::of(f, 0) else {
            continue;
        };
        roofed.extend(cut_face(&p).unwrap_or_default());
    }
    crate::work::tick(groups.len() * roofed.len());
    let mut bare: Vec<usize> = groups
        .iter()
        .enumerate()
        .filter(|(_, g)| !g.point && g.overhang > POINT_EPS)
        .map(|(i, g)| (i, roof.lead.get(g.lead).copied().unwrap_or(g.lead)))
        .filter(|(_, lead)| !roof.without_overhang.contains(lead))
        .filter(|&(i, _)| !recess_closed(groups, i))
        .filter(|&(i, lead)| {
            // A wall raised above the roof, which has no plane in it, has its whole
            // strip: what of it lies beyond a lower eave line is missed.
            let has_plane = !groups[i].eave_wall || roof.faces.iter().any(|f| f.wall == lead);
            wide(&front_left(groups, i, &roofed))
                || !has_plane && wide(&uncovered(raised_front(groups, i), &roofed))
        })
        .map(|(_, lead)| lead)
        .collect();
    bare.sort_unstable();
    bare.dedup();
    bare
}

/// A convex piece of a face: the lead wall of its plane, the plane, the plan.
pub(super) type Faced = (usize, Plane, Poly);

/// A face as convex pieces. The sweeps leave a crack a tenth of a millimetre wide
/// in some, on one hand of the plan and not on the other, whose sides cross: such a
/// face is cut with the corners that near each other as one.
fn cut_face(p: &Part) -> Result<Vec<Poly>, RoofError> {
    p.convex().or_else(|e| {
        let near = |a: &V2, b: &V2| (*a - *b).len() <= 4.0 * BESIDE_EPS;
        let mut plan: Vec<V2> = Vec::with_capacity(p.plan.len());
        for q in &p.plan {
            if plan.last().is_none_or(|l| !near(l, q)) {
                plan.push(*q);
            }
        }
        while plan.len() > 1 && near(&plan[0], &plan[plan.len() - 1]) {
            plan.pop();
        }
        triangles(&super::super::clean(&plan), |_| Tag::Inner).map_err(|_| e)
    })
}

/// The faces of a finished roof as convex pieces.
fn pieces(roof: &Roof) -> Result<Vec<Faced>, RoofError> {
    let mut out = Vec::new();
    for f in &roof.faces {
        if let Some(p) = Part::of(f, 0)? {
            out.extend(cut_face(&p)?.into_iter().map(|x| (p.wall, p.plane, x)));
        }
    }
    Ok(out)
}

/// What is left of each plane of `all` outside the pieces `there` of one plane
/// with it as drawn: its lead wall and the pieces, where they are wider than
/// `DRAWN_EPS` together ([`wide`]).
fn left_of(all: &[Faced], there: &[Faced]) -> Vec<(usize, Vec<Poly>)> {
    let mut planes: Vec<(usize, &Plane, Vec<Poly>)> = Vec::new();
    for (wall, plane, x) in all {
        crate::work::tick(there.len() + planes.len());
        let same: Vec<Poly> = there
            .iter()
            .filter(|(_, p, _)| one_as_drawn(p, plane))
            .map(|(_, _, y)| y.clone())
            .collect();
        let rest = uncovered(x.clone(), &same);
        if rest.is_empty() {
            continue;
        }
        match (planes.iter_mut()).find(|(w, p, _)| w == wall && one_as_drawn(p, plane)) {
            Some((_, _, left)) => left.extend(rest),
            None => planes.push((*wall, plane, rest)),
        }
    }
    (planes.into_iter())
        .filter(|(_, _, left)| wide(left))
        .map(|(wall, _, left)| (wall, left))
        .collect()
}

/// Whether the roof `there` lacks a piece that `all` has.
fn lacks_a_face(all: &[Faced], there: &[Faced]) -> bool {
    !left_of(all, there).is_empty()
}

/// The places on the convex pieces `left` over which fewer of the pieces `there`
/// lie over each other than of `all`: whether some of them, wider than
/// `DRAWN_EPS` together, have none of `there` over them, and whether some have one.
fn fewer_layers(all: &[Faced], there: &[Faced], left: &[Poly]) -> [bool; 2] {
    let mut kinds = [Vec::new(), Vec::new()];
    for x in left {
        let bounds = poly_bounds(std::slice::from_ref(x));
        // Per place how many of `all` and of `there` lie over it.
        let mut places = vec![(x.clone(), [0, 0])];
        for (side, on) in [all, there].into_iter().enumerate() {
            crate::work::tick(on.len());
            for (_, _, y) in on {
                if apart(&poly_bounds(std::slice::from_ref(y)), &bounds, POINT_EPS) {
                    continue;
                }
                crate::work::tick(places.len());
                let mut cut = Vec::with_capacity(places.len());
                for (place, n) in places {
                    let shared = common(&place, y);
                    if shared.is_empty() {
                        cut.push((place, n));
                        continue;
                    }
                    cut.extend(cut_out(&place, y).into_iter().map(|r| (r, n)));
                    let mut n = n;
                    n[side] += 1;
                    cut.push((shared, n));
                }
                places = cut;
            }
        }
        for (place, [of_all, given]) in places {
            if given < of_all {
                kinds[usize::from(given > 0)].push(place);
            }
        }
    }
    kinds.map(|places| wide(&places))
}

/// The places where the roof `there` lacks a roof that `all` has, wider than
/// `DRAWN_EPS`: of each, whether `there` has another roof over it, or none and the
/// place is bare. A piece of a face of `all` is missing on it, and fewer roofs lie
/// over each other there; where only another plane lies there nothing is lacking.
/// Each plane is asked by itself: what `there` has too much elsewhere does not
/// make up for it.
fn lacking(all: &[Faced], there: &[Faced]) -> Vec<bool> {
    let mut out = Vec::new();
    for (_, left) in left_of(all, there) {
        let [bare, under] = fewer_layers(all, there, &left);
        out.extend(bare.then_some(false));
        out.extend(under.then_some(true));
    }
    out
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
    let strips: Vec<Poly> = (0..groups.len())
        .filter(|&i| !groups[i].point && groups[i].overhang > POINT_EPS)
        .map(|i| front(groups, i))
        .collect();
    let mut out = Missing::default();
    for (wall, left) in left_of(&all, &there) {
        crate::work::tick(left.len() * (strips.len() + walls.len()));
        let before = (strips.iter()).map(|s| {
            left.iter()
                .map(|y| common(y, s))
                .filter(|y| !y.is_empty())
                .collect()
        });
        let outside = (left.iter())
            .flat_map(|y| uncovered(y.clone(), &walls))
            .collect();
        let asked: Vec<Vec<Poly>> = before.chain([outside]).collect();
        for places in asked.iter().filter(|p| wide(p)) {
            let [bare, under] = fewer_layers(&all, &there, places);
            out.bare.extend(bare.then_some(wall));
            out.under.extend(under.then_some(wall));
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
    let short = |r: &Roof| !bare_walls(groups, r).is_empty();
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
/// piece of its declared overhang without roof (`without_overhang`), and every
/// wall whose plane is missing over or under another roof in one
/// (`layer_left_out`, `MODEL-024`). The latter, and the band carried past a wall's
/// end where no roof lies, is asked only of buildings out of the scope for the
/// eaves or pitches at an inside corner or a joint ([`apart_inside`]).
pub(in crate::roof) fn named(groups: &[Group], mut roof: Roof) -> Roof {
    let bare = bare_walls(groups, &roof);
    if apart_inside(groups) {
        let missing = missing_layers(groups, &roof).unwrap_or_default();
        roof.layer_left_out = missing.under;
        roof.without_overhang.extend(missing.bare);
    }
    roof.without_overhang.extend(bare);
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
