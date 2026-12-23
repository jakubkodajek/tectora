//! The recesses that the overhangs of their sides close, filled
//! (MODEL-002, MODEL-017).

use super::*;

/// The walls with every recess filled that its two sides, with level eaves,
/// close in front of its back; `None` where there is none. The eave outline
/// is the same with and without such a recess, so the roof is (MODEL-002):
/// its walls carry no plane, and nothing lower runs in at its back. A wall
/// filled in keeps its own label in `lead`, which no face has.
pub(super) fn filled(groups: &[Group], lead: &[usize]) -> Option<(Vec<Group>, Vec<usize>)> {
    let (mut now, mut lead) = (groups.to_vec(), lead.to_vec());
    let mut some = false;
    while let Some((next, one)) = (0..now.len()).find_map(|g| fill(&now, g)) {
        if let Some((from, to)) = one {
            for l in lead.iter_mut().filter(|l| **l == from) {
                *l = to;
            }
        }
        (now, some) = (next, true);
    }
    some.then_some((now, lead))
}

/// The walls with the recess at whose back wall `g` stands filled to its
/// mouth, and where that makes the two walls beside the mouth one, the
/// label of the second and the one it now has. The mouth is square to the
/// sides at the end of the shorter: the wall beyond that end goes on to the
/// other side. `None` where `g` is no such back or no such wall stands
/// there.
#[allow(clippy::type_complexity)]
fn fill(groups: &[Group], g: usize) -> Option<(Vec<Group>, Option<(usize, usize)>)> {
    let m = groups.len();
    if m < 6 || !closed_by_level_sides(groups, g) {
        return None;
    }
    let at = |k: usize| (g + k) % m;
    let (p, q, before, after) = (at(m - 1), at(1), at(m - 2), at(2));
    let len = |k: usize| (groups[k].b - groups[k].a).len();
    let back = &groups[g];
    let along = |k: usize| same_direction(groups[k].u, back.u);
    let mut out = groups.to_vec();
    let (gone, one) = if (len(p) - len(q)).abs() <= POINT_EPS {
        // A notch: the wall it is in goes on across it.
        let (x, y) = (&groups[before], &groups[after]);
        if !(along(before) && along(after) && one_wall(x, y)) {
            return None;
        }
        out[before].b = y.b;
        out[before].lead = x.lead.min(y.lead);
        let from = x.lead.max(y.lead);
        (vec![p, g, q, after], Some((from, out[before].lead)))
    } else if (len(p) - len(q)).abs() <= DRAWN_EPS {
        return None;
    } else if len(q) < len(p) {
        if !along(after) {
            return None;
        }
        let corner = groups[p].b - groups[p].u * len(q);
        out[after].a = corner;
        out[p].b = corner;
        (vec![g, q], None)
    } else {
        if !along(before) {
            return None;
        }
        let corner = groups[q].a + groups[q].u * len(p);
        out[before].b = corner;
        out[q].a = corner;
        (vec![p, g], None)
    };
    let mut k = 0;
    out.retain(|_| {
        k += 1;
        !gone.contains(&(k - 1))
    });
    Some((out, one))
}

/// Whether two walls in one line are one wall as drawn.
fn one_wall(x: &Group, y: &Group) -> bool {
    x.u.left().dot(y.a - x.a).abs() <= POINT_EPS
        && (x.overhang - y.overhang).abs() <= POINT_EPS
        && x.profile == y.profile
        && x.yields == y.yields
        && x.eave_wall == y.eave_wall
}

/// Whether wall `g` is the back of a recess that its two sides, with eaves
/// within `DRAWN_EPS` of each other, close in front of it: it has no eave
/// and no plane (MODEL-002).
fn closed_by_level_sides(groups: &[Group], g: usize) -> bool {
    let m = groups.len();
    let eave = |k: usize| {
        let o = &groups[k % m];
        o.profile.first_knot().filter(|_| o.eave_wall)
    };
    let level = |a: f64, b: f64| (a - b).abs() <= DRAWN_EPS;
    recess_closed(groups, g)
        && matches!((eave(g + m - 1), eave(g + 1)), (Some(a), Some(b)) if level(a, b))
}
