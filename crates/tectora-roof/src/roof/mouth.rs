//! What of a lower roof lies under the overhang of a recess's side that goes
//! on past the mouth of the recess it closes (MODEL-002, MODEL-017).

use super::*;

/// A wall beyond the mouth of a closed recess and the side it meets there, and
/// the walls whose overhangs lie over its own from across the mouth.
struct Mouth {
    /// The wall beyond the mouth.
    wall: usize,
    /// The side of the recess it meets round an outside corner.
    side: usize,
    /// The side across the recess, and the wall round that one's outside
    /// corner.
    over: [usize; 2],
}

/// Closing a recess takes the plane of its back away and no other: the front
/// of the wall beyond its mouth, and the zone round that wall's outside corner,
/// lie under the overhang of the side across the recess where that one's eave
/// is higher (MODEL-017). The sweep of the eave outline ends the lower plane on
/// that overhang's edge; here it goes on beneath it.
pub(super) fn under_the_mouths(groups: &[Group], mut roof: Roof) -> Result<Roof, RoofError> {
    for mouth in mouths(groups) {
        roof = under_the_mouth(groups, roof, &mouth)?;
    }
    Ok(roof)
}

/// The mouths beyond which a lower front lies under a higher overhang.
fn mouths(groups: &[Group]) -> Vec<Mouth> {
    let m = groups.len();
    let eave = |k: usize| {
        groups[k]
            .profile
            .first_knot()
            .filter(|_| groups[k].eave_wall)
    };
    let mut found = Vec::new();
    crate::work::tick(m);
    for g in (0..m).filter(|&g| closed_without_an_eave(groups, g)) {
        for step in [1, m - 1] {
            let at = |k: usize| (g + k * step) % m;
            let (side, wall) = (at(1), at(2));
            let over = [at(m - 1), at(m - 2)];
            let outside = |a: usize, b: usize| {
                let turn = groups[a].u.cross(groups[b].u);
                (if step == 1 { turn } else { -turn }) > PARALLEL_EPS
            };
            let lower = eave(wall)
                .zip(eave(over[0]))
                .is_some_and(|(low, high)| lower(low, high));
            if lower
                && !groups[wall].point
                && groups[wall].overhang > POINT_EPS
                && outside(side, wall)
            {
                found.push(Mouth { wall, side, over });
            }
        }
    }
    found
}

/// The planes of an eave wall from its eave line up, each with the segment of
/// the profile and the strip `lo <= n·p <= hi` it lies over.
fn planes(g: &Group) -> Vec<(usize, f64, Plane, f64, f64)> {
    let n = g.u.left();
    let mut from = line(g);
    let knots = g.profile.knots();
    let mut out = Vec::new();
    for (k, knot) in knots.iter().enumerate() {
        let to = knots
            .get(k + 1)
            .map_or(f64::INFINITY, |next| from + knot.slope * (next.z - knot.z));
        if knot.slope > 0.0 {
            let plane = Plane {
                g: n * (1.0 / knot.slope),
                c: knot.z - from / knot.slope,
            };
            out.push((k + 1, knot.slope, plane, from, to));
        }
        from = to;
    }
    out
}

fn under_the_mouth(groups: &[Group], roof: Roof, mouth: &Mouth) -> Result<Roof, RoofError> {
    let label = |k: usize| {
        roof.lead
            .get(groups[k].lead)
            .copied()
            .unwrap_or(groups[k].lead)
    };
    let (g, side) = (&groups[mouth.wall], &groups[mouth.side]);
    let own = label(mouth.wall);
    let low = g.profile.first_knot().unwrap_or(f64::INFINITY);
    let higher: Vec<usize> = (mouth.over.iter())
        .filter(|&&k| {
            let o = &groups[k];
            (o.profile.first_knot().filter(|_| o.eave_wall)).is_some_and(|z| lower(low, z))
        })
        .map(|&k| label(k))
        .collect();
    let mut parts = Vec::with_capacity(roof.faces.len());
    for f in &roof.faces {
        parts.extend(Part::of(f, 0)?);
    }
    // The front of the wall, and the zone round its corner with the side, where
    // its plane is the lower of the two (MODEL-017, Front and Corner).
    let (n, k) = (g.u.left(), side.u.left());
    let sides = planes(side);
    let mut found: Vec<(Part, Poly)> = Vec::new();
    for over in parts.iter().filter(|p| higher.contains(&p.wall)) {
        for (segment, slope, plane, from, to) in planes(g) {
            for x in over.convex()? {
                crate::work::tick(1 + sides.len());
                let x = clip(&x, n, n.dot(g.a).min(to), Tag::Inner);
                let x = where_above(&clip(&x, -n, -from, Tag::Inner), &over.plane, &plane, 0.0);
                let along = |x: &Poly, a: V2, b: V2| {
                    clip(
                        &clip(x, g.u, g.u.dot(b), Tag::Inner),
                        -g.u,
                        -g.u.dot(a),
                        Tag::Inner,
                    )
                };
                let mut pieces = vec![along(&x, g.a, g.b)];
                let zone = clip(
                    &clip(&x, k, k.dot(side.a), Tag::Inner),
                    -k,
                    -line(side),
                    Tag::Inner,
                );
                for (_, _, beside, lo, hi) in &sides {
                    let strip = clip(&clip(&zone, k, *hi, Tag::Inner), -k, -lo, Tag::Inner);
                    pieces.push(where_above(&strip, beside, &plane, 0.0));
                }
                for x in pieces.into_iter().filter(|x| area(x) > BESIDE_EPS_SQ) {
                    let part = Part {
                        wall: own,
                        segment,
                        slope,
                        plane,
                        plan: x.iter().map(|(q, _)| *q).collect(),
                        whole: None,
                        layer: 0,
                    };
                    found.push((part, x));
                }
            }
        }
    }
    // Outside the walls, what the roof does not have yet, and only what goes on
    // from the wall's plane side by side (MODEL-017, rule 2).
    let inside = Grounds::of(groups)?.inside;
    for p in parts.iter().filter(|p| p.wall == own) {
        for c in p.convex()? {
            found = less(found, &c);
        }
    }
    for c in &inside {
        found = less(found, c);
    }
    let mut joined: Vec<Poly> = Vec::new();
    for p in parts.iter().filter(|p| p.wall == own) {
        joined.extend(p.convex()?);
    }
    let mut new: Vec<Part> = Vec::new();
    while let Some(k) = (found.iter()).position(|(_, x)| {
        crate::work::tick(joined.len());
        joined.iter().any(|j| share_a_side(j, x))
    }) {
        let (part, x) = found.swap_remove(k);
        new.push(part);
        joined.push(x);
    }
    if new.is_empty() {
        return Ok(roof);
    }
    with_pieces(roof, parts, new)
}

/// The pieces of `found` without the convex `c`.
fn less(found: Vec<(Part, Poly)>, c: &Poly) -> Vec<(Part, Poly)> {
    crate::work::tick(found.len());
    (found.into_iter())
        .flat_map(|(part, x)| {
            let left = cut_out(&x, c)
                .into_iter()
                .filter(|x| area(x) > BESIDE_EPS_SQ);
            left.map(|x| (part.cut(&x), x)).collect::<Vec<_>>()
        })
        .collect()
}

/// The line `l` without what of it lies on one of `cuts`.
fn less_of(l: Line, cuts: &[Line]) -> Vec<Line> {
    crate::work::tick(cuts.len());
    cuts.iter().fold(vec![l], |rest, c| {
        (rest.into_iter())
            .flat_map(|r| match lying_on(&r, c) {
                Some(cut) => without_stretch(&r, cut),
                None => vec![r],
            })
            .collect()
    })
}

/// The sides of a piece as lines, counter-clockwise.
fn sides_of(p: &Part) -> Vec<Line> {
    let at = |q: V2| [q.x, q.y, p.plane.at(q)];
    let m = p.plan.len();
    (0..m)
        .map(|i| Line {
            kind: LineKind::VergeOblique,
            a: at(p.plan[i]),
            b: at(p.plan[(i + 1) % m]),
            walls: [Some(p.wall), None],
        })
        .collect()
}

/// `roof`, whose faces are `parts`, with the pieces `new` of one wall's plane
/// beneath it: they join that plane's faces, the lines between them go, and
/// their other sides are named (MODEL-010, MODEL-017).
fn with_pieces(mut roof: Roof, parts: Vec<Part>, new: Vec<Part>) -> Result<Roof, RoofError> {
    let own = new[0].wall;
    let before: Vec<Line> = (parts.iter().filter(|p| p.wall == own))
        .flat_map(sides_of)
        .collect();
    let all: Vec<Vec<Line>> = new.iter().map(sides_of).collect();
    let mut lines: Vec<Line> = Vec::new();
    for (i, (p, sides)) in new.iter().zip(&all).enumerate() {
        let others: Vec<Line> = (all.iter().enumerate().filter(|(j, _)| *j != i))
            .flat_map(|(_, s)| s.iter().cloned())
            .chain(before.iter().cloned())
            .collect();
        // A side two pieces share runs one way round the one and the other
        // way round the other. Of a piece thinner than `SEAM_EPS` the side
        // beyond lies on this one too, but runs along with it.
        let against = |l: &Line| -> Vec<Line> {
            let d = |l: &Line| V2::new(l.b[0] - l.a[0], l.b[1] - l.a[1]);
            crate::work::tick(others.len());
            (others.iter().filter(|o| d(o).dot(d(l)) < 0.0))
                .cloned()
                .collect()
        };
        for l in (sides.iter()).flat_map(|l| less_of(l.clone(), &against(l))) {
            lines.extend(
                cut_at(&l, &parts)
                    .into_iter()
                    .filter_map(|l| named(l, p, &parts)),
            );
        }
    }
    // What was the edge of the plane against the overhang is inside it now; a
    // pitch break stays, and so does the valley the overhang ends in on it.
    let within: Vec<Line> = all.concat();
    let old = std::mem::take(&mut roof.lines);
    roof.lines = (old.into_iter())
        .flat_map(|l| {
            let edge = !matches!(l.kind, LineKind::Valley | LineKind::Break);
            match edge && l.walls[0] == Some(own) {
                true => less_of(l, &within),
                false => vec![l],
            }
        })
        .collect();
    for l in lines {
        let there: Vec<Line> = (roof.lines.iter())
            .filter(|o| o.kind == l.kind)
            .cloned()
            .collect();
        roof.lines.extend(less_of(l, &there));
    }
    // Once each way round: a stretch may come before the one it goes on from.
    let mut joined = join_lines(std::mem::take(&mut roof.lines));
    joined.reverse();
    roof.lines = join_lines(joined);
    let twice: f64 = new.iter().map(|p| signed_area(&p.plan)).sum();
    let leant: f64 = roof.uprights.iter().map(|u| plan_area(&u.polygon)).sum();
    let mut parts = parts;
    parts.extend(new);
    roof.faces.clear();
    let cover = faces_of(&parts, &mut roof.faces);
    roof.under_overhangs += twice;
    check(roof, cover + leant)
}

/// The line `l` cut where the sides of `parts` cross it in plan.
fn cut_at(l: &Line, parts: &[Part]) -> Vec<Line> {
    let (a, b) = (V2::new(l.a[0], l.a[1]), V2::new(l.b[0], l.b[1]));
    let (d, len) = (b - a, (b - a).len());
    let mut at = vec![0.0, 1.0];
    for p in parts {
        let m = p.plan.len();
        crate::work::tick(m);
        for i in 0..m {
            let (s, t) = (d.cross(p.plan[i] - a), d.cross(p.plan[(i + 1) % m] - a));
            if (s < 0.0) != (t < 0.0) {
                let q = p.plan[i] + (p.plan[(i + 1) % m] - p.plan[i]) * (s / (s - t));
                at.push((d.dot(q - a) / (len * len)).clamp(0.0, 1.0));
            }
        }
    }
    at.sort_by(f64::total_cmp);
    at.dedup_by(|x, y| (*x - *y) * len <= POINT_EPS_X4);
    if let Some(last) = at.last_mut() {
        *last = 1.0;
    }
    at.windows(2).map(|w| stretch(l, w[0], w[1])).collect()
}

/// The side `l` of the piece `p`, no other piece of whose plane goes on from it,
/// named by what lies beside it (MODEL-010, MODEL-017).
fn named(mut l: Line, p: &Part, parts: &[Part]) -> Option<Line> {
    let (a, b) = (V2::new(l.a[0], l.a[1]), V2::new(l.b[0], l.b[1]));
    let u = (b - a).unit()?;
    let inward = u.left();
    let mid = (a + b) * 0.5;
    crate::work::tick(parts.len());
    let level_with = |o: &Part| {
        [a, b]
            .iter()
            .all(|&q| (o.plane.at(q) - p.plane.at(q)).abs() <= SEAM_EPS)
            && locate(&o.plan, mid) != Where::Outside
    };
    if let Some(o) = parts.iter().find(|o| o.wall != p.wall && level_with(o)) {
        l.kind = LineKind::Valley;
        l.walls = [Some(p.wall), Some(o.wall)];
    } else if flat(l.b[2] - l.a[2], (b - a).len()) {
        l.kind = match p.plane.g.dot(inward) > 0.0 {
            true => LineKind::Eave,
            false => LineKind::ShedTop,
        };
        return Some(l);
    } else {
        // A higher plane that lies across the side, not one that ends above it.
        let out = mid - inward * BESIDE_EPS;
        let across = |o: &&Part| {
            locate(&o.plan, out) == Where::Inside && o.plane.at(out) > p.plane.at(out) + SEAM_EPS
        };
        if let Some(o) = parts.iter().find(across) {
            l.kind = LineKind::WallValley;
            l.walls = [Some(p.wall), Some(o.wall)];
        } else {
            // Seen from outside its eave, the plane rising ahead.
            let square = p.plane.g.dot(inward).abs() <= PARALLEL_EPS.sqrt() * p.plane.g.len();
            l.kind = match (square, p.plane.g.dot(u) > 0.0) {
                (false, _) => LineKind::VergeOblique,
                (true, true) => LineKind::VergeRight,
                (true, false) => LineKind::VergeLeft,
            };
        }
    }
    if l.a[2] > l.b[2] {
        std::mem::swap(&mut l.a, &mut l.b);
    }
    Some(l)
}
