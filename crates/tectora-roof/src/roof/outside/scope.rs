//! Which roofs the direct construction outside the walls builds
//! (MODEL-017).

use super::*;
use std::collections::HashSet;

/// Whether the roof is built from the definition (`MODEL-017`,
/// scope): every wall an eave wall with length whose profile
/// rises, no priority, more than one eave height, no overhang near a wall
/// or a facing strip, and at every inside corner and joint in line one
/// pitch, with eaves apart by more than `DRAWN_EPS` or planes level over
/// the corner.
pub(in crate::roof) fn direct_scope(groups: &[Group]) -> bool {
    out_of_scope(groups).is_none()
}

/// Reasons of [`out_of_scope`] at an inside corner or a joint in line.
const PLANES_APART: &str = "inside corner or joint with eaves level, planes apart";
const PITCHES_APART: &str = "inside corner or joint with pitches apart";

/// Whether a roof is out of [`direct_scope`] only for the eaves or the pitches
/// at inside corners or joints in line. The rules outside the walls still say
/// there which roofs lie over each other.
pub(super) fn apart_inside(groups: &[Group]) -> bool {
    let m = groups.len();
    let mut corners = (0..m).filter_map(|i| corner_out_of_scope(&groups[i], &groups[(i + 1) % m]));
    wall_out_of_scope(groups).is_none()
        && walls_out_of_scope(groups).is_some()
        && corners.all(|why| matches!(why, PLANES_APART | PITCHES_APART))
}

/// Whether a wall carries a plane outside the walls: an eave wall, or a
/// gable with a half-hip, whose eave is the half-hip's height on its eave
/// line (`MODEL-007`, `MODEL-017`).
pub(super) fn planed(g: &Group) -> bool {
    g.eave_wall || !g.profile.knots().is_empty()
}

/// Why a roof is out of [`direct_scope`]: the first condition it fails,
/// `None` for a roof in scope.
pub(in crate::roof) fn out_of_scope(groups: &[Group]) -> Option<&'static str> {
    walls_out_of_scope(groups)
        .or_else(|| closes_or_touches(groups).then_some("overhang closes or touches"))
}

/// Whether a roof is out of [`direct_scope`] only because overhangs close
/// recesses between walls whose eaves are apart (`MODEL-017`, a recess
/// closed over a lower roof): the definition is asked for it before the
/// sweeps.
pub(in crate::roof) fn closes_over_a_lower_roof(groups: &[Group]) -> bool {
    if walls_out_of_scope(groups).is_some() {
        return false;
    }
    let met = |reach: f64| {
        let mut pairs = HashSet::new();
        any_met(groups, reach, |i, j| {
            crate::work::tick(1);
            pairs.insert((i, j));
            false
        });
        pairs
    };
    let (near, past) = (met(DRAWN_EPS), met(-DRAWN_EPS));
    near.iter().any(|p| !beside(groups, p.0, p.1))
        && near
            .iter()
            .all(|p| beside(groups, p.0, p.1) || past.contains(p) && eaves_apart(groups, p.0, p.1))
}

/// Whether walls `i` and `j` stand in one line: an overhang that goes on round
/// a corner of the one comes to the other's strip from the side and closes
/// nothing.
fn beside(groups: &[Group], i: usize, j: usize) -> bool {
    let (a, b) = (&groups[i], &groups[j]);
    same_direction(a.u, b.u) && a.u.left().dot(b.a - a.a).abs() <= POINT_EPS
}

/// Whether every wall that carries a plane has its eave at one height, within
/// `DRAWN_EPS` from each to the next: the roof is that of the eave outline
/// (`MODEL-003`), which the sweeps build.
pub(in crate::roof) fn one_eave_height(groups: &[Group]) -> bool {
    let eave = |g: &Group| g.profile.first_knot().unwrap_or(f64::NAN);
    let mut es: Vec<f64> = groups.iter().filter(|g| planed(g)).map(eave).collect();
    es.sort_by(f64::total_cmp);
    !es.windows(2).any(|w| w[1] - w[0] > DRAWN_EPS)
}

/// Whether no eave of wall `i` is within `DRAWN_EPS` of one of wall `j`; a
/// gable's eaves are those of the planes that pass over it (`MODEL-017`).
fn eaves_apart(groups: &[Group], i: usize, j: usize) -> bool {
    let m = groups.len();
    let eaves = |g: usize| {
        let round = [(g + m - 1) % m, g, (g + 1) % m];
        round
            .into_iter()
            .filter(move |&k| (k == g) == groups[g].eave_wall)
            .filter_map(|k| groups[k].profile.first_knot())
    };
    eaves(i).all(|a| eaves(j).all(|b| (a - b).abs() > DRAWN_EPS))
}

/// As [`out_of_scope`], for the walls by themselves and at their corners.
fn walls_out_of_scope(groups: &[Group]) -> Option<&'static str> {
    let m = groups.len();
    wall_out_of_scope(groups)
        .or_else(|| (0..m).find_map(|i| corner_out_of_scope(&groups[i], &groups[(i + 1) % m])))
}

/// As [`out_of_scope`], for each wall by itself and the eave heights.
fn wall_out_of_scope(groups: &[Group]) -> Option<&'static str> {
    for g in groups {
        if g.point {
            return Some("wall without length");
        }
        if g.yields {
            return Some("wall yields");
        }
        if !planed(g) {
            // A gable carries no plane: what roofs its Front are the
            // planes the walls' roof carries on its wall line. A half-hip
            // is an eave wall whose eave is the half-hip's height.
            continue;
        }
        if g.profile.knots().is_empty()
            || g.profile
                .knots()
                .iter()
                .any(|k| k.slope.is_nan() || k.slope <= 0.0)
        {
            return Some("profile does not rise");
        }
        if g.profile.delayed(g.overhang).is_none() {
            return Some("overhang not on the profile");
        }
    }
    if one_eave_height(groups) {
        return Some("one eave height");
    }
    None
}

/// As [`out_of_scope`], for the corner or the joint of wall `a` and the next
/// one, `b`; the same from either side.
fn corner_out_of_scope(a: &Group, b: &Group) -> Option<&'static str> {
    let eave = |g: &Group| g.profile.first_knot().unwrap_or(f64::NAN);
    let top = |g: &Group| g.profile.delayed(g.overhang).map_or(f64::NAN, |d| d.1);
    if !a.eave_wall || !b.eave_wall {
        // A gable between two eave walls round outside corners; with a
        // half-hip, an eave wall with the half-hip's height for its
        // eave, also at an inside corner.
        if !a.eave_wall && !b.eave_wall {
            return Some("two gables at a corner");
        }
        if !convex(a, b) {
            if same_direction(a.u, b.u) || !planed(a) || !planed(b) {
                return Some("gable at an inside corner or in line");
            }
            if (eave(a) - eave(b)).abs() <= DRAWN_EPS {
                return Some("half-hip at an inside corner with its height at the eave");
            }
            if a.u.dot(b.u).abs() > SQUARE_EPS {
                return Some("inside corner that is no right angle");
            }
            return None;
        }
        if a.u.dot(b.u) < -SQUARE_EPS {
            return Some("outside corner sharper than a right angle");
        }
        return None;
    }
    if !convex(a, b)
        && (eave(a) - eave(b)).abs() <= DRAWN_EPS
        && (top(a) - top(b)).abs() > SURFACE_EPS
    {
        return Some(PLANES_APART);
    }
    // An outside corner sharper than a right angle: its Corner zone
    // meets the Fronts only in the wall corner, and the plan past the
    // first wall's end behind the second's wall line is no candidate's;
    // what roofs the eave outline's corner there is not decided yet.
    if convex(a, b) && a.u.dot(b.u) < -SQUARE_EPS {
        return Some("outside corner sharper than a right angle");
    }
    // An inside corner that is no right angle, with an overhang: each
    // strip, ending at its wall's end, reaches past the other's eave
    // line, where the roof of the eave outline ends; which of the two
    // holds is not decided yet.
    if !convex(a, b)
        && !same_direction(a.u, b.u)
        && a.u.dot(b.u).abs() > SQUARE_EPS
        && a.overhang.max(b.overhang) > POINT_EPS
    {
        return Some("inside corner that is no right angle");
    }
    // An inside corner or a joint in line whose pitches differ: whether
    // `MODEL-008` asks its question on the wall lines or on the eave
    // lines is not decided yet.
    if !convex(a, b) && !one_pitch(a, b) {
        return Some(PITCHES_APART);
    }
    None
}

/// Whether two walls' profiles have the same pitches at the same heights
/// above their eaves.
pub(super) fn one_pitch(a: &Group, b: &Group) -> bool {
    let (ka, kb) = (a.profile.knots(), b.profile.knots());
    let (ea, eb) = (ka[0].z, kb[0].z);
    ka.len() == kb.len()
        && ka.iter().zip(kb).all(|(p, q)| {
            (p.slope - q.slope).abs() <= 1e-9 * p.slope.abs().max(1.0)
                && ((p.z - ea) - (q.z - eb)).abs() <= SURFACE_EPS
        })
}

/// Whether an overhang comes within `DRAWN_EPS` of a wall other than its
/// own, or of the strip of a wall facing it (`MODEL-002`'s closure and
/// every touch), asked of Fronts and Corner zones.
pub(super) fn closes_or_touches(groups: &[Group]) -> bool {
    any_met(groups, DRAWN_EPS, |_, _| true)
}

/// Whether `met` holds for a wall whose overhang, its Front or a Corner zone
/// `reach` longer than drawn, comes to a wall other than its own or to the
/// strip of a wall facing it, and that wall.
fn any_met(groups: &[Group], reach: f64, mut met: impl FnMut(usize, usize) -> bool) -> bool {
    let m = groups.len();
    let frames: Vec<Frame> = groups.iter().map(Frame::of).collect();
    let e = DRAWN_EPS;
    // A Front shrunk at its ends and its wall line, grown beyond its eave.
    let near = |i: usize| -> Option<Poly> {
        let (g, f) = (&groups[i], &frames[i]);
        (g.overhang > POINT_EPS.max(e - reach) && f.len > 2.0 * e)
            .then(|| f.rect(e, f.len - e, -g.overhang - reach, -e))
    };
    let crosses = |x: &Poly, a: V2, b: V2| -> bool {
        let pts: Vec<V2> = x.iter().map(|(q, _)| *q).collect();
        if !matches!(locate(&pts, a), Where::Outside) || !matches!(locate(&pts, b), Where::Outside)
        {
            return true;
        }
        let n = pts.len();
        (0..n).any(|k| {
            let (p, q) = (pts[k], pts[(k + 1) % n]);
            segments_cross(p, q, a, b)
        })
    };
    for i in 0..m {
        crate::work::tick(m);
        let Some(x) = near(i) else { continue };
        for (j, g) in groups.iter().enumerate() {
            if j != i && crosses(&x, g.a, g.b) && met(i, j) {
                return true;
            }
        }
        for j in 0..m {
            if j == i || frames[i].n.dot(frames[j].n) > -0.5 {
                continue;
            }
            let Some(y) = near(j) else { continue };
            if !common(&x, &y).is_empty() && met(i, j) {
                return true;
            }
        }
    }
    // Corner zones near a wall that is neither of their two.
    for i in 0..m {
        let k = (i + 1) % m;
        let (g, o) = (&groups[i], &groups[k]);
        if !convex(g, o) || g.overhang <= POINT_EPS || o.overhang <= POINT_EPS {
            continue;
        }
        let (f, fo) = (&frames[i], &frames[k]);
        let big = 2.0 * (g.overhang + o.overhang) + 1.0;
        let q = fo.s_at_most(&f.rect(f.len, f.len + big, -g.overhang - reach, 0.0), 0.0);
        let q = fo.d_at_least(&q, -o.overhang - reach);
        if q.is_empty() {
            continue;
        }
        for (j, w) in groups.iter().enumerate() {
            if j != i && j != k && crosses(&q, w.a, w.b) && (met(i, j) || met(k, j)) {
                return true;
            }
        }
    }
    false
}

pub(super) fn segments_cross(p: V2, q: V2, a: V2, b: V2) -> bool {
    let o = |x: V2, y: V2, z: V2| (y - x).cross(z - x);
    let (d1, d2, d3, d4) = (o(a, b, p), o(a, b, q), o(p, q, a), o(p, q, b));
    ((d1 > POINT_EPS && d2 < -POINT_EPS) || (d1 < -POINT_EPS && d2 > POINT_EPS))
        && ((d3 > POINT_EPS && d4 < -POINT_EPS) || (d3 < -POINT_EPS && d4 > POINT_EPS))
}
