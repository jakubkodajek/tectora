//! The roof of the groups in layers: the roof of one choice, the planes
//! beside each other and each layer of overhangs.

use super::*;

/// The strips of the eave walls with an overhang in the roof of each
/// layer: (face label of the wall's plane, its strip, the walls that pass
/// it).
type OwnStrips = Vec<Vec<(usize, Band, Vec<usize>)>>;

/// Whether a wall leans outward.
fn leans(g: &Group) -> bool {
    g.profile.knots().iter().any(|k| k.slope < 0.0)
}

/// The eave height of the layer a wall that stands back belongs to.
fn height(levels: &[f64], g: &Group) -> Option<usize> {
    levels
        .iter()
        .position(|l| g.back && (g.level - l).abs() <= LEVEL_EPS)
}

pub(super) fn roof_of(
    mut groups: Vec<Group>,
    lead: &[usize],
    reach: u8,
    bare: &mut Vec<usize>,
    tried: &mut Vec<usize>,
    keep: &[usize],
) -> Result<Roof, RoofError> {
    let lead = lead.to_vec();
    stand_back(&mut groups, reach);
    let m = groups.len();
    // A wall that leans outward and a lower roof under an overhang are
    // not put together yet (MODEL-023).
    // Whether a wall stands back is asked of the walls without their
    // lean: one that leans back out past its wall line would not be
    // seen to stand back at all.
    leans_under(&groups, reach)?;
    // The roof with every wall on its eave line.
    let top = swept(&groups, &lead, &vec![false; m])?;
    if !groups.iter().any(|g| g.back) {
        let mut roof = top;
        without_seams(&mut roof);
        return Ok(roof);
    }
    // The roof below the overhangs (MODEL-017): every wall a lower eave
    // runs into stands on its wall line until its plane is over it.
    let stands: Vec<bool> = groups.iter().map(|g| g.back).collect();
    let sideless = without_planes(&groups, &top);
    let below = swept_without(&groups, &lead, &stands, &sideless)?;
    let eaves = ending_at_gables(&groups, &below, &vec![false; m]);
    let top = match &eaves {
        Some(groups) => swept(groups, &lead, &vec![false; m])?,
        None => top,
    };
    let mut parts = Vec::with_capacity(below.faces.len());
    for f in &below.faces {
        parts.extend(Part::of(f, 0)?);
    }
    let mut lines: Vec<(usize, Line)> = below.lines.iter().map(|l| (0, l.clone())).collect();
    let mut events = top.events + below.events;
    // The overhangs, eave height by eave height from the lowest.
    let mut levels: Vec<f64> = groups.iter().filter(|g| g.back).map(|g| g.level).collect();
    levels.sort_by(f64::total_cmp);
    levels.dedup_by(|a, b| (*a - *b).abs() <= LEVEL_EPS);
    // The sweep of each height: its walls and the lower ones on their
    // eave lines, the higher ones on their wall lines.
    let mut sweeps: Vec<Option<Roof>> = Vec::with_capacity(levels.len());
    for &level in &levels {
        let higher: Vec<bool> = groups
            .iter()
            .map(|g| g.back && g.level > level + LEVEL_EPS)
            .collect();
        sweeps.push(if higher.iter().any(|h| *h) {
            let ending = ending_at_gables(&groups, &below, &higher);
            let own = swept(ending.as_ref().unwrap_or(&groups), &lead, &higher)?;
            events += own.events;
            Some(own)
        } else {
            None
        });
    }
    let overs: Vec<&Roof> = (0..levels.len())
        .map(|k| sweeps[k].as_ref().unwrap_or(&top))
        .collect();
    let own_strips = own_strips_of(&groups, &below, &overs);
    let strips = strips_of(&groups, &levels, &overs);
    let grounds = Grounds::of(&groups)?;
    let c = Layers {
        groups: &groups,
        levels: &levels,
        overs: &overs,
        strips: &strips,
        own_strips: &own_strips,
        below: &below,
        keep,
        grounds: &grounds,
    };
    let mut came_in = CameIn::new();
    for k in 0..levels.len() {
        overhang_layer(&c, k, bare, tried, &mut came_in, &mut parts, &mut lines)?;
    }
    let mut roof = Roof {
        outline: top.outline.clone(),
        lead: below.lead.clone(),
        uprights: below.uprights.clone(),
        events,
        ..Roof::default()
    };
    let leaning = groups.iter().any(leans);
    let (under, over_leaning) = together(&parts, &roof.outline, leaning)?;
    roof.under_overhangs = under;
    let kept = kept_lines(&parts, &lines);
    roof.lines = join_lines(kept);
    let cover = faces_of(&parts, &mut roof.faces);
    without_seams(&mut roof);
    // The faces that lean take their plan off again in the check: they
    // must be the ones the planes lie over each other at.
    let leant: f64 = roof.uprights.iter().map(|u| plan_area(&u.polygon)).sum();
    if (leant + over_leaning).abs() > AREA_EPS * cover.abs().max(1.0) {
        return Err(RoofError::NotCovered(Refusal::LeansUnder));
    }
    check(roof, cover + leant)
}

/// The profile `of` a plane to where it has come `ahead`, upright from there on.
/// `None` where it never comes that far.
fn upright_from(of: &Profile, ahead: f64) -> Option<Profile> {
    let (_, z, _) = of.delayed(ahead)?;
    let mut knots: Vec<Knot> = (of.knots().iter().copied().filter(|k| k.z < z)).collect();
    knots.push(Knot { z, slope: 0.0 });
    Profile::new(knots)
}

/// The walls for the sweep on the eave lines (the walls of `stands` on their
/// wall lines) where a lower roof in front of a gable that stands back ends at it:
/// between two walls of one gable, each plane that rises towards it and comes to
/// its eave line, but not to its wall in the roof `below` the overhangs, is upright
/// from there on as the gable is. It runs under the verge, and the planes over the
/// gable go on to its eave line (MODEL-017). A half-hip is an eave wall there and
/// none of this. `None` where there is no such plane.
fn ending_at_gables(groups: &[Group], below: &Roof, stands: &[bool]) -> Option<Vec<Group>> {
    let m = groups.len();
    let mut out: Option<Vec<Group>> = None;
    let gable = |k: usize| {
        let g = &groups[k];
        !g.eave_wall && g.profile.first_knot().is_none() && !g.point && g.back && !stands[k]
    };
    for (k, g) in groups.iter().enumerate().filter(|(k, _)| gable(*k)) {
        let n = g.u.left();
        let from_wall = |p: V2| n.dot(p - g.a);
        // The walls from this one of the gable to the next, all in front of it.
        let in_front = |i: &usize| {
            crate::work::tick(1);
            let o = &groups[*i];
            from_wall(o.a).max(from_wall(o.b)) <= POINT_EPS
                && !(same_direction(o.u, g.u) && from_wall(o.a).abs() <= POINT_EPS)
        };
        let round = (1..m).map(|d| (k + d) % m);
        let wing: Vec<usize> = round.take_while(in_front).collect();
        let next = (k + wing.len() + 1) % m;
        let one = next != k
            && gable(next)
            && same_direction(groups[next].u, g.u)
            && from_wall(groups[next].a).abs() <= POINT_EPS
            && (line(&groups[next]) - line(g)).abs() <= POINT_EPS;
        for i in wing.into_iter().filter(|_| one) {
            let o = &groups[i];
            let plane = below.lead.get(o.lead);
            let goes_in = || {
                let own = below.faces.iter().filter(|f| plane == Some(&f.wall));
                own.flat_map(|f| &f.polygon)
                    .any(|p| from_wall(V2::new(p[0], p[1])) > POINT_EPS)
            };
            let ahead = line(g) - line(o);
            let low = |z: f64| lower(z, g.level.min(groups[next].level));
            if o.eave_wall
                && !o.point
                && same_direction(o.u, g.u)
                && ahead > POINT_EPS
                && o.profile.first_knot().is_some_and(low)
                && !goes_in()
                && let Some(profile) = upright_from(&o.profile, ahead)
            {
                out.get_or_insert_with(|| groups.to_vec())[i].profile = profile;
            }
        }
    }
    out
}

/// An eave wall that stands back, with the walls in its direction whose
/// eave lines it reaches out to or past and the lower walls that run in
/// under its overhang (MODEL-017).
pub(super) struct Beside {
    /// The wall's plane, as the sweep of the height at hand names it.
    pub(super) own: usize,
    /// Its direction.
    pub(super) u: V2,
    /// Eave walls in its direction whose eave lines are not in front of
    /// its own, as that sweep names them.
    pub(super) parallel: Vec<usize>,
    /// The walls beside it at an inside corner with a lower eave, as the
    /// sweep below the overhangs names them.
    pub(super) lower: Vec<usize>,
    /// The heights of its profile's knots: segment `s` of its plane lies
    /// between knot `s - 1` and knot `s` (MODEL-006).
    pub(super) knots: Vec<f64>,
    /// Its own strip, between its wall line and its eave line along the
    /// wall.
    pub(super) band: Band,
}

/// For every eave wall that stands back with its eave at or below
/// `level`: the eave walls in its direction whose eave lines are not in
/// front of its own, and the walls with a lower eave that meet it at an
/// inside corner (MODEL-017). A wall with a lower eave counts too: the
/// overhangs of a higher eave take the strip of their walls all along,
/// so a plane beside the wall can also come in there, above the height
/// of the wall's own eave.
pub(super) fn beside_planes(
    groups: &[Group],
    level: f64,
    over: &Roof,
    below: &Roof,
) -> Vec<Beside> {
    let m = groups.len();
    let eave_of = |g: &Group| g.profile.first_knot().filter(|_| g.eave_wall);
    let mut out = Vec::new();
    for (w, g) in groups.iter().enumerate() {
        if !(g.back && g.eave_wall && !g.point && g.level <= level + LEVEL_EPS) {
            continue;
        }
        let Some(own) = over.lead.get(g.lead).copied() else {
            continue;
        };
        // Only walls the overhang can reach beside it: along the outline
        // from the wall, those in its line, and past the sides that turn
        // away from it (not back against it) the first wall in its
        // direction again. A wall in that direction further on stands
        // elsewhere: its plane is not beside this overhang.
        let in_line =
            |o: &Group| same_direction(o.u, g.u) && g.u.left().dot(o.a - g.a).abs() <= POINT_EPS;
        let mut near: Vec<usize> = Vec::new();
        for d in [1, m - 1] {
            let mut j = (w + d) % m;
            while j != w && (groups[j].point || in_line(&groups[j])) {
                crate::work::tick(1);
                near.push(j);
                j = (j + d) % m;
            }
            // A side that turns back against the wall's direction is the
            // far side of another notch: the overhang does not reach on.
            while j != w
                && (groups[j].point
                    || !same_direction(groups[j].u, g.u) && groups[j].u.dot(g.u) > -POINT_EPS)
            {
                crate::work::tick(1);
                j = (j + d) % m;
            }
            if j != w && same_direction(groups[j].u, g.u) {
                near.push(j);
            }
        }
        let parallel: Vec<usize> = near
            .iter()
            .map(|&j| (j, &groups[j]))
            .filter(|&(j, o)| {
                j != w
                    && !o.point
                    && same_direction(o.u, g.u)
                    && eave_of(o).is_some()
                    // Its eave line is not in front of the wall's: the
                    // wall's overhang reaches out to or past it.
                    && line(g) <= line(o) + POINT_EPS
            })
            .filter_map(|(_, o)| over.lead.get(o.lead).copied())
            .filter(|&l| l != own)
            .collect();
        // The walls beside it, past walls without length and walls
        // without an overhang in its wall line, at an inside corner and
        // with an eave lower than its own.
        let bare = |o: &Group| {
            o.overhang <= POINT_EPS
                && same_direction(o.u, g.u)
                && g.u.left().dot(o.a - g.a).abs() <= POINT_EPS
        };
        let mut lower = Vec::new();
        for d in [1, m - 1] {
            let mut j = (w + d) % m;
            while j != w && (groups[j].point || bare(&groups[j])) {
                j = (j + d) % m;
            }
            let o = &groups[j];
            let turn = if d == 1 {
                g.u.cross(o.u)
            } else {
                o.u.cross(g.u)
            };
            if j != w
                && turn < -PARALLEL_EPS
                && eave_of(o).is_some_and(|z| crate::predicates::lower(z, g.level))
                && let Some(&l) = below.lead.get(o.lead)
            {
                lower.push(l);
            }
        }
        if !parallel.is_empty() && !lower.is_empty() {
            out.push(Beside {
                own,
                u: g.u,
                parallel,
                lower,
                knots: g.profile.knots().iter().map(|k| k.z).collect(),
                band: {
                    let n = g.u.left();
                    let t = n.left();
                    let (ta, tb) = (t.dot(g.a), t.dot(g.b));
                    Band {
                        n,
                        lo: line(g),
                        hi: n.dot(g.a),
                        from: ta.min(tb),
                        to: ta.max(tb),
                    }
                },
            });
        }
    }
    out
}

pub(super) fn line(g: &Group) -> f64 {
    g.u.left().dot(g.a) - g.overhang
}

/// One sweep of the roof and what its edges are.
pub(super) struct Layer {
    pub(super) out: Sweep,
    pub(super) owner: Vec<Option<usize>>,
    /// Segments of a wall's profile below the first one of its edge.
    pub(super) shift: Vec<usize>,
    /// The plan area the sweep covers.
    pub(super) area: f64,
}

/// Sweeps the roof from `outline`. The walls of `stands` stay on their
/// wall lines until their planes are over them (MODEL-017).
pub(super) fn layer(
    groups: &[Group],
    plane: &[usize],
    loops: &[Outline],
    stands: &[bool],
) -> Result<Layer, RoofError> {
    let mut shift = vec![0; groups.len()];
    let mut edges = edges_of(groups, stands, &mut shift)?;
    let mut owner: Vec<Option<usize>> = groups.iter().map(|g| Some(g.lead)).collect();
    let starts = starts_of(groups, plane, loops, &mut edges, &mut owner, &mut shift);
    let z_start = starts
        .iter()
        .flatten()
        .filter_map(|n| edges[n.e].profile.first_knot())
        .min_by(f64::total_cmp)
        .ok_or(RoofError::NoPlanes)?;
    // A wall shorter than the overhang of an eave beside it that is no
    // higher than its own has no side in the outline: that overhang
    // passes its end. It comes into the front where the corner of the
    // planes beside it reaches its line (MODEL-017). Only that wall
    // waits: one that has no side for another reason, or beside another
    // wall without a side, is none of this rule's.
    let m = groups.len();
    let nodes = &starts[0];
    // The walls with a side in the eave outline, where this sweep has
    // walls on their wall lines.
    let eaves = if stands.iter().any(|s| *s) {
        Some(eave_outline(groups, &vec![false; m])?)
    } else {
        None
    };
    let c = Waits {
        groups,
        plane,
        loops,
        stands,
        edges: &edges,
        nodes,
        eaves: &eaves,
    };
    let mut waiting = Vec::new();
    // The waiting edges the roof is none without.
    let mut must = Vec::new();
    for g in 0..m {
        let (h, k) = ((g + m - 1) % m, (g + 1) % m);
        if m < 3 || c.present(g) {
            continue;
        }
        if !c.present(h) || !c.present(k) {
            run_waits(&c, g, &mut waiting, &mut must);
            continue;
        }
        short_wait(&c, g, h, k, &mut waiting, &mut must);
    }
    let area = loops
        .iter()
        .map(|l| signed_area(&l.iter().map(|(p, _)| *p).collect::<Vec<_>>()))
        .sum();
    let out = sweep_with(edges, starts, waiting, z_start, None, InLine::TakeOver)?;
    if out.asleep.iter().any(|e| must.contains(e)) {
        // The wall never came into the roof: the roof would be one
        // without it.
        return Err(RoofError::NotCovered(Refusal::Bare));
    }
    Ok(Layer {
        out,
        owner,
        shift,
        area,
    })
}

/// The sweep's edges: the planes on their eave lines (the walls of
/// `stands` on their wall lines, the segments below their edge counted in
/// `shift`).
fn edges_of(
    groups: &[Group],
    stands: &[bool],
    shift: &mut [usize],
) -> Result<Vec<EdgeIn>, RoofError> {
    let mut edges = Vec::with_capacity(groups.len());
    for (i, g) in groups.iter().enumerate() {
        let (mut c, mut profile) = (line(g), g.profile.clone());
        if stands[i] {
            c += g.overhang;
            // A gable stands there for good.
            if g.profile.first_knot().is_some() {
                let (delayed, _, below) = g
                    .profile
                    .delayed(g.overhang)
                    .ok_or(RoofError::Internal("a wall stands back without a plane"))?;
                profile = delayed;
                shift[i] = below;
            }
        }
        edges.push(EdgeIn {
            u: g.u,
            c,
            profile,
            yields: g.yields,
            ends: g.ends,
            point: g.point,
            // Every eave wall of `stands` stands on its wall line, also
            // one that does not stand back: the walls' roof has them all
            // there (MODEL-017).
            stands: (g.back || (g.eave_wall && (stands[i] || g.overhang <= POINT_EPS)))
                && g.profile.first_knot().is_some(),
            over: if stands[i] { 0.0 } else { g.overhang },
            came: 0.0,
            holds: g.holds,
        });
    }
    if stands.iter().all(|s| *s) {
        come_in(groups, &mut edges);
    }
    Ok(edges)
}

/// The slope with which each plane of the walls' roof comes in to its wall
/// line, and one height for the planes of walls side by side in line that are at
/// one height there: they are level on that line, and one of them ends on it
/// (MODEL-008).
fn come_in(groups: &[Group], edges: &mut [EdgeIn]) {
    let n = groups.len();
    for (g, e) in groups.iter().zip(edges.iter_mut()) {
        if let (Some(z), true) = (e.profile.first_knot(), g.overhang > POINT_EPS) {
            e.came = g.profile.slope_before(z);
        }
    }
    let height = |e: &EdgeIn| e.profile.first_knot();
    let goes_on = |i: usize| {
        let (a, b) = (&edges[i], &edges[(i + 1) % n]);
        height(a).is_some()
            && height(b).is_some()
            && same_direction(a.u, b.u)
            && (a.c - b.c).abs() <= POINT_EPS
    };
    let goes_on: Vec<bool> = (0..n).map(goes_on).collect();
    // No wall line goes round the building: each run ends somewhere.
    let Some(last) = goes_on.iter().position(|on| !on) else {
        return;
    };
    let mut run: Vec<(usize, f64)> = Vec::new();
    for i in (last + 1..=last + n).map(|i| i % n) {
        run.extend(height(&edges[i]).map(|z| (i, z)));
        if goes_on[i] {
            continue;
        }
        let run = std::mem::take(&mut run);
        let heights: Vec<f64> = run.iter().map(|x| x.1).collect();
        for ((k, was), z) in run.into_iter().zip(on_one_height(&heights)) {
            if z == was {
                continue;
            }
            let mut knots = edges[k].profile.knots().to_vec();
            knots[0].z = z;
            if let Some(p) = Profile::new(knots) {
                edges[k].profile = p;
            }
        }
    }
}

/// Of each of the heights `of` the lowest of its group: from the lowest up, each
/// group is what is within `SURFACE_EPS` of its lowest. Taken pair by pair small
/// steps would add up, and the wall drawn first would decide.
pub(super) fn on_one_height(of: &[f64]) -> Vec<f64> {
    let mut order: Vec<usize> = (0..of.len()).collect();
    order.sort_by(|&a, &b| of[a].total_cmp(&of[b]));
    let mut out = of.to_vec();
    let mut lowest = f64::NEG_INFINITY;
    for i in order {
        if of[i] - lowest > SURFACE_EPS {
            lowest = of[i];
        }
        out[i] = lowest;
    }
    out
}

/// The nodes of each loop of the outline, the steps of the outline added
/// to `edges` as upright faces and a wall whose side is a point in the
/// outline as an edge of its own.
fn starts_of(
    groups: &[Group],
    plane: &[usize],
    loops: &[Outline],
    edges: &mut Vec<EdgeIn>,
    owner: &mut Vec<Option<usize>>,
    shift: &mut Vec<usize>,
) -> Vec<Vec<Node>> {
    let mut starts: Vec<Vec<Node>> = Vec::with_capacity(loops.len());
    for outline in loops {
        let n = outline.len();
        let mut nodes = Vec::new();
        for k in 0..n {
            let (p, side) = outline[k];
            let q = outline[(k + 1) % n].0;
            let e = match side {
                // A wall whose side is a point in the outline is an edge
                // of its own: the walls in its line that are one plane
                // with it have their sides, and are no points.
                Some(g)
                    if same_point(p, q)
                        && (0..groups.len()).any(|h| h != g && plane[h] == plane[g]) =>
                {
                    let own = edges[plane[g]].clone();
                    edges.push(own);
                    owner.push(owner[plane[g]]);
                    shift.resize(edges.len() - 1, 0);
                    shift.push(shift[plane[g]]);
                    edges.len() - 1
                }
                Some(g) => plane[g],
                None => {
                    let Some(u) = (q - p).unit() else {
                        continue;
                    };
                    edges.push(EdgeIn {
                        u,
                        c: u.left().dot(p),
                        profile: Profile::vertical(),
                        yields: false,
                        ends: false,
                        point: false,
                        stands: false,
                        over: 0.0,
                        came: 0.0,
                        holds: false,
                    });
                    owner.push(None);
                    edges.len() - 1
                }
            };
            if same_point(p, q) && side.is_some() {
                // A wall whose side is a point in the outline (MODEL-021).
                edges[e].point = true;
            }
            nodes.push(Node { p, e });
        }
        starts.push(nodes);
    }
    starts
}

/// What a sweep's waiting walls are found from: the walls, their edges and
/// the nodes of the outline's first loop.
#[derive(Clone, Copy)]
struct Waits<'a> {
    groups: &'a [Group],
    plane: &'a [usize],
    loops: &'a [Outline],
    stands: &'a [bool],
    edges: &'a [EdgeIn],
    nodes: &'a [Node],
    /// The eave outline, where this sweep has walls on their wall lines.
    eaves: &'a Option<Outline>,
}

impl Waits<'_> {
    /// Whether wall `g` has a side in the outline. Asked of the wall
    /// itself: walls in one line that are one plane are one edge, and the
    /// edge being in the front by one of them does not bring the other in.
    fn present(&self, g: usize) -> bool {
        self.loops
            .iter()
            .flatten()
            .any(|(_, side)| *side == Some(g))
    }

    /// Whether wall `g` has a side in the eave outline.
    fn sided(&self, g: usize) -> bool {
        self.eaves
            .as_ref()
            .is_some_and(|o| o.iter().any(|(_, side)| *side == Some(g)))
    }
}

/// The waiting edges of wall `g` without a side whose neighbours have
/// none either: several walls in one line that the overhangs beside them
/// pass together; into `must` those the roof is none without.
fn run_waits(c: &Waits<'_>, g: usize, waiting: &mut Vec<Waiting>, must: &mut Vec<usize>) {
    let Waits {
        groups,
        plane,
        stands,
        ..
    } = *c;
    let m = groups.len();
    let w = &groups[g];
    // Several walls in one line that the overhangs beside them
    // pass together: each comes in between the walls that have
    // a side and those of the run that came in before it.
    let run = |d: usize| {
        let mut walls = Vec::new();
        let mut i = (g + d) % m;
        while i != g && !c.present(i) {
            walls.push(i);
            i = (i + d) % m;
        }
        (i, walls)
    };
    let ((p, mut before), (q, mut after)) = (run(m - 1), run(1));
    // A wall of the run in line with the wall beyond it that has a
    // side, and one plane with it in space, is that wall inside
    // the walls (MODEL-008): the rest of the run waits between the
    // two, and it comes into the front with them where the rest
    // reaches the step between the two (MODEL-017).
    let one = |i: usize, o: usize| {
        let (a, b) = (&groups[i], &groups[o]);
        !a.point
            && !b.point
            && same_direction(a.u, b.u)
            && a.u.left().dot(b.a - a.a).abs() <= POINT_EPS
            && one_in_space(a, b)
    };
    let mut with = None;
    if before.len() == 1 && one(before[0], p) && !after.iter().any(|&i| one(i, q)) {
        with = Some((plane[before[0]], true));
        before.clear();
    } else if after.len() == 1 && one(after[0], q) && !before.iter().any(|&i| one(i, p)) {
        with = Some((plane[after[0]], false));
        after.clear();
    }
    let in_line = |i: &usize| {
        let o = &groups[*i];
        !o.point
            && o.eave_wall
            && same_direction(o.u, w.u)
            && w.u.left().dot(o.a - w.a).abs() <= POINT_EPS
    };
    if p == g || w.point || !w.eave_wall || !before.iter().chain(&after).all(in_line) {
        return;
    }
    let level = |i: usize| {
        let o = &groups[i];
        if o.level.is_finite() {
            o.level
        } else {
            o.profile.first_knot().unwrap_or(f64::NAN)
        }
    };
    let span = |walls: &[usize]| {
        walls
            .iter()
            .chain([&g])
            .map(|i| (groups[*i].b - groups[*i].a).len())
            .sum::<f64>()
    };
    // An overhang as long as the run passes it too: its eave line
    // is then the line of the wall beyond the run.
    let passes = |i: usize, far: f64, lower: bool| {
        let o = &groups[i];
        !stands[i]
            && o.overhang > far - POINT_EPS
            && if lower {
                o.level < level(g) - LEVEL_EPS
            } else {
                o.level <= level(g) + LEVEL_EPS
            }
    };
    let (near, far) = (span(&before), span(&after));
    if !(passes(p, near, false) || passes(q, far, false)) {
        return;
    }
    // The walls of a run come in from the end away from the
    // overhang that passes them. Only an overhang round an inside
    // corner passes the run: round an outside corner it moves
    // away from the run's line however long it is.
    let inside = |a: V2, b: V2| a.cross(b) < -PARALLEL_EPS;
    let rank = [
        (inside(groups[p].u, w.u) && passes(p, near, false)).then_some(after.len()),
        (inside(w.u, groups[q].u) && passes(q, far, false)).then_some(before.len()),
    ]
    .into_iter()
    .flatten()
    .min()
    .unwrap_or(0);
    for b in [p].iter().chain(&before) {
        for a in [q].iter().chain(&after) {
            let entry = Waiting {
                before: plane[*b],
                edge: plane[g],
                after: plane[*a],
                wall: Some(g),
                rank,
                with,
            };
            // Walls of a run that are one plane are one edge: it
            // comes in as the first of them.
            let known = waiting.iter_mut().find(|x: &&mut Waiting| {
                x.before == entry.before && x.edge == entry.edge && x.after == entry.after
            });
            match known {
                Some(x) => x.rank = x.rank.min(entry.rank),
                None if entry.before != entry.edge && entry.after != entry.edge => {
                    waiting.push(entry)
                }
                None => {}
            }
        }
    }
    if w.back && (passes(p, near, true) || passes(q, far, true)) {
        must.push(plane[g]);
    }
}

/// The waiting edge of wall `g` without a side between `h` and `k`, which
/// have one; into `must` if the roof is none without it.
fn short_wait(
    ws: &Waits<'_>,
    g: usize,
    h: usize,
    k: usize,
    waiting: &mut Vec<Waiting>,
    must: &mut Vec<usize>,
) {
    let Waits {
        groups,
        plane,
        stands,
        edges,
        nodes,
        ..
    } = *ws;
    let w = &groups[g];
    let length = (w.b - w.a).len();
    // The wall's eave: where its plane starts, on its wall line for
    // a wall that stands back or has no overhang.
    let level = if w.level.is_finite() {
        w.level
    } else {
        w.profile.first_knot().unwrap_or(f64::NAN)
    };
    let passes = |i: usize, lower: bool| {
        let o = &groups[i];
        !stands[i]
            && o.overhang > length + POINT_EPS
            && if lower {
                o.level < level - LEVEL_EPS
            } else {
                o.level <= level + LEVEL_EPS
            }
    };
    if !w.point && w.eave_wall && (passes(h, false) || passes(k, false)) {
        waiting.push(Waiting {
            before: plane[h],
            edge: plane[g],
            after: plane[k],
            wall: None,
            rank: 0,
            with: None,
        });
        // A wall that stands back above the eave that passes it is
        // a wall the roof is none without.
        if w.back && (passes(h, true) || passes(k, true)) {
            must.push(plane[g]);
        }
        return;
    }
    // A wall with a side in the eave outline that has none here,
    // because the line of a wall that stands back runs on past that
    // wall's end and cuts it off: it comes into the front if the
    // corner of the two beside it reaches its line (MODEL-017).
    let (n, c) = (edges[plane[g]].u.left(), edges[plane[g]].c);
    let outside = (0..nodes.len()).any(|i| {
        nodes[(i + nodes.len() - 1) % nodes.len()].e == plane[h]
            && nodes[i].e == plane[k]
            && n.dot(nodes[i].p) - c > POINT_EPS
    });
    // So does a wall without length that stands back, whose line
    // the lower eave beside it passes outside of (MODEL-021).
    let passed = w.point && w.back && (passes(h, true) || passes(k, true));
    // Its side must be one the front can have between the two: it
    // turns from the one to the other by way of this wall. A plane
    // from a point that rises out of the building turns the long
    // way round and has no side (MODEL-021).
    let turn = |a: V2, b: V2| a.cross(b).atan2(a.dot(b));
    let (uh, ug, uk) = (edges[plane[h]].u, edges[plane[g]].u, edges[plane[k]].u);
    let between = (turn(uh, ug) + turn(ug, uk) - turn(uh, uk)).abs() <= 1e-6;
    if outside
        && between
        && (ws.sided(g) || passed)
        && edges[plane[g]].profile.first_knot().is_some()
    {
        waiting.push(Waiting {
            before: plane[h],
            edge: plane[g],
            after: plane[k],
            wall: None,
            rank: 0,
            with: None,
        });
    }
}

/// A lower roof under an overhang is put together with a wall that leans
/// only where the wall that stands back is not the one that leans and the
/// lean does not change which walls stand back (MODEL-017, MODEL-023).
fn leans_under(groups: &[Group], reach: u8) -> Result<(), RoofError> {
    if groups.iter().any(leans) {
        let mut upright = groups.to_vec();
        for g in &mut upright {
            let knots = g.profile.knots().iter().map(|k| Knot {
                z: k.z,
                slope: k.slope.max(0.0),
            });
            g.profile = Profile::new(knots.collect())
                .ok_or(RoofError::Internal("a profile without its lean is none"))?;
        }
        stand_back(&mut upright, reach);
        let same = groups.iter().zip(&upright).all(|(g, u)| {
            g.back == u.back && (!g.back || (!leans(g) && (g.level - u.level).abs() <= LEVEL_EPS))
        });
        if !same {
            return Err(RoofError::NotCovered(Refusal::LeansUnder));
        }
    }
    Ok(())
}

/// The walls without a plane in the roof `top` of the eave outline: they
/// have none below the overhangs either.
fn without_planes(groups: &[Group], top: &Roof) -> Vec<usize> {
    let m = groups.len();
    (0..m)
        .filter(|&i| {
            let g = &groups[i];
            g.eave_wall
                && !g.point
                && !g.back
                && !top
                    .faces
                    .iter()
                    .any(|f| top.lead.get(g.lead) == Some(&f.wall))
        })
        .collect()
}

/// The own strip of every eave wall with an overhang, between its wall
/// line and its eave line and along it as far as the overhangs of the
/// walls beside it, by the face label of its plane in the roof of each
/// layer (0: the roof `below` the overhangs, `k + 1`: the sweep `overs[k]`
/// of the `k`-th eave height).
fn own_strips_of(groups: &[Group], below: &Roof, overs: &[&Roof]) -> OwnStrips {
    let m = groups.len();
    let passed: Vec<Vec<usize>> = (0..m)
        .map(|k| {
            crate::work::tick(m);
            passers(groups, k)
                .into_iter()
                .map(|h| groups[h].lead)
                .collect()
        })
        .collect();
    std::iter::once(below)
        .chain(overs.iter().copied())
        .map(|r| {
            (0..m)
                .filter(|&k| {
                    let g = &groups[k];
                    g.eave_wall && !g.point && g.overhang > POINT_EPS
                })
                .filter_map(|k| {
                    let by = &passed[k];
                    (!by.is_empty())
                        .then_some(())
                        .and_then(|_| r.lead.get(groups[k].lead))
                        .map(|&l| (l, own_strip(groups, k), by.clone()))
                })
                .collect()
        })
        .collect()
}

/// The strips of the walls that stand back, by eave height: between the
/// wall line and the eave line of each, along the wall and as far beyond
/// its ends as the sweep of its height has lines in that strip without a
/// gap. There its overhang is, and its face where it goes on as a cheek.
fn strips_of(groups: &[Group], levels: &[f64], overs: &[&Roof]) -> Vec<Vec<Band>> {
    let mut strips: Vec<Vec<Band>> = vec![Vec::new(); levels.len()];
    for (gi, g) in groups.iter().enumerate() {
        let Some(k) = height(levels, g) else { continue };
        let n = g.u.left();
        let (lo, hi) = (n.dot(g.a) - g.overhang, n.dot(g.a));
        let tol = POINT_EPS_X16;
        let inside = |p: V2| n.dot(p) >= lo - tol && n.dot(p) <= hi + tol;
        let wall = (
            n.cross(g.a).min(n.cross(g.b)),
            n.cross(g.a).max(n.cross(g.b)),
        );
        let mut spans: Vec<(f64, f64)> = vec![wall];
        for l in &overs[k].lines {
            let (p, q) = (V2::new(l.a[0], l.a[1]), V2::new(l.b[0], l.b[1]));
            // The stretch of the line within the strip.
            let (dp, dq) = (n.dot(p), n.dot(q));
            let (mut s, mut t) = (0.0f64, 1.0f64);
            if (dq - dp).abs() <= tol {
                if !inside(p) {
                    continue;
                }
            } else {
                let (a, b) = ((lo - tol - dp) / (dq - dp), (hi + tol - dp) / (dq - dp));
                s = s.max(a.min(b));
                t = t.min(a.max(b));
                if s > t {
                    continue;
                }
            }
            let (a, b) = (n.cross(p + (q - p) * s), n.cross(p + (q - p) * t));
            spans.push((a.min(b), a.max(b)));
        }
        spans.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut joined: Vec<(f64, f64)> = Vec::new();
        for (s, t) in spans {
            match joined.last_mut() {
                Some(last) if s <= last.1 + POINT_EPS => last.1 = last.1.max(t),
                _ => joined.push((s, t)),
            }
        }
        joined.retain(|(s, t)| *s <= wall.1 + POINT_EPS && *t >= wall.0 - POINT_EPS);
        let (from, to, _) = reach_along(groups, gi);
        for span in &mut joined {
            span.0 = span.0.max(from);
            span.1 = span.1.min(to);
        }
        strips[k].extend(joined.into_iter().filter(|(s, t)| t - s > POINT_EPS).map(
            |(from, to)| Band {
                n,
                lo,
                hi,
                from,
                to,
            },
        ));
    }
    strips
}

/// The roofs and strips the overhangs are put together from, layer by
/// layer.
struct Layers<'a> {
    groups: &'a [Group],
    levels: &'a [f64],
    overs: &'a [&'a Roof],
    strips: &'a [Vec<Band>],
    own_strips: &'a [Vec<(usize, Band, Vec<usize>)>],
    below: &'a Roof,
    keep: &'a [usize],
    grounds: &'a Grounds<'a>,
}

/// The overhangs of the `k`-th eave height, into `parts`, and
/// their lines with that sweep's, into `lines`; the walls of that height
/// whose overhang has no plane, into `bare` (and those of them with a face
/// in that sweep, into `tried`), refused.
fn overhang_layer(
    c: &Layers<'_>,
    k: usize,
    bare: &mut Vec<usize>,
    tried: &mut Vec<usize>,
    came_in: &mut CameIn,
    parts: &mut Vec<Part>,
    lines: &mut Vec<(usize, Line)>,
) -> Result<(), RoofError> {
    let Layers {
        groups,
        levels,
        overs,
        strips,
        own_strips,
        below,
        keep,
        grounds,
    } = *c;
    let m = groups.len();
    let (level, over) = (levels[k], overs[k]);
    // The walls of this height, each strip once and all along: also
    // the strip of a wall without length, which has no stretch of its
    // own to bound it by.
    let mut bands: Vec<Band> = Vec::new();
    // Where a strip ends at the end of its wall (`reach_along`).
    let mut ends: Vec<Line> = Vec::new();
    // The strip beyond the wall without an overhang that bounds it:
    // only the stretch in front of that wall is left out.
    let mut beyond: Vec<Band> = Vec::new();
    for (gi, g) in groups
        .iter()
        .enumerate()
        .filter(|(_, g)| height(levels, g) == Some(k))
    {
        let n = g.u.left();
        let (lo, hi) = (n.dot(g.a) - g.overhang, n.dot(g.a));
        let (from, to, past) = reach_along(groups, gi);
        beyond.extend(past.into_iter().map(|(from, to)| Band {
            n,
            lo,
            hi,
            from,
            to,
        }));
        let same = |o: &Band| {
            (o.n - n).len() <= PARALLEL_EPS
                && (o.lo - lo).abs() <= POINT_EPS
                && (o.hi - hi).abs() <= POINT_EPS
        };
        match bands.iter_mut().find(|o| same(o)) {
            // One strip for walls in one line: bounded only where
            // each of them is.
            Some(o) => {
                o.from = o.from.min(from);
                o.to = o.to.max(to);
            }
            None => bands.push(Band {
                n,
                lo,
                hi,
                from,
                to,
            }),
        }
        if let Some(&own) = over.lead.get(g.lead) {
            ends.extend(strip_ends(g, from, to, own));
        }
    }
    bands.extend(beyond);
    let bands = &bands;
    let later: Vec<Band> = strips[k + 1..].iter().flatten().cloned().collect();
    // An eave so high that the roof closes below it has no plane
    // for its overhang to be the lower end of.
    let found = bare.len();
    let has_face =
        |r: &Roof, g: &Group| r.faces.iter().any(|f| r.lead.get(g.lead) == Some(&f.wall));
    // One of two sides of a recess whose eave lines lie on each other
    // (their overhangs just close it, MODEL-002): their eaves come in
    // at one point in one event and both have a face in the sweep of
    // their height whichever came first (MODEL-012). Of the two, one
    // whose roof closes below its plane over its wall line (no face
    // in the roof below the overhangs) has no plane its overhang would
    // be the lower end of, as if it had no face there (MODEL-017).
    let closing = |i: usize| {
        let g = &groups[i];
        let n = g.u.left();
        let eave = n.dot(g.a) - g.overhang;
        // Along the wall: the two face each other across the recess.
        let span = |o: &Group| {
            let (s, t) = (g.u.dot(o.a), g.u.dot(o.b));
            (s.min(t), s.max(t))
        };
        let own = span(g);
        !keep.contains(&i)
            && !has_face(below, g)
            && groups.iter().enumerate().any(|(j, o)| {
                let other = span(o);
                j != i
                    && o.met
                    && o.eave_wall
                    && !o.point
                    && (o.level - level).abs() <= LEVEL_EPS
                    && (o.u + g.u).len() <= PARALLEL_EPS
                    && (n.dot(o.a) + o.overhang - eave).abs() <= POINT_EPS_X16
                    && own.1.min(other.1) - own.0.max(other.0) > POINT_EPS
            })
    };
    bare.extend((0..m).filter(|&i| {
        let g = &groups[i];
        g.met
            && g.eave_wall
            && !g.point
            && (g.level - level).abs() <= LEVEL_EPS
            && (!has_face(over, g) || closing(i))
    }));
    tried.extend(
        bare[found..]
            .iter()
            .filter(|&&i| has_face(over, &groups[i])),
    );
    if bare.len() > found {
        return Err(RoofError::NotCovered(Refusal::Bare));
    }
    let own: Vec<usize> = groups
        .iter()
        .filter(|g| g.back && g.eave_wall && (g.level - level).abs() <= LEVEL_EPS)
        .filter_map(|g| over.lead.get(g.lead).copied())
        .collect();
    let beside = beside_planes(groups, level, over, below);
    let drawn = overhangs(
        parts,
        over,
        bands,
        &later,
        &own,
        &beside,
        own_strips,
        came_in,
        grounds,
        k + 1,
    )?;
    lines.extend(over.lines.iter().map(|l| (k + 1, l.clone())));
    lines.extend(drawn.into_iter().map(|l| (k + 1, l)));
    lines.extend(ends.into_iter().map(|l| (k + 1, l)));
    Ok(())
}

/// The lines of each sweep along the pieces taken from it, a line two
/// sweeps have counted once, and no shed top where a ridge is.
fn kept_lines(parts: &[Part], lines: &[(usize, Line)]) -> Vec<Line> {
    let mut kept: Vec<Line> = Vec::new();
    for (layer, l) in lines {
        for (s, t) in along(parts, l, *layer) {
            let piece = stretch(l, s, t);
            // A line two sweeps have is counted once.
            let mut rest = vec![piece];
            crate::work::tick(kept.len());
            for o in kept.iter().filter(|o| o.kind == l.kind) {
                rest = rest
                    .into_iter()
                    .flat_map(|r| match lying_on(&r, o) {
                        Some(c) => without_stretch(&r, c),
                        None => vec![r],
                    })
                    .collect();
            }
            kept.extend(rest);
        }
    }
    // One edge is one line (MODEL-010): where two planes meet in a ridge,
    // the top of an upright face one sweep has there is that ridge, not a
    // shed top as well.
    let ridges: Vec<Line> = kept
        .iter()
        .filter(|l| l.kind == LineKind::Ridge)
        .cloned()
        .collect();
    let kept: Vec<Line> = kept
        .into_iter()
        .flat_map(|l| {
            if l.kind != LineKind::ShedTop {
                return vec![l];
            }
            let mut rest = vec![l];
            for o in &ridges {
                rest = rest
                    .into_iter()
                    .flat_map(|r| match lying_on(&r, o) {
                        Some(c) => without_stretch(&r, c),
                        None => vec![r],
                    })
                    .collect();
            }
            rest
        })
        .collect();
    kept
}

/// The faces of `parts` into `faces`: the pieces of one plane that lie
/// side by side are one face. Returns the plan they cover.
pub(super) fn faces_of(parts: &[Part], faces: &mut Vec<Face>) -> f64 {
    let mut cover = 0.0;
    let mut done = vec![false; parts.len()];
    for i in 0..parts.len() {
        crate::work::tick(parts.len());
        if done[i] {
            continue;
        }
        let same: Vec<usize> = (i..parts.len())
            .filter(|&j| {
                !done[j]
                    && parts[j].wall == parts[i].wall
                    && parts[j].segment == parts[i].segment
                    && one_plane_at_points(&parts[i].plane, &parts[j].plane, &parts[j].plan)
            })
            .collect();
        for &j in &same {
            done[j] = true;
            cover += signed_area(&parts[j].plan);
        }
        faces_of_plane(parts, &same, faces);
    }
    cover
}

#[cfg(test)]
mod tests {
    use super::*;

    /// MODEL-008: three walls in line 0.9 um apart, drawn from any of them on and
    /// in any order: the lowest two are at one height and the third, 1.8 um up,
    /// is not. Pair by pair the third came down with the second where that one was
    /// asked first.
    #[test]
    fn walls_in_line_are_at_one_height_with_the_lowest_of_them() {
        let z = [3.0, 3.0 + 0.9e-6, 3.0 + 1.8e-6];
        for [a, b, c] in [
            [0, 1, 2],
            [1, 2, 0],
            [2, 0, 1],
            [2, 1, 0],
            [1, 0, 2],
            [0, 2, 1],
        ] {
            let got = on_one_height(&[z[a], z[b], z[c]]);
            let want = |k: usize| if k == 2 { z[2] } else { z[0] };
            assert_eq!(got, [want(a), want(b), want(c)], "{a} {b} {c}");
        }
        assert_eq!(on_one_height(&[]), Vec::<f64>::new());
    }
}
