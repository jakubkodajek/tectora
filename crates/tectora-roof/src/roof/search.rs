//! The search over the choices of walls that stand back: a whole roof per
//! choice, the first that passes its checks (MODEL-017).

use super::*;
use crate::predicates::{FIGURE_EPS, RIDGE_TURN, RIDGE_TURN_SLACK};
use std::collections::BTreeMap;

/// The roof from the definition of `MODEL-017` where it is in scope
/// (`outside::direct_scope`) or closes a recess over a lower roof, otherwise
/// `roof_from`.
pub(super) fn direct_from(walls: &[Wall], doubt: outside::Doubt) -> Result<Roof, RoofError> {
    let (groups, lead) = groups(walls)?;
    if !outside::direct_scope(&groups) && !outside::closes_over_a_lower_roof(&groups) {
        return roof_from(walls);
    }
    outside::roof_direct(&groups, &lead, doubt)
}

/// The roof of `MODEL-017`: in the scope of the definition what [`answer`]
/// takes of its roof and of `roof_from`'s, the latter only
/// [whole](outside::whole); out of it that of [`out_of_scope`], with every
/// wall [named](outside::named) whose overhang it leaves in part without roof.
pub(super) fn answered_from(walls: &[Wall]) -> Result<Roof, RoofError> {
    let (groups, lead) = groups(walls)?;
    let mut roof = if outside::direct_scope(&groups) {
        answered_whole(
            outside::roof_direct(&groups, &lead, outside::Doubt::Refuse),
            || roof_from(walls),
            |roof, why| outside::whole(&groups, &lead, roof, why),
        )?
    } else {
        outside::named(&groups, out_of_scope(&groups, &lead, &|| roof_from(walls))?)
    };
    sloping_ridges(&groups, &mut roof);
    Ok(roof)
}

/// What [`answer`] takes of the definition's roof `direct` and the `sweep`'s,
/// the latter as `whole` gives it, told why the definition has none. That is
/// asked after the answer: where it breaks off, that is no failure of the
/// sweep's, and the definition's refusal does not take the place of its name.
fn answered_whole(
    direct: Result<Roof, RoofError>,
    sweep: impl FnOnce() -> Result<Roof, RoofError>,
    whole: impl FnOnce(Roof, &RoofError) -> Result<Roof, RoofError>,
) -> Result<Roof, RoofError> {
    let why = direct.as_ref().err().cloned();
    let roof = answer(direct, sweep)?;
    match why {
        None => Ok(roof),
        Some(why) => whole(roof, &why),
    }
}

/// Names a convex line between two planes whose eave walls do not meet at a
/// corner a ridge also where it slopes, if it runs along both walls in plan,
/// within `RIDGE_TURN` (`MODEL-010`).
fn sloping_ridges(groups: &[Group], roof: &mut Roof) {
    let walls: Vec<&Group> = groups.iter().filter(|g| !g.point).collect();
    let label = |g: &Group| roof.lead.get(g.lead).copied().unwrap_or(g.lead);
    let mut corners: Vec<(usize, usize)> = Vec::new();
    let mut along = BTreeMap::new();
    for (k, g) in walls.iter().enumerate() {
        let (a, b) = (label(g), label(walls[(k + 1) % walls.len()]));
        corners.push((a.min(b), a.max(b)));
        along.entry(a).or_insert(g.u);
    }
    for l in &mut roof.lines {
        let (LineKind::Hip, [Some(a), Some(b)]) = (l.kind, l.walls) else {
            continue;
        };
        let d = V2::new(l.b[0] - l.a[0], l.b[1] - l.a[1]);
        let beside = |wall: usize| {
            let turn = |u: &V2| u.cross(d).abs() < (RIDGE_TURN - RIDGE_TURN_SLACK) * d.len();
            along.get(&wall).is_some_and(turn)
        };
        if beside(a) && beside(b) && !corners.contains(&(a.min(b), a.max(b))) {
            l.kind = LineKind::Ridge;
        }
    }
}

/// The roof of the walls in `groups`, which are out of the scope of the
/// definition. It decides where overhangs close a recess all the same: over
/// the lower roof between eaves apart, and as the walls with the recess filled
/// between level ones (`filled`). `sweeps` gives the sweeps' roof of the walls.
fn out_of_scope(
    groups: &[Group],
    lead: &[usize],
    sweeps: &dyn Fn() -> Result<Roof, RoofError>,
) -> Result<Roof, RoofError> {
    if let Some((full, lead)) = filled(groups, lead) {
        let swept = || roof_from_groups(full.clone(), &lead);
        if outside::closes_over_a_lower_roof(&full) {
            // Its refusal stands: the sweeps' roof of the drawn walls is not
            // the filled recess's, and nothing says it is right.
            return closed_over(&full, &lead, &swept);
        }
        let roof = if outside::direct_scope(&full) {
            answered_whole(
                outside::roof_direct(&full, &lead, outside::Doubt::Refuse),
                swept,
                |roof, why| outside::whole(&full, &lead, roof, why),
            )
        } else if outside::one_eave_height(&full) {
            swept()
        } else {
            swept().and_then(|r| agreed(&full, &lead, r))
        };
        return where_refused(roof, sweeps);
    }
    if outside::closes_over_a_lower_roof(groups) {
        return closed_over(groups, lead, sweeps);
    }
    sweeps()
}

/// `roof`, and where it is refused by name what `other` gives. A failure of
/// the calculation itself (`Internal`, `Unsound`, a budget used up, and by a
/// name the bound on pieces and pieces that are no one outline) is handed on:
/// no other roof stands in for it.
fn where_refused(
    roof: Result<Roof, RoofError>,
    other: impl FnOnce() -> Result<Roof, RoofError>,
) -> Result<Roof, RoofError> {
    match roof {
        Err(RoofError::NotCovered(Refusal::TooMany | Refusal::NotOutline)) => roof,
        Err(RoofError::NotCovered(_) | RoofError::Courtyard) => other(),
        _ => roof,
    }
}

/// The roof of walls whose overhangs close a recess over a lower roof: the
/// definition's, and where that refuses it the sweeps' if the definition gives
/// the same figures, otherwise the definition's refusal.
fn closed_over(
    groups: &[Group],
    lead: &[usize],
    sweeps: &dyn Fn() -> Result<Roof, RoofError>,
) -> Result<Roof, RoofError> {
    let direct = outside::roof_direct(groups, lead, outside::Doubt::Refuse);
    let refused = direct.clone();
    where_refused(direct, || {
        agreed_or(refused, sweeps(), |r| agreed(groups, lead, r))
    })
}

/// The `swept` roof where it `agrees`, otherwise `refused`; but sweeps that
/// broke off (a budget used up, a contradiction, a number not finite) are
/// named as they are.
fn agreed_or(
    refused: Result<Roof, RoofError>,
    swept: Result<Roof, RoofError>,
    agrees: impl FnOnce(Roof) -> Result<Roof, RoofError>,
) -> Result<Roof, RoofError> {
    match swept {
        Ok(roof) => agrees(roof).or(refused),
        Err(RoofError::Budget | RoofError::Internal(_) | RoofError::NotFinite) => swept,
        Err(_) => refused,
    }
}

/// The sweeps' `roof` where the definition's roof of the walls, built also
/// where it leaves something undecided, has its figures; otherwise refused.
fn agreed(groups: &[Group], lead: &[usize], roof: Roof) -> Result<Roof, RoofError> {
    let other = outside::roof_direct(groups, lead, outside::Doubt::Build)?;
    if same_figures(&roof, &other) {
        Ok(roof)
    } else {
        Err(RoofError::NotCovered(Refusal::Undecided))
    }
}

/// Whether two roofs have the same area and plan roofed twice, within
/// `AREA_EPS` of the area, and the same length of lines of every kind, within
/// `FIGURE_EPS`. At one pitch the area is the plan's whatever planes lie over
/// it, so it alone does not tell a recess roofed over from an open one.
fn same_figures(a: &Roof, b: &Roof) -> bool {
    crate::work::tick(a.lines.len() + b.lines.len());
    // How much longer the lines of each kind are together on `a`.
    let mut longer = BTreeMap::new();
    for (roof, sign) in [(a, 1.0), (b, -1.0)] {
        for l in &roof.lines {
            *longer.entry(l.kind).or_insert(0.0) += sign * l.length();
        }
    }
    let same = |x: f64, y: f64| (x - y).abs() <= AREA_EPS * a.area().max(1.0);
    same(a.area(), b.area())
        && same(a.under_overhangs, b.under_overhangs)
        && longer.values().all(|d: &f64| d.abs() <= FIGURE_EPS)
}

/// `roof_from`'s roof as [`answered_from`] gives it where it asks for it. A
/// roof that the definition decides stands against it as a decided one.
pub(super) fn swept_whole(walls: &[Wall]) -> Result<Roof, RoofError> {
    let roof = roof_from(walls)?;
    let (groups, lead) = groups(walls)?;
    match outside::direct_scope(&groups) {
        true => {
            let direct = outside::roof_direct(&groups, &lead, outside::Doubt::Refuse);
            let decided = RoofError::NotCovered(Refusal::LeftBare);
            outside::whole(&groups, &lead, roof, &direct.err().unwrap_or(decided))
        }
        false => Ok(outside::named(&groups, roof)),
    }
}

pub(super) fn roof_from(walls: &[Wall]) -> Result<Roof, RoofError> {
    let (groups, lead) = groups(walls)?;
    roof_from_groups(groups, &lead)
}

/// The sweeps' roof of the walls in `groups`.
fn roof_from_groups(mut groups: Vec<Group>, lead: &[usize]) -> Result<Roof, RoofError> {
    from_corners(&mut groups);
    meet_facing(&mut groups);
    // A plane with priority ends on an upright face in its line only on
    // a roof that then closes and passes its check; on any other roof
    // every plane goes on as one without priority does (MODEL-008).
    // A wall stands back with one in its line across a wing likewise
    // only on a roof that then comes out (MODEL-017).
    let attempt = |groups: &[Group]| {
        let backs = |reach: u8| {
            let mut g = groups.to_vec();
            stand_back(&mut g, reach);
            g.iter().map(|g| g.back).collect::<Vec<_>>()
        };
        // A wall stands back for the short wall beside it only where
        // that keeps the lower roof under the overhangs that the roof
        // without it has: each such wall is decided by itself, against
        // the roof on which no wall does (MODEL-017).
        let shorts: Vec<usize> = {
            let mut g = groups.to_vec();
            stand_back(&mut g, 2);
            (0..g.len()).filter(|&k| g[k].for_short).collect()
        };
        let only = |keep: &[usize]| {
            let mut g = groups.to_vec();
            for (k, w) in g.iter_mut().enumerate() {
                w.short_ok = keep.contains(&k);
            }
            g
        };
        // A roof that comes out: one that is refused, also for a roof
        // above a wall's own plane over its wall line, keeps no wall
        // standing back.
        let comes_out_as = |g: &[Group], passed: bool| {
            roof_without(g, lead, 2).and_then(|r| {
                match above_its_wall_line(g, &r, passed).is_empty() {
                    true => Ok(r),
                    false => Err(RoofError::NotCovered(Refusal::Above)),
                }
            })
        };
        // The roof as it comes out is found only where no choice of the
        // short walls below replaces it.
        let mut out = None;
        if !shorts.is_empty()
            && let Ok(none) = comes_out_as(&only(&[]), false)
        {
            let enough = |r: &Roof| {
                r.under_overhangs + AREA_EPS * none.under_overhangs.max(1.0) >= none.under_overhangs
            };
            // A choice is judged only by the defects it makes: a place
            // over a passed wall's line where the roof on which no wall
            // stands back is above that wall's plane already does not
            // refuse it.
            let known = above_its_wall_line(&only(&[]), &none, true);
            let comes_out = |g: &[Group]| {
                comes_out_as(g, false).and_then(|r| {
                    match above_its_wall_line(g, &r, true)
                        .iter()
                        .all(|w| known.contains(w))
                    {
                        true => Ok(r),
                        false => Err(RoofError::NotCovered(Refusal::Above)),
                    }
                })
            };
            // The short walls kept, each asked alone, with the roof the
            // last of them gave.
            let mut found: Option<Roof> = None;
            let mut kept: Vec<usize> = Vec::new();
            for &k in &shorts {
                if let Ok(r) = comes_out(&only(&[k]))
                    && enough(&r)
                {
                    kept.push(k);
                    found = Some(r);
                }
            }
            // With none kept the roof is `none` (it passes its own
            // check), with one it is the roof found for that one.
            out = Some(match (kept.len(), found) {
                (0, _) => Ok(none),
                (1, Some(r)) => Ok(r),
                _ => match comes_out(&only(&kept)) {
                    Ok(r) => Ok(r),
                    Err(_) => Ok(none),
                },
            });
        }
        let mut out = out.unwrap_or_else(|| roof_without(groups, lead, 2));
        for reach in [1, 0] {
            if out.is_ok() {
                break;
            }
            if backs(reach) != backs(reach + 1) {
                out = roof_without(groups, lead, reach);
            }
        }
        out
    };
    let out = match attempt(&groups) {
        Err(_) if groups.iter().any(|g| g.ends) => {
            for g in &mut groups {
                g.ends = false;
            }
            attempt(&groups)
        }
        other => other,
    };
    let roof = out?;
    if !above_its_wall_line(&groups, &roof, false).is_empty() {
        return Err(RoofError::NotCovered(Refusal::Above));
    }
    Ok(roof)
}

/// The roof of the groups, the walls whose eave the roof closes below
/// taken without their overhang (MODEL-017): such a wall stands on its
/// wall line and carries no plane, so there is nothing its overhang would
/// be the lower end of. That holds only where the roof without the
/// overhang is below the start of the wall's plane all along the wall, or
/// where the wall is the back of a recess the overhangs of its sides
/// close (MODEL-002); any other wall without a plane keeps the roof
/// refused by name.
pub(super) fn roof_without(groups: &[Group], lead: &[usize], reach: u8) -> Result<Roof, RoofError> {
    let m = groups.len();
    let mut now = groups.to_vec();
    let mut without: Vec<(usize, f64)> = Vec::new();
    // Sides of a recess taken as having no face in the sweep of their
    // height because the roof below the overhangs has none of theirs
    // (`roof_of`), and those of them for which that does not hold: their
    // face stays.
    let (mut tried, mut keep): (Vec<usize>, Vec<usize>) = (Vec::new(), Vec::new());
    'again: loop {
        let mut bare = Vec::new();
        let out = roof_of(now.clone(), lead, reach, &mut bare, &mut tried, &keep);
        if out.is_ok() || bare.is_empty() || without.len() + bare.len() > m {
            let mut roof = out?;
            let holds = |g: usize, start: f64| {
                let wall = roof.lead.get(now[g].lead);
                let carries = roof.faces.iter().any(|f| wall == Some(&f.wall));
                let closed = recess_closed(groups, g)
                    || highest_inside(&roof, &now[g]).is_some_and(|z| z < start - DRAWN_EPS);
                !carries && closed
            };
            let good: Vec<(usize, f64)> = without
                .iter()
                .copied()
                .filter(|&(g, s)| holds(g, s))
                .collect();
            for &(g, start) in &without {
                if holds(g, start) {
                    continue;
                }
                if tried.contains(&g) && !keep.contains(&g) {
                    keep.push(g);
                    now = groups.to_vec();
                    without.clear();
                    continue 'again;
                }
                // Taken without its overhang together with walls for which
                // that holds, it carries a plane: those stay without
                // theirs and it keeps its own.
                if !keep.contains(&g) && !good.is_empty() {
                    keep.push(g);
                    now = groups.to_vec();
                    without.clear();
                    for &(o, _) in &good {
                        let Some((profile, start, _)) = now[o].profile.delayed(now[o].overhang)
                        else {
                            return Err(RoofError::NotCovered(Refusal::Bare));
                        };
                        now[o].profile = profile;
                        now[o].overhang = 0.0;
                        without.push((o, start));
                    }
                    continue 'again;
                }
                return Err(RoofError::NotCovered(Refusal::Bare));
            }
            roof.without_overhang = without.iter().map(|(g, _)| now[*g].lead).collect();
            roof.without_overhang.sort_unstable();
            return Ok(roof);
        }
        for g in bare {
            // The same plane, from over the wall line.
            let Some((profile, start, _)) = now[g].profile.delayed(now[g].overhang) else {
                return Err(RoofError::NotCovered(Refusal::Bare));
            };
            now[g].profile = profile;
            now[g].overhang = 0.0;
            without.push((g, start));
        }
    }
}

/// Whether wall `g` is the back of a recess that the overhangs of its two
/// sides close in front of it (MODEL-002): inside corners at both its
/// ends, the walls beside it facing each other no further apart than
/// their overhangs together, and each at least as long as the eave line
/// of `g` moves before theirs meet: its overhang times their distance
/// over their overhangs together.
pub(super) fn recess_closed(groups: &[Group], g: usize) -> bool {
    let m = groups.len();
    let (w, p, q) = (&groups[g], &groups[(g + m - 1) % m], &groups[(g + 1) % m]);
    if w.point || p.point || q.point {
        return false;
    }
    let inside = p.u.cross(w.u) < -PARALLEL_EPS && w.u.cross(q.u) < -PARALLEL_EPS;
    let facing = (p.u + q.u).len() <= PARALLEL_EPS;
    let apart = p.u.left().dot(q.a - p.a).abs();
    let both = p.overhang + q.overhang;
    if !(inside && facing && apart <= both + POINT_EPS) || both <= POINT_EPS {
        return false;
    }
    let moves = w.overhang * (apart / both).min(1.0);
    let long = |o: &Group| (o.b - o.a).len() >= moves - POINT_EPS;
    long(p) && long(q)
}

/// The highest the roof comes just inside the wall `g`, along the wall.
/// `None` where no face lies there.
pub(super) fn highest_inside(roof: &Roof, g: &Group) -> Option<f64> {
    let length = (g.b - g.a).len();
    let n = g.u.left();
    // A line a little inside the wall line, so that a face that ends on
    // the wall line is crossed and not touched.
    let c = n.dot(g.a) + 1e-4;
    let mut top: Option<f64> = None;
    for f in &roof.faces {
        let k = f.polygon.len();
        let mut cuts: Vec<(f64, f64)> = Vec::new();
        for i in 0..k {
            let (a, b) = (f.polygon[i], f.polygon[(i + 1) % k]);
            let (da, db) = (
                n.dot(V2::new(a[0], a[1])) - c,
                n.dot(V2::new(b[0], b[1])) - c,
            );
            if (da < 0.0) == (db < 0.0) {
                continue;
            }
            let s = da / (da - db);
            let at = V2::new(a[0] + (b[0] - a[0]) * s, a[1] + (b[1] - a[1]) * s);
            cuts.push((g.u.dot(at - g.a), a[2] + (b[2] - a[2]) * s));
        }
        cuts.sort_by(|a, b| a.0.total_cmp(&b.0));
        for pair in cuts.chunks_exact(2) {
            let ((t0, z0), (t1, z1)) = (pair[0], pair[1]);
            let (from, to) = (t0.max(0.0), t1.min(length));
            if to - from <= POINT_EPS {
                continue;
            }
            let z = |t: f64| z0 + (z1 - z0) * (t - t0) / (t1 - t0);
            top = Some(top.unwrap_or(f64::MIN).max(z(from)).max(z(to)));
        }
    }
    top
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The comparison of the sweep's roof with the definition's breaks off: its
    /// own failure is the answer, not the refusal by which the sweep was asked
    /// (`MODEL-017`, scope). A roof the definition decides is not compared.
    #[test]
    fn a_comparison_that_breaks_off_keeps_its_own_name() {
        let refused = || Err(RoofError::NotCovered(Refusal::NotCarried));
        let swept = || Ok(Roof::default());
        for why in [
            RoofError::Internal("text"),
            RoofError::Budget,
            RoofError::NotFinite,
            RoofError::NotCovered(Refusal::TooMany),
            RoofError::NotCovered(Refusal::LayerMissing),
        ] {
            let got = answered_whole(refused(), swept, |_, _| Err(why.clone()));
            assert_eq!(got, Err(why));
        }
        let broken = || Err(RoofError::Internal("the sweep's"));
        assert_eq!(answered_whole(refused(), broken, |r, _| Ok(r)), refused());
        let got = answered_whole(swept(), broken, |_, _| panic!("the roof is decided"));
        assert_eq!(got, swept());
    }

    /// Another roof stands in only for one refused by name: a failure of the
    /// calculation itself is the answer (`MODEL-014`, `MODEL-017`).
    #[test]
    fn no_roof_stands_in_for_a_calculation_that_failed() {
        let named = || RoofError::NotCovered(Refusal::LeftBare);
        for why in [named(), RoofError::Courtyard] {
            let got = where_refused(Err(why.clone()), || Ok(Roof::default()));
            assert_eq!(got, Ok(Roof::default()), "{why:?}");
            let got = where_refused(Err(why), || Err(named()));
            assert_eq!(got, Err(named()));
        }
        let (cover, outline) = (1.0, 2.0);
        for why in [
            RoofError::NotCovered(Refusal::TooMany),
            RoofError::NotCovered(Refusal::NotOutline),
            RoofError::Internal("text"),
            RoofError::Unsound { cover, outline },
            RoofError::WallsUnsound { cover, outline },
            RoofError::Budget,
            RoofError::NotFinite,
            RoofError::Open,
            RoofError::NoPlanes,
            RoofError::Input("text"),
        ] {
            let got = where_refused(Err(why.clone()), || panic!("another roof is asked"));
            assert_eq!(got, Err(why));
        }
    }

    /// The definition refuses the roof by name and the sweeps are asked beside
    /// it: their roof is given only where it agrees, and where they broke off
    /// that is said, not the refusal (`MODEL-017`).
    #[test]
    fn sweeps_that_broke_off_are_named_beside_a_refusal() {
        let refused = || Err(RoofError::NotCovered(Refusal::LeftBare));
        assert_eq!(
            agreed_or(refused(), Ok(Roof::default()), Ok),
            Ok(Roof::default())
        );
        let differs = |_| Err(RoofError::NotCovered(Refusal::Undecided));
        assert_eq!(
            agreed_or(refused(), Ok(Roof::default()), differs),
            refused()
        );
        for why in [
            RoofError::Budget,
            RoofError::Internal("text"),
            RoofError::NotFinite,
        ] {
            let got = agreed_or(refused(), Err(why.clone()), |_| panic!("no roof to ask"));
            assert_eq!(got, Err(why));
        }
        let (cover, outline) = (1.0, 2.0);
        for why in [
            RoofError::NotCovered(Refusal::Bare),
            RoofError::Unsound { cover, outline },
            RoofError::Open,
        ] {
            let got = agreed_or(refused(), Err(why), |_| panic!("no roof to ask"));
            assert_eq!(got, refused());
        }
    }

    /// The lines of every kind count, also of a kind only one of the two
    /// roofs has, and the walk over them is metered.
    #[test]
    fn two_roofs_have_the_same_figures_by_every_kind_of_line() {
        let line = |kind, x: f64| Line {
            kind,
            a: [0.0; 3],
            b: [x, 0.0, 0.0],
            walls: [None; 2],
        };
        let of = |lines: Vec<Line>| Roof {
            lines,
            ..Roof::default()
        };
        let whole = of(vec![line(LineKind::Eave, 3.0), line(LineKind::Hip, 1.0)]);
        let parted = of(vec![
            line(LineKind::Hip, 1.0),
            line(LineKind::Eave, 1.0),
            line(LineKind::Eave, 2.0),
        ]);
        assert!(same_figures(&whole, &parted) && same_figures(&parted, &whole));
        let renamed = of(vec![line(LineKind::Eave, 3.0), line(LineKind::Ridge, 1.0)]);
        assert!(!same_figures(&whole, &renamed) && !same_figures(&renamed, &whole));
        let more = of(vec![
            line(LineKind::Eave, 3.0),
            line(LineKind::Hip, 1.0),
            line(LineKind::ShedTop, 1.0),
        ]);
        assert!(!same_figures(&whole, &more) && !same_figures(&more, &whole));
        thread_local! {
            static STEPS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
        }
        let count = |n| STEPS.with(|s| s.set(s.get() + n));
        crate::work::metered(count, || same_figures(&whole, &parted));
        assert_eq!(STEPS.with(std::cell::Cell::get), 5);
    }
}
