//! Which roofs the direct construction outside the walls builds
//! (MODEL-017).

use super::*;

/// Whether the roof is built from the definition (`MODEL-017`, scope of
/// the first switch): every wall an eave wall with length whose profile
/// rises, no priority, more than one eave height, no overhang near a wall
/// or a facing strip, and at every inside corner and joint in line one
/// pitch, with eaves apart by more than `DRAWN_EPS` or planes level over
/// the corner.
pub(in crate::roof) fn direct_scope(groups: &[Group]) -> bool {
    out_of_scope(groups).is_none()
}

/// Whether the eave band of an eave wall crosses the wall line of a gable
/// whose eave line reaches the band's eave line (`MODEL-017`, in front of a
/// gable: the band ends on the gable's wall line): at an inside corner the
/// wall beside it has a lower eave and runs out in front of the wall to a
/// gable with an overhang, in line with the wall and within its overhang
/// (a gable-fronted bay under a higher eave). Where the gable's eave line
/// lies inside the band the sweeps refuse such a roof; where it reaches the
/// band's eave line they carry the band on through the gable's Front, so
/// `roof()` answers these from the definition too (math review
/// own-core-57, MATH-001).
pub(in crate::roof) fn band_across_a_gable(groups: &[Group]) -> bool {
    let m = groups.len();
    let eave = |o: &Group| o.profile.first_knot().unwrap_or(f64::NAN);
    (0..m).any(|i| {
        let g = &groups[i];
        let v = g.overhang;
        if !g.eave_wall || v <= POINT_EPS {
            return false;
        }
        let f = Frame::of(g);
        // The side beside each end that runs out in front of the wall, and
        // the wall after it.
        let ends = [
            (
                (i + 1) % m,
                (i + 2) % m,
                f.n.dot(groups[(i + 1) % m].u) > PARALLEL_EPS,
            ),
            (
                (i + m - 1) % m,
                (i + m - 2) % m,
                f.n.dot(groups[(i + m - 1) % m].u) < -PARALLEL_EPS,
            ),
        ];
        ends.iter().any(|&(side, x, out)| {
            let (sg, x) = (&groups[side], &groups[x]);
            if !out || !sg.eave_wall || eave(sg) >= eave(g) - DRAWN_EPS {
                return false;
            }
            if planed(x) || x.overhang <= POINT_EPS || !same_direction(x.u, g.u) {
                return false;
            }
            let d = f.d(x.a);
            d < -POINT_EPS && d > -v + POINT_EPS && d - x.overhang <= -v + DRAWN_EPS
        })
    })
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
    let m = groups.len();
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
    let eave = |g: &Group| g.profile.first_knot().unwrap_or(f64::NAN);
    let mut es: Vec<f64> = groups.iter().filter(|g| planed(g)).map(eave).collect();
    es.sort_by(f64::total_cmp);
    if !es.windows(2).any(|w| w[1] - w[0] > DRAWN_EPS) {
        return Some("one eave height");
    }
    let top = |g: &Group| g.profile.delayed(g.overhang).map_or(f64::NAN, |d| d.1);
    for i in 0..m {
        let k = (i + 1) % m;
        let (a, b) = (&groups[i], &groups[k]);
        if !planed(a) || !planed(b) {
            // A gable between two eave walls round outside corners only.
            if !planed(a) && !planed(b) {
                return Some("two gables at a corner");
            }
            if !convex(a, b) {
                return Some("gable at an inside corner or in line");
            }
            if a.u.dot(b.u) < -1e-9 {
                return Some("outside corner sharper than a right angle");
            }
            continue;
        }
        if !convex(a, b)
            && (eave(a) - eave(b)).abs() <= DRAWN_EPS
            && (top(a) - top(b)).abs() > SURFACE_EPS
        {
            return Some("inside corner or joint with eaves level, planes apart");
        }
        // An outside corner sharper than a right angle: its Corner zone
        // meets the Fronts only in the wall corner, and the plan past the
        // first wall's end behind the second's wall line is no candidate's;
        // what roofs the eave outline's corner there is not decided yet.
        if convex(a, b) && a.u.dot(b.u) < -1e-9 {
            return Some("outside corner sharper than a right angle");
        }
        // An inside corner that is no right angle, with an overhang: each
        // strip, ending at its wall's end, reaches past the other's eave
        // line, where the roof of the eave outline ends; which of the two
        // holds is not decided yet.
        if !convex(a, b)
            && !same_direction(a.u, b.u)
            && a.u.dot(b.u).abs() > 1e-9
            && a.overhang.max(b.overhang) > POINT_EPS
        {
            return Some("inside corner that is no right angle");
        }
        // An inside corner or a joint in line whose pitches differ: whether
        // `MODEL-008` asks its question on the wall lines or on the eave
        // lines is not decided yet.
        if !convex(a, b) && !one_pitch(a, b) {
            return Some("inside corner or joint with pitches apart");
        }
    }
    closes_or_touches(groups).then_some("overhang closes or touches")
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
    let m = groups.len();
    let frames: Vec<Frame> = groups.iter().map(Frame::of).collect();
    let e = DRAWN_EPS;
    // A Front shrunk at its ends and its wall line, grown beyond its eave.
    let near = |i: usize| -> Option<Poly> {
        let (g, f) = (&groups[i], &frames[i]);
        (g.overhang > POINT_EPS && f.len > 2.0 * e)
            .then(|| f.rect(e, f.len - e, -g.overhang - e, -e))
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
            if j != i && crosses(&x, g.a, g.b) {
                return true;
            }
        }
        for j in 0..m {
            if j == i || frames[i].n.dot(frames[j].n) > -0.5 {
                continue;
            }
            let Some(y) = near(j) else { continue };
            if !common(&x, &y).is_empty() {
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
        let q = fo.s_at_most(&f.rect(f.len, f.len + big, -g.overhang - e, 0.0), 0.0);
        let q = fo.d_at_least(&q, -o.overhang - e);
        if q.is_empty() {
            continue;
        }
        for (j, w) in groups.iter().enumerate() {
            if j != i && j != k && crosses(&q, w.a, w.b) {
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
