//! The search over the choices of walls that stand back: a whole roof per
//! choice, the first that passes its checks (MODEL-017).

use super::*;
use crate::predicates::{CM_SHIFT, FIGURE_EPS, RIDGE_TURN, RIDGE_TURN_SLACK};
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

/// The `swept` roof where it `agrees`, otherwise `refused`; but sweeps or a
/// comparison that broke off (a budget used up, a contradiction, a number not
/// finite) are named as they are.
fn agreed_or(
    refused: Result<Roof, RoofError>,
    swept: Result<Roof, RoofError>,
    agrees: impl FnOnce(Roof) -> Result<Roof, RoofError>,
) -> Result<Roof, RoofError> {
    match swept.and_then(agrees) {
        Err(why @ (RoofError::Budget | RoofError::Internal(_) | RoofError::NotFinite)) => Err(why),
        Err(_) => refused,
        roof => roof,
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
                out = roof_without(groups, lead, reach).and_then(|roof| {
                    let (all, now) = (backs(2), backs(reach));
                    let given_up = |k: usize| all[k] && !now[k];
                    match (0..groups.len()).any(|k| given_up(k) && run_through(groups, &roof, k)) {
                        true => Err(RoofError::NotCovered(Refusal::Through)),
                        false => Ok(roof),
                    }
                });
            }
        }
        out
    };
    let built = |groups: &mut Vec<Group>| match attempt(groups) {
        Err(_) if groups.iter().any(|g| g.ends) => {
            for g in groups.iter_mut() {
                g.ends = false;
            }
            attempt(groups)
        }
        other => other,
    };
    let mut out = built(&mut groups);
    // The sides of a recess they close stand back for nothing at its back, so
    // the roof is the eave outline's: a plane of a lower eave that goes on in
    // it over the wall of a higher one beside the same recess ends on that
    // wall's upright face instead, and a roof in which one still runs in
    // through a wall is refused (MODEL-002, MODEL-008).
    let closed = (0..groups.len()).any(|g| closed_without_an_eave(&groups, g));
    let mut walls: Option<Vec<Roof>> = None;
    while closed && let Ok(roof) = &out {
        let mut through = runs_in(&groups, roof);
        if through.is_empty() {
            break;
        }
        // The roof of the walls alone, their sides of closed recesses kept, of
        // those between level sides and of all: what either has comes from
        // inside. Where neither is built nothing shows what comes in.
        let walls = walls.get_or_insert_with(|| {
            [closed_without_an_eave, recess_closed]
                .iter()
                .filter_map(|shut| roof_without(&alone(&groups, *shut), lead, 2).ok())
                .collect()
        });
        through.retain(|r| !walls.is_empty() && walls.iter().all(|w| r.comes_in(&groups, w)));
        if through.is_empty() {
            break;
        }
        if through.iter().any(|r| !r.beside || groups[r.wall].holds) {
            return Err(RoofError::NotCovered(Refusal::Through));
        }
        for r in through {
            groups[r.wall].holds = true;
        }
        out = built(&mut groups);
    }
    let roof = match closed {
        true => under_the_mouths(&groups, out?)?,
        false => out?,
    };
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

/// Whether a lower roof runs in through the wall `k` where it still stands
/// upright (MODEL-004, MODEL-008).
fn run_through(groups: &[Group], roof: &Roof, k: usize) -> bool {
    !lower_through(groups, roof, k).is_empty()
}

/// Where a face from an eave lower by more than `DRAWN_EPS` lies on both sides
/// of the line of wall `k`, over a stretch longer than that, below the start of
/// the wall's plane there: the face's wall and the ends of each stretch, their
/// places along the wall and the heights just inside. The planes of the walls round its outside
/// corners may: they meet its own in a hip.
fn lower_through(groups: &[Group], roof: &Roof, k: usize) -> Vec<(usize, [(f64, f64); 2])> {
    let (m, g) = (groups.len(), &groups[k]);
    let label = |g: &Group| roof.lead.get(g.lead).copied().unwrap_or(g.lead);
    let eave = |g: &Group| g.profile.first_knot().filter(|_| g.eave_wall);
    let lower = |f: &Face| {
        let own = groups.iter().find(|o| label(o) == f.wall).and_then(eave);
        own.zip(eave(g))
            .is_some_and(|(z, own)| crate::predicates::lower(z, own))
    };
    let round = |f: &Face| {
        let (p, q) = (&groups[(k + m - 1) % m], &groups[(k + 1) % m]);
        p.u.cross(g.u) > PARALLEL_EPS && label(p) == f.wall
            || g.u.cross(q.u) > PARALLEL_EPS && label(q) == f.wall
    };
    let Some((_, top, _)) = g.profile.delayed(g.overhang) else {
        return Vec::new();
    };
    let (first, last) = upright_stretch(groups, k);
    crate::work::tick(m * roof.faces.len());
    let mut found = Vec::new();
    for f in roof.faces.iter().filter(|f| lower(f) && !round(f)) {
        let outside = beside_line(f, g, -BESIDE_EPS);
        for [(t0, z0), (t1, z1)] in beside_line(f, g, BESIDE_EPS) {
            let z = |t: f64| z0 + (z1 - z0) * (t - t0) / (t1 - t0);
            for b in &outside {
                let (from, to) = (t0.max(b[0].0).max(first), t1.min(b[1].0).min(last));
                if to - from > DRAWN_EPS && z((from + to) / 2.0) < top - DRAWN_EPS {
                    found.push((f.wall, [(from, z(from)), (to, z(to))]));
                }
            }
        }
    }
    found
}

/// The stretch of wall `k`, along it from its start, that stands under the roof:
/// a recess its overhangs close is roofed over, so its back and what of its
/// sides lies within the mouth are no walls to the roof (MODEL-002).
fn upright_stretch(groups: &[Group], k: usize) -> (f64, f64) {
    let m = groups.len();
    let len = |k: usize| (groups[k % m].b - groups[k % m].a).len();
    let shut = |g: usize| closed_without_an_eave(groups, g % m);
    // How deep the recess with its back at `g` is, to the end of the shorter side.
    let deep = |g: usize| len(g + 1).min(len(g + m - 1));
    let (mut from, mut to) = (0.0, len(k));
    if shut(k) {
        to = from;
    }
    if shut(k + 1) {
        to -= deep(k + 1);
    }
    if shut(k + m - 1) {
        from += deep(k + m - 1);
    }
    (from, to)
}

/// Where a lower roof runs in through the line of a wall that stands higher.
struct RunIn {
    wall: usize,
    /// The ends of the stretch, along the wall and the heights just inside.
    ends: [(f64, f64); 2],
    /// The wall and the plane are beside one closed recess.
    beside: bool,
}

impl RunIn {
    /// Whether the plane comes in through the wall: the roof `alone` of the
    /// walls has another surface just inside, over a stretch longer than
    /// `DRAWN_EPS`. A plane the walls' roof has there goes out over the wall
    /// instead, which is not decided (MODEL-017).
    fn comes_in(&self, groups: &[Group], alone: &Roof) -> bool {
        crate::work::tick(alone.faces.len());
        let [(from, z0), (to, z1)] = self.ends;
        let z = |t: f64| z0 + (z1 - z0) * (t - from) / (to - from);
        let same = |[(s, a), (t, b)]: &[(f64, f64); 2]| {
            (a - z(*s)).abs() <= SEAM_EPS && (b - z(*t)).abs() <= SEAM_EPS
        };
        let covered: f64 = (alone.faces.iter())
            .flat_map(|f| beside_line(f, &groups[self.wall], BESIDE_EPS))
            .filter(same)
            .map(|[(s, _), (t, _)]| (t.min(to) - s.max(from)).max(0.0))
            .sum();
        to - from - covered > DRAWN_EPS
    }
}

/// The walls beside the recess with its back at `g`: its two sides, and beyond
/// its mouth on either hand the wall that begins there with those that go on in
/// its line.
fn beside_recess(groups: &[Group], g: usize) -> Vec<usize> {
    let m = groups.len();
    let in_line = |a: &Group, b: &Group| {
        same_direction(a.u, b.u) && a.u.left().dot(b.a - a.a).abs() <= POINT_EPS
    };
    let mut found = vec![(g + 1) % m, (g + m - 1) % m];
    for step in [1, m - 1] {
        let first = &groups[(g + 2 * step) % m];
        let on = (2..m - 1).map(|n| (g + n * step) % m);
        found.extend(on.take_while(|&o| in_line(first, &groups[o])));
    }
    crate::work::tick(found.len());
    found
}

/// How much of the stretch `(from, to)` of the wall `g` has the roof line in
/// front of it at which the plane of `wall` ends the wall's `own`.
fn caught(g: &Group, own: usize, wall: usize, roof: &Roof, (from, to): (f64, f64)) -> f64 {
    let between = |l: &&Line| l.walls.contains(&Some(own)) && l.walls.contains(&Some(wall));
    let at = |p: [f64; 3]| V2::new(p[0], p[1]) - g.a;
    crate::work::tick(roof.lines.len());
    (roof.lines.iter())
        .filter(between)
        .map(|l| (at(l.a), at(l.b)))
        .filter(|(a, b)| g.u.left().dot(*a).min(g.u.left().dot(*b)) < -DRAWN_EPS)
        .map(|(a, b)| (g.u.dot(a), g.u.dot(b)))
        .map(|(a, b)| (a.max(b).min(to) - a.min(b).max(from)).max(0.0))
        .sum()
}

/// The stretches over which a lower roof lies on both sides of a wall's line
/// ([`lower_through`]) and runs in through the wall. Beside the closed recess
/// that parts the two walls that is every one. Elsewhere none where the
/// wall's own plane has come up in front of the wall and the lower one has
/// caught up with it there: the lower goes on over it and the wall's ends
/// (MODEL-008). And nowhere one no longer than a centimetre that lies under
/// the overhang of the wall round an inside corner: the lower roof is drawn to
/// the end of that overhang.
fn runs_in(groups: &[Group], roof: &Roof) -> Vec<RunIn> {
    let m = groups.len();
    let label = |g: &Group| roof.lead.get(g.lead).copied().unwrap_or(g.lead);
    let beside: Vec<Vec<usize>> = (0..m)
        .filter(|&g| closed_without_an_eave(groups, g))
        .map(|g| beside_recess(groups, g))
        .collect();
    let mut found = Vec::new();
    for (k, g) in groups.iter().enumerate() {
        let sliver = |inside: bool, o: &Group| match inside && o.overhang <= CM_SHIFT + POINT_EPS {
            true => o.overhang,
            false => 0.0,
        };
        let (p, q) = (&groups[(k + m - 1) % m], &groups[(k + 1) % m]);
        let first = sliver(p.u.cross(g.u) < -PARALLEL_EPS, p);
        let last = (g.b - g.a).len() - sliver(g.u.cross(q.u) < -PARALLEL_EPS, q);
        for (wall, ends) in lower_through(groups, roof, k) {
            let [(from, _), (to, _)] = ends;
            let beside = beside
                .iter()
                .any(|b| b.contains(&k) && b.iter().any(|&o| label(&groups[o]) == wall && o != k));
            if to.min(last) - from.max(first) <= DRAWN_EPS
                || !beside && to - from - caught(g, label(g), wall, roof, (from, to)) <= DRAWN_EPS
            {
                continue;
            }
            found.push(RunIn {
                wall: k,
                ends,
                beside,
            });
        }
    }
    found
}
/// The walls without their overhangs, each upright on its wall line to where
/// its plane is over it, but for the sides of the recesses that are `shut`: their
/// roof is the walls' roof with those recesses closed (MODEL-002, MODEL-017).
fn alone(groups: &[Group], shut: fn(&[Group], usize) -> bool) -> Vec<Group> {
    let m = groups.len();
    let closes = |k: usize| [k + 1, k + m - 1].iter().any(|g| shut(groups, g % m));
    let mut out = groups.to_vec();
    for (k, g) in out.iter_mut().enumerate().filter(|(k, _)| !closes(*k)) {
        crate::work::tick(1);
        if let Some((profile, _, _)) = groups[k].profile.delayed(g.overhang) {
            g.profile = profile;
        }
        g.overhang = 0.0;
    }
    out
}

/// Where the face lies over the line `off` inside the wall line of `g`: the
/// ends of each stretch, their places along the wall and their heights.
fn beside_line(f: &Face, g: &Group, off: f64) -> Vec<[(f64, f64); 2]> {
    let n = g.u.left();
    let c = n.dot(g.a) + off;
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
    cuts.chunks_exact(2).map(|c| [c[0], c[1]]).collect()
}

/// The highest the roof comes just inside the wall `g`, along the wall.
/// `None` where no face lies there.
pub(super) fn highest_inside(roof: &Roof, g: &Group) -> Option<f64> {
    let length = (g.b - g.a).len();
    let mut top: Option<f64> = None;
    for f in &roof.faces {
        // A line a little inside the wall line, so that a face that ends on
        // the wall line is crossed and not touched.
        for [(t0, z0), (t1, z1)] in beside_line(f, g, BESIDE_EPS) {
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

    /// MODEL-017, scope: a plate with a bump whose wall tops are `1e-9·i` apart
    /// fails, as it is, the self-check of the sweeps' roof, and that of the roof of
    /// the walls without their overhangs, from which the definition starts (its
    /// outline is the walls' plan, `8 * 6 + 3 * 0.25 = 48.75`). No roof is given:
    /// the answer is the failure of the walls' roof. `groups` puts such tops on one
    /// height (MODEL-008), and the roof is built.
    #[test]
    fn a_walls_roof_that_fails_its_self_check_is_the_answer() {
        let p = [
            (0.0, 0.0),
            (8.0, 0.0),
            (8.0, 6.0),
            (7.0, 6.0),
            (7.0, 6.25),
            (4.0, 6.25),
            (4.0, 6.0),
            (0.0, 6.0),
        ];
        let o = [1.0, 0.0, 2.0, 1.0, 0.75, 0.75, 0.0, 2.25];
        let walls: Vec<Wall> = (0..8)
            .map(|i| {
                let (a, b) = (p[i], p[(i + 1) % 8]);
                let z = 6.0 - o[i] + 1e-9 * i as f64;
                Wall {
                    a: V2::new(a.0, a.1),
                    b: V2::new(b.0, b.1),
                    overhang: o[i],
                    profile: Profile::new(vec![Knot { z, slope: 1.0 }]).expect("a profile"),
                    yields: false,
                    direction: None,
                    eave_wall: true,
                }
            })
            .collect();
        let (g, lead) = grouped(&walls).expect("groups");
        let sweep = roof_from_groups(g.clone(), &lead);
        assert!(
            matches!(sweep, Err(RoofError::Unsound { .. })),
            "the sweep gives {sweep:?}"
        );
        let direct = outside::roof_direct(&g, &lead, outside::Doubt::Refuse);
        assert!(
            matches!(
                direct,
                Err(RoofError::WallsUnsound { cover, outline })
                    if (outline - 48.75).abs() < 1e-6 && cover < outline
            ),
            "the definition gives {direct:?}"
        );
        let answered = answer(direct.clone(), || sweep.clone());
        assert_eq!(format!("{answered:?}"), format!("{direct:?}"));
        let roof = answered_from(&walls).expect("the tops on one height");
        assert!((roof.area() - 110.308658).abs() < 1e-5, "{}", roof.area());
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
            assert_eq!(got, Err(why.clone()));
            // So is the comparison where it broke off itself.
            let got = agreed_or(refused(), Ok(Roof::default()), |_| Err(why.clone()));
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
