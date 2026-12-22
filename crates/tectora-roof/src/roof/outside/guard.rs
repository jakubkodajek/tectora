//! What a roof the sweeps build must have where the eave bands of a house
//! go on over a bay (`MODEL-017`).

use super::*;

/// Whether `r` leaves the eave bands of a house out over a bay
/// (`MODEL-017`, the bay without its bands): the plane of an eave wall with
/// an overhang ends on the wall's own line past its end, in front of a bay
/// (the walls run out in front of the wall there and come back to a wall of
/// the same plane in its line), though its band goes on in front of it over
/// the bay's roof. Asked of the roof alone: a side of a face of the wall's
/// plane on the wall line, longer than `DRAWN_EPS`, with the plan in front
/// of it inside the walls and no face of that plane there.
pub(super) fn bay_without_bands(groups: &[Group], r: &Roof) -> bool {
    let m = groups.len();
    let frames: Vec<Frame> = groups.iter().map(Frame::of).collect();
    // Whether past the end of wall `i` on the side of `step` a bay stands.
    let bay = |i: usize, step: usize| {
        let (g, f) = (&groups[i], &frames[i]);
        let beside = (i + step) % m;
        let mut k = beside;
        while k != i {
            crate::work::tick(1);
            let o = &groups[k];
            if same_direction(o.u, g.u) && f.d(o.a).abs() <= POINT_EPS_X16 {
                return k != beside && one_in_space(g, o);
            }
            if f.d(o.a).max(f.d(o.b)) > POINT_EPS_X16 {
                return false;
            }
            k = (k + step) % m;
        }
        false
    };
    let bays: Vec<(usize, [bool; 2])> = (0..m)
        .filter(|&i| planed(&groups[i]) && groups[i].overhang > POINT_EPS)
        .map(|i| (i, [bay(i, m - 1), bay(i, 1)]))
        .filter(|(_, ends)| ends[0] || ends[1])
        .collect();
    if bays.is_empty() {
        return false;
    }
    let walls: Vec<V2> = groups.iter().map(|g| g.a).collect();
    let faces: Vec<(Vec<V2>, Plane)> = r
        .faces
        .iter()
        .filter_map(|f| {
            let plan = f.polygon.iter().map(|p| V2::new(p[0], p[1])).collect();
            Plane::of(&f.polygon).map(|pl| (plan, pl))
        })
        .collect();
    bays.iter().any(|&(i, ends)| {
        let f = &frames[i];
        let planes: Vec<Plane> = bands(&groups[i], f).iter().map(|b| b.plane).collect();
        // The ends of the walls on the wall's line cut a side there.
        let on_line: Vec<f64> = groups
            .iter()
            .flat_map(|o| [o.a, o.b])
            .filter(|&c| f.d(c).abs() <= POINT_EPS_X16)
            .map(|c| f.s(c))
            .collect();
        let bare = |s: f64, pl: &Plane| {
            let front = f.at(s, -BESIDE_EPS_X4);
            crate::work::tick(m + faces.len());
            matches!(locate(&walls, front), Where::Inside)
                && !faces.iter().any(|(y, py)| {
                    one_as_drawn(pl, py) && matches!(locate(y, front), Where::Inside)
                })
        };
        faces
            .iter()
            .filter(|(_, pl)| planes.iter().any(|p| one_as_drawn(p, pl)))
            .any(|(plan, pl)| {
                let n = plan.len();
                crate::work::tick(n);
                (0..n).any(|k| {
                    let (p, q) = (plan[k], plan[(k + 1) % n]);
                    if f.d(p).abs() > POINT_EPS_X16 || f.d(q).abs() > POINT_EPS_X16 {
                        return false;
                    }
                    let (lo, hi) = (f.s(p).min(f.s(q)), f.s(p).max(f.s(q)));
                    let mut cuts: Vec<f64> = on_line.iter().map(|s| s.clamp(lo, hi)).collect();
                    cuts.extend([lo, hi]);
                    cuts.sort_by(f64::total_cmp);
                    cuts.windows(2).any(|c| {
                        let s = (c[0] + c[1]) * 0.5;
                        c[1] - c[0] > DRAWN_EPS
                            && ((s < 0.0 && ends[0]) || (s > f.len && ends[1]))
                            && bare(s, pl)
                    })
                })
            })
    })
}
