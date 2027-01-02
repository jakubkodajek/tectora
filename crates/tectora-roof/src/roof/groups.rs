//! Walls in groups: one gable, a wall that crosses itself, the groups of
//! walls along one line, the walls that stand back and the faces that
//! meet facing each other (MODEL-002, MODEL-017).

use super::*;

/// Walls in line with one overhang and one profile, as one wall.
#[derive(Clone)]
pub(super) struct Group {
    pub(super) lead: usize,
    pub(super) a: V2,
    pub(super) b: V2,
    pub(super) u: V2,
    pub(super) overhang: f64,
    pub(super) profile: Profile,
    pub(super) yields: bool,
    /// Whether its plane ends on an upright face in its line (MODEL-008).
    pub(super) ends: bool,
    pub(super) eave_wall: bool,
    /// The height its overhang is there from: its eave (MODEL-017).
    pub(super) level: f64,
    /// A lower eave runs into it at an inside corner: below its eave it
    /// stands on its wall line (MODEL-017).
    pub(super) back: bool,
    /// A lower eave runs into this wall itself; one that only goes on in
    /// the line of such a wall stands back without it.
    pub(super) met: bool,
    /// A wall without length (MODEL-021).
    pub(super) point: bool,
    /// Whether it may stand back for a short wall beside it (MODEL-017):
    /// each such wall is decided by itself.
    pub(super) short_ok: bool,
    /// It would stand back for a short wall beside it.
    pub(super) for_short: bool,
    /// No plane of a lower eave goes on over it while it stands upright
    /// behind its overhang (MODEL-008): found by the roof without it.
    pub(super) holds: bool,
}

/// A gable drawn as several walls in one line is one gable (MODEL-007):
/// gables in one line with one overhang, with nothing between them or only
/// walls that stay outside their line (a wing), take the half-hip that one
/// of them has.
pub(super) fn one_gable(walls: &[Wall]) -> Vec<Wall> {
    let n = walls.len();
    let mut out = walls.to_vec();
    let gable = |w: &Wall| !w.eave_wall && (w.b - w.a).unit().is_some() && w.a.is_finite();
    // Whether the outline from the end of `i` to the start of `j` never
    // comes inside the line of `i`.
    let wing_between = |i: usize, j: usize| {
        let Some(u) = (walls[i].b - walls[i].a).unit() else {
            return false;
        };
        let mut k = (i + 1) % n;
        while k != j {
            for p in [walls[k].a, walls[k].b] {
                if !p.is_finite() || u.left().dot(p - walls[i].a) > POINT_EPS {
                    return false;
                }
            }
            k = (k + 1) % n;
        }
        true
    };
    for j in 0..n {
        crate::work::tick(n);
        if !gable(&walls[j]) || walls[j].profile.first_knot().is_some() {
            continue;
        }
        // The half-hips of the gables that are one gable with `j`: it
        // takes theirs when they all have the same one.
        let mut found: Option<&Profile> = None;
        let mut one = true;
        for i in 0..n {
            if i == j
                || !gable(&walls[i])
                || walls[i].profile.first_knot().is_none()
                // A lean from the eave line is its own wall's (MODEL-023).
                || walls[i].profile.knots().first().is_some_and(|k| k.slope < 0.0)
                || !walls[i].overhang.is_finite()
                || (walls[i].overhang - walls[j].overhang).abs() > POINT_EPS
            {
                continue;
            }
            let (Some(u), Some(v)) = (
                (walls[i].b - walls[i].a).unit(),
                (walls[j].b - walls[j].a).unit(),
            ) else {
                continue;
            };
            if !same_direction(u, v)
                || u.left().dot(walls[j].a - walls[i].a).abs() > POINT_EPS
                || !(wing_between(i, j) || wing_between(j, i))
            {
                continue;
            }
            match found {
                None => found = Some(&walls[i].profile),
                Some(p) => one &= *p == walls[i].profile,
            }
        }
        if let (Some(p), true) = (found, one) {
            out[j].profile = p.clone();
        }
    }
    out
}

/// Puts the eaves of the walls `of` that are level as drawn on the lowest of
/// them.
fn level_eaves(walls: &mut [Wall], of: &[usize]) {
    let eaves: Vec<(usize, f64)> = (of.iter())
        .filter_map(|&i| Some((i, walls[i].profile.first_knot()?)))
        .collect();
    let heights: Vec<f64> = eaves.iter().map(|e| e.1).collect();
    for ((i, _), z) in eaves.iter().zip(on_the_lowest(&heights)) {
        walls[*i].profile = walls[*i].profile.starting_at(z);
    }
}

/// Puts the eaves of walls side by side in one line on one eave line where their
/// overhangs are one as drawn, and those on one eave line on one height where
/// they are level as drawn (MODEL-008).
fn level_in_line(walls: &mut [Wall]) {
    for run in eaves_in_line(walls, |_, _| true) {
        let over: Vec<f64> = run.iter().map(|&i| walls[i].overhang).collect();
        for (i, overhang) in run.into_iter().zip(on_the_lowest(&over)) {
            walls[i].overhang = overhang;
        }
    }
    for run in eaves_in_line(walls, |p, q| (p.overhang - q.overhang).abs() <= POINT_EPS) {
        level_eaves(walls, &run);
    }
}

/// Puts heights within `SURFACE_EPS` of each other on one: which plane goes on is
/// decided there as of equal heights, not by the last digits (MODEL-008). They are
/// the eave of a wall and the height at which the plane of a wall standing farther
/// out arrives on its line, the eaves of two walls, and their wall tops (where the
/// planes pass the wall lines, [`level_tops`]). From the lowest eave up, each with
/// the eaves level with it, onto those below, as an eave that is moved moves its top
/// and where its plane arrives; none by more than `SURFACE_EPS`.
fn level_ties(walls: &mut [Wall]) {
    let mut eaves: Vec<(usize, V2)> = (walls.iter().enumerate())
        .filter(|(_, w)| w.eave_wall && w.a.is_finite() && w.overhang.is_finite())
        .filter_map(|(i, w)| Some((i, w.profile.first_knot().and((w.b - w.a).unit())?)))
        .collect();
    let eave = |w: &Wall| w.profile.first_knot().unwrap_or(f64::NAN);
    let top = |w: &Wall| Some(w.profile.delayed(w.overhang)?.1);
    let key = |i: usize| (eave(&walls[i]), top(&walls[i]).unwrap_or(f64::NAN));
    eaves.sort_by(|x, y| {
        let (x, y) = (key(x.0), key(y.0));
        x.0.total_cmp(&y.0).then(x.1.total_cmp(&y.1))
    });
    let drawn: Vec<f64> = eaves.iter().map(|&(i, _)| eave(&walls[i])).collect();
    let runs = eaves_in_line(walls, |_, _| true);
    for (k, &(j, v)) in eaves.iter().enumerate() {
        crate::work::tick(eaves.len());
        let onto = &walls[j];
        let own = eave(onto);
        let near = |z: &f64| (z - own).abs().max((z - drawn[k]).abs()) <= SURFACE_EPS;
        let arrives = |&(i, u): &(usize, V2)| {
            let from = &walls[i];
            let ahead = v.left().dot(onto.a - from.a) + from.overhang - onto.overhang;
            (same_direction(u, v) && ahead > POINT_EPS)
                .then(|| from.profile.delayed(ahead))?
                .map(|x| x.1)
        };
        let from_own = |x: &f64, y: &f64| (x - own).abs().total_cmp(&(y - own).abs());
        let eaves_below = eaves[..k].iter().map(|&(i, _)| eave(&walls[i]));
        let level = eaves_below.clone().any(|z| same_height(z, own));
        let there = (eaves_below.filter(|_| !level).find(near))
            .or_else(|| (eaves.iter().filter_map(arrives).filter(near)).min_by(from_own))
            .or_else(|| {
                // Where this eave would be with its top on the one of its group.
                let own_top = top(onto).filter(|_| !level)?;
                let tops = eaves.iter().map(|&(i, _)| (i, top(&walls[i])));
                level_tops(tops.collect(), &runs, j)
                    .into_iter()
                    .map(|z| own + (z - own_top))
                    .find(near)
            });
        let Some(there) = there.filter(|&z| !same_height(z, own)) else {
            continue;
        };
        for &(i, _) in &eaves {
            if same_height(eave(&walls[i]), own) {
                walls[i].profile = walls[i].profile.starting_at(there);
            }
        }
    }
}

/// Where the top of the wall `j` goes of the wall `tops`, by [`on_one_height`]: on
/// the lowest top of its group in the building, the walls side by side in line
/// (`runs`) on one height before; else on that of its group in its line.
fn level_tops(tops: Vec<(usize, Option<f64>)>, runs: &[Vec<usize>], j: usize) -> Vec<f64> {
    let mut tops: Vec<(usize, f64)> = (tops.into_iter())
        .filter_map(|(i, z)| Some((i, z?)))
        .collect();
    crate::work::tick(tops.len());
    let mut own = Vec::new();
    for run in runs.iter().map(Some).chain([None]) {
        let of: Vec<usize> = (0..tops.len())
            .filter(|&k| run.is_none_or(|run| run.contains(&tops[k].0)))
            .collect();
        let heights: Vec<f64> = of.iter().map(|&k| tops[k].1).collect();
        for (k, z) in of.into_iter().zip(on_one_height(&heights)) {
            tops[k].1 = z;
            if tops[k].0 == j {
                own.push(z);
            }
        }
    }
    own.reverse();
    own
}

/// The runs of eave walls side by side in one line of which each and the next
/// are `alike`.
fn eaves_in_line(walls: &[Wall], alike: impl Fn(&Wall, &Wall) -> bool) -> Vec<Vec<usize>> {
    let real: Vec<(usize, V2)> = (walls.iter().enumerate())
        .filter_map(|(i, w)| Some((i, (w.b - w.a).unit()?)))
        .collect();
    let n = real.len();
    let one_line = |k: usize| {
        let ((i, u), (j, v)) = (real[k % n], real[(k + 1) % n]);
        let (p, q) = (&walls[i], &walls[j]);
        p.eave_wall
            && q.eave_wall
            && same_direction(u, v)
            && u.left().dot(q.a - p.a).abs() <= POINT_EPS
            && alike(p, q)
    };
    // Whether the wall is in one line with the next.
    let goes_on: Vec<bool> = (0..n).map(one_line).collect();
    let Some(first) = goes_on.iter().position(|on| !on) else {
        return Vec::new();
    };
    let mut runs = vec![Vec::new()];
    for k in (first + 1..=first + n).map(|k| k % n) {
        if let Some(run) = runs.last_mut() {
            run.push(real[k].0);
        }
        if !goes_on[k] {
            runs.push(Vec::new());
        }
    }
    runs.retain(|run| run.len() > 1);
    runs
}

/// The refusal of an outline whose walls cross or touch (MODEL-002).
const CROSSES: &str = "the walls cross or touch each other";

/// Whether two walls with length that are not next to each other along
/// the outline (walls without length between them do not count) cross or
/// come within `POINT_EPS` of each other: the outline is then no single
/// region, and its eave outline could part into two (MODEL-002).
pub(super) fn crosses_itself(walls: &[Wall]) -> bool {
    let sides: Vec<(V2, V2)> = walls.iter().map(|w| (w.a, w.b)).collect();
    meets_itself(&sides).is_some()
}

/// The first of the walls `sides` of a closed outline that crosses or comes
/// within `POINT_EPS` of one that is not next to it: [`roof`] refuses such an
/// outline (MODEL-002). Those without length do not count.
pub fn meets_itself(sides: &[(V2, V2)]) -> Option<usize> {
    let sides: Vec<(usize, V2, V2)> = (sides.iter().enumerate())
        .filter(|(_, (a, b))| (*b - *a).len() > POINT_EPS)
        .map(|(i, &(a, b))| (i, a, b))
        .collect();
    let n = sides.len();
    // On which side of the wall `a b` the point `p` lies; on its line within
    // `POINT_EPS` it is on neither, or the last digit of walls in one line
    // would say that they cross.
    let side = |a: V2, b: V2, p: V2| {
        let twice = (b - a).cross(p - a);
        if twice.abs() <= POINT_EPS * (b - a).len() {
            0.0
        } else {
            twice.signum()
        }
    };
    for i in 0..n {
        crate::work::tick(n);
        for j in i + 2..n {
            if i == 0 && j == n - 1 {
                continue;
            }
            let ((wall, a, b), (_, c, d)) = (sides[i], sides[j]);
            let proper = side(a, b, c) * side(a, b, d) < 0.0 && side(c, d, a) * side(c, d, b) < 0.0;
            let near = [
                segment_distance(c, a, b),
                segment_distance(d, a, b),
                segment_distance(a, c, d),
                segment_distance(b, c, d),
            ]
            .into_iter()
            .any(|x| x <= POINT_EPS);
            if proper || near {
                return Some(wall);
            }
        }
    }
    None
}

/// The `walls` without the overhangs no longer than `BESIDE_EPS`: the last
/// decimal of a typed length is no overhang (MODEL-002). The two sides of a line
/// are looked at that far beside it, so a piece in front of such a wall would be
/// too narrow to be joined to any other and the roof told undecided for it.
fn without_hairs(walls: &[Wall]) -> Vec<Wall> {
    let mut walls = walls.to_vec();
    for w in walls.iter_mut().filter(|w| w.overhang > 0.0) {
        if w.overhang <= BESIDE_EPS {
            w.overhang = 0.0;
        }
    }
    walls
}

pub(super) fn groups(walls: &[Wall]) -> Result<(Vec<Group>, Vec<usize>), RoofError> {
    let mut walls = one_gable(&without_hairs(walls));
    level_in_line(&mut walls);
    level_ties(&mut walls);
    grouped(&walls)
}

/// The groups of `walls` at the heights and overhangs given, not levelled.
pub(super) fn grouped(walls: &[Wall]) -> Result<(Vec<Group>, Vec<usize>), RoofError> {
    let mut real = Vec::new();
    for (i, w) in walls.iter().enumerate() {
        if !w.a.is_finite() || !w.b.is_finite() || !w.overhang.is_finite() {
            return Err(RoofError::Input("a wall is not finite"));
        }
        if w.overhang < 0.0 {
            return Err(RoofError::Input("an overhang is negative"));
        }
        let pointed = w.direction.filter(|d| d.is_finite()).and_then(|d| d.unit());
        if let Some(u) = (w.b - w.a).unit().or(pointed) {
            real.push((i, u));
        }
    }
    if real.len() < 3 {
        return Err(RoofError::Input("fewer than three walls"));
    }
    for k in 0..real.len() {
        let (i, j) = (real[k].0, real[(k + 1) % real.len()].0);
        if !same_point(walls[i].b, walls[j].a) {
            return Err(RoofError::Input("the walls do not close"));
        }
    }
    let pts: Vec<V2> = real.iter().map(|(i, _)| walls[*i].a).collect();
    if signed_area(&pts) <= POINT_EPS {
        return Err(RoofError::Input("the outline is not counter-clockwise"));
    }
    if crosses_itself(walls) {
        return Err(RoofError::Input(CROSSES));
    }
    let joins = |k: usize| {
        let (h, _) = real[(k + real.len() - 1) % real.len()];
        let (i, u) = real[k];
        let (p, w) = (&walls[h], &walls[i]);
        same_direction(real[(k + real.len() - 1) % real.len()].1, u)
            && (p.overhang - w.overhang).abs() <= POINT_EPS
            && p.profile == w.profile
            && p.yields == w.yields
            && p.eave_wall == w.eave_wall
    };
    let Some(first) = (0..real.len()).find(|&k| !joins(k)) else {
        return Err(RoofError::Input("the walls enclose nothing"));
    };
    let mut out: Vec<Group> = Vec::new();
    let mut lead = vec![usize::MAX; walls.len()];
    for step in 0..real.len() {
        let k = (first + step) % real.len();
        let (i, u) = real[k];
        let w = &walls[i];
        match out.last_mut() {
            Some(g) if step > 0 && joins(k) => {
                g.b = w.b;
                lead[i] = g.lead;
            }
            _ => {
                lead[i] = i;
                out.push(Group {
                    lead: i,
                    a: w.a,
                    b: w.b,
                    u,
                    overhang: w.overhang,
                    profile: w.profile.clone(),
                    yields: w.yields,
                    ends: w.yields,
                    eave_wall: w.eave_wall,
                    level: f64::NAN,
                    back: false,
                    met: false,
                    point: false,
                    short_ok: true,
                    for_short: false,
                    holds: false,
                });
            }
        }
    }
    // A wall without length belongs to the wall before it.
    for i in 0..walls.len() {
        crate::work::tick(1);
        if lead[i] == usize::MAX {
            let mut j = i;
            for _ in 0..walls.len() {
                j = (j + walls.len() - 1) % walls.len();
                if lead[j] != usize::MAX {
                    lead[i] = lead[j];
                    break;
                }
            }
        }
    }
    // The straight line of a group runs from its first to its last corner.
    for g in &mut out {
        if let Some(u) = (g.b - g.a).unit() {
            g.u = u;
        } else {
            g.point = true;
        }
    }
    if out.len() < 3 {
        return Err(RoofError::Input("fewer than three walls"));
    }
    Ok((out, lead))
}

/// Marks the walls a lower eave runs into at an inside corner (MODEL-017):
/// walls with an overhang whose eave is above the eave of the wall round
/// that corner by more than `DRAWN_EPS`. The eave of an eave wall is where its plane starts; the
/// eave of a gable is the lowest eave of the planes that pass over it, the
/// eave walls round its outside corners.
/// At a gable's inside corner a wall without an overhang is lower when its
/// eave is below those planes there.
pub(super) fn stand_back(groups: &mut [Group], reach: u8) {
    // How far standing back is carried along a line: 0 to walls that
    // are one eave, 1 also across a wing, 2 also to the wall beside a
    // short one.
    let (across, shorts) = (reach >= 1, reach >= 2);
    let m = groups.len();
    let eave_of = |g: &Group| g.profile.first_knot().filter(|_| g.eave_wall);
    let lowest = groups
        .iter()
        .filter_map(|g| g.profile.first_knot())
        .fold(f64::INFINITY, f64::min);
    // The turn at the start of group `k`: negative at an inside corner.
    let turn = |k: usize| groups[(k + m - 1) % m].u.cross(groups[k].u);
    let mut marks = vec![(f64::NAN, false); m];
    for k in 0..m {
        let g = &groups[k];
        if g.overhang <= POINT_EPS {
            continue;
        }
        let ends = [(turn(k), (k + m - 1) % m), (turn((k + 1) % m), (k + 1) % m)];
        let level = if g.eave_wall {
            match (g.profile.first_knot(), g.profile.delayed(g.overhang)) {
                (Some(z), Some(_)) => z,
                _ => continue,
            }
        } else {
            ends.iter()
                .filter(|(t, _)| *t > PARALLEL_EPS)
                .filter_map(|(_, o)| eave_of(&groups[*o]))
                .fold(f64::INFINITY, f64::min)
        };
        if !level.is_finite() {
            continue;
        }
        // Round an inside corner with a wall that carries no plane from
        // its foot whatever is lower in the building may come.
        // Over a gable the planes from round its outside corners pass,
        // and at its other end they are as high as they have risen along
        // it: what is below them there comes in under the verge.
        let over = |p: V2| -> f64 {
            if g.eave_wall {
                return level;
            }
            ends.iter()
                .filter(|(t, _)| *t > PARALLEL_EPS)
                .filter_map(|(_, o)| {
                    let o = &groups[*o];
                    eave_of(o)?;
                    let d = o.u.left().dot(p - o.a).abs() + o.overhang;
                    o.profile.delayed(d).map(|(_, z, _)| z)
                })
                .fold(f64::INFINITY, f64::min)
        };
        let corner = |o: usize| if o == (k + 1) % m { g.b } else { g.a };
        // A gable set back behind the wall `o`, level with its planes, by no
        // more than its overhang: its eave line reaches the line of the wall
        // beyond, which runs in its direction, and nothing comes in under the
        // verge between the two.
        let covers = |o: usize| {
            let beyond = &groups[if o == (k + 1) % m { o + 1 } else { o + m - 1 } % m];
            !g.eave_wall
                && same_direction(beyond.u, g.u)
                && g.u.left().dot(beyond.a - g.a).abs() <= g.overhang + POINT_EPS
                && eave_of(&groups[o]).is_some_and(|z| crate::predicates::level(z, level))
        };
        let runs_in = |o: usize| {
            let top = if groups[o].overhang <= POINT_EPS && !covers(o) {
                over(corner(o))
            } else {
                level
            };
            top.is_finite()
                && lower(eave_of(&groups[o]).unwrap_or(lowest), top)
                && !closed_without_an_eave(groups, o)
        };
        let back = ends.iter().any(|(t, o)| *t < -PARALLEL_EPS && runs_in(*o));
        marks[k] = (level, back);
    }
    let met: Vec<bool> = marks.iter().map(|m| m.1).collect();
    // A wall without an overhang that a lower eave meets at an inside
    // corner stands on its wall line as it is: for the wall in its line
    // beside it the lower roof that runs on past it meets it all the same.
    let bare_met: Vec<bool> = (0..m)
        .map(|k| {
            crate::work::tick(1);
            let g = &groups[k];
            let Some(z) = eave_of(g).filter(|_| g.overhang <= POINT_EPS && !g.point) else {
                return false;
            };
            [(turn(k), (k + m - 1) % m), (turn((k + 1) % m), (k + 1) % m)]
                .iter()
                .any(|(t, o)| {
                    *t < -PARALLEL_EPS && eave_of(&groups[*o]).is_some_and(|e| lower(e, z))
                })
        })
        .collect();
    // A wall in the line of one that stands back, with its overhang and
    // its eave at that height, stands back with it; walls without length
    // between the two part nothing.
    // So does one beyond a wing out of their line that is no higher than
    // the two, whatever its overhang (`across`).
    let with = |a: &Group, la: f64, b: &Group, lb: f64| {
        same_direction(a.u, b.u)
            && (a.u.left().dot(b.a - a.a)).abs() <= POINT_EPS
            && (a.overhang - b.overhang).abs() <= POINT_EPS
            && (la - lb).abs() <= LEVEL_EPS
    };
    // Whether only walls without length lie between the two.
    let beside = |k: usize, o: usize| {
        [1, m - 1].iter().any(|&d| {
            let mut i = (k + d) % m;
            while i != k && i != o && groups[i].point {
                i = (i + d) % m;
            }
            i == o
        })
    };
    // Whether what lies between the two walls in line is a wing out of
    // their line with no eave above theirs and one below both: the wall
    // goes on above the wing's roof from the one to the other.
    let wing = |k: usize, o: usize, lk: f64, lo: f64| {
        let (n, c) = (groups[k].u.left(), groups[k].u.left().dot(groups[k].a));
        [1, m - 1].iter().any(|&d| {
            let mut i = (k + d) % m;
            let mut below = false;
            while i != o {
                let g = &groups[i];
                let out = n.dot(g.a) - c <= POINT_EPS && n.dot(g.b) - c <= POINT_EPS;
                let z = eave_of(g);
                if i == k || !out || z.is_some_and(|z| z > lk.min(lo) + LEVEL_EPS) {
                    return false;
                }
                below |= z.is_some_and(|z| lower(z, lk.min(lo)));
                i = (i + d) % m;
            }
            below
        })
    };
    let in_line = |a: &Group, b: &Group| {
        same_direction(a.u, b.u) && (a.u.left().dot(b.a - a.a)).abs() <= POINT_EPS
    };
    // The wall that meets `k` at its end away from `o`, where `o` lies
    // right beside `k` but for walls without length, and the turn there.
    let beyond = |k: usize, o: usize| {
        [1, m - 1].iter().find_map(|&d| {
            let mut i = (k + d) % m;
            while i != k && i != o && groups[i].point {
                i = (i + d) % m;
            }
            let j = (k + m - d) % m;
            (i == o).then(|| (j, if d == 1 { turn(k) } else { turn(j) }))
        })
    };
    // Whether the overhang of `o`, lower and in the line of `k`, passes
    // the whole of `k`: `k` would have no side in the eave outline and
    // what meets it would end on nothing.
    let past = |k: usize, o: usize, lk: f64, lo: f64| {
        in_line(&groups[k], &groups[o])
            && lo < lk - LEVEL_EPS
            && groups[o].overhang > (groups[k].b - groups[k].a).len() + POINT_EPS
    };
    // Whether the lower roof that meets `k` at its end away from `o`
    // runs on under the overhang of `o`: its own overhang is longer than
    // `k`, and its eave is below that of `o`.
    let under = |k: usize, o: usize, lo: f64| {
        in_line(&groups[k], &groups[o])
            && (met[k] || bare_met[k])
            && beyond(k, o).is_some_and(|(j, corner)| {
                corner < -PARALLEL_EPS
                    && groups[j].overhang > (groups[k].b - groups[k].a).len() + POINT_EPS
                    && eave_of(&groups[j]).is_some_and(|z| lower(z, lo))
            })
    };
    // The walls that stand back for a short wall beside them: they do
    // not carry that on across a wing.
    let mut beside_short = vec![false; m];
    let mut for_short = vec![false; m];
    loop {
        let mut changed = false;
        for k in 0..m {
            crate::work::tick(m);
            if !(marks[k].1 || bare_met[k]) || groups[k].point {
                continue;
            }
            for o in 0..m {
                if o == k || marks[o].1 || groups[o].point || groups[o].overhang <= POINT_EPS {
                    continue;
                }
                let short = shorts
                    && groups[o].short_ok
                    && (marks[k].1 && beside(k, o) && past(k, o, marks[k].0, marks[o].0)
                        || beside(k, o) && under(k, o, marks[o].0));
                if !marks[k].1 {
                    // A wall without an overhang passes standing back on
                    // only to the wall beside it the lower roof runs on to,
                    // and not where a wall in that wall's line with its
                    // definition stands back already: the two would be
                    // one plane across what lies between (open, MODEL-017).
                    let twin = (0..m).any(|j| {
                        j != o
                            && met[j]
                            && in_line(&groups[j], &groups[o])
                            && (groups[j].overhang - groups[o].overhang).abs() <= POINT_EPS
                            && groups[j].profile == groups[o].profile
                            && groups[j].eave_wall == groups[o].eave_wall
                    });
                    if short && !twin {
                        marks[o].1 = true;
                        beside_short[o] = true;
                        for_short[o] = true;
                        changed = true;
                    }
                    continue;
                }
                if short
                    || beside(k, o) && with(&groups[k], marks[k].0, &groups[o], marks[o].0)
                    || across
                        && !beside_short[k]
                        && marks[o].0.is_finite()
                        && in_line(&groups[k], &groups[o])
                        && wing(k, o, marks[k].0, marks[o].0)
                {
                    marks[o].1 = true;
                    for_short[o] |= short;
                    beside_short[o] = short || beside_short[k];
                    changed = true;
                }
            }
        }
        if !changed {
            break;
        }
    }
    for (((g, (level, back)), met), short) in groups.iter_mut().zip(marks).zip(met).zip(for_short) {
        g.level = level;
        g.back = back;
        g.met = met;
        g.for_short = short;
    }
}

/// Whether two eave walls carry one plane in space: the same profile once
/// each is over its wall line, the same pitches from the same height on
/// the wall line within `SURFACE_EPS`, whatever their overhangs and eave
/// lines (MODEL-008).
pub(super) fn one_in_space(a: &Group, b: &Group) -> bool {
    if !a.eave_wall || !b.eave_wall {
        return false;
    }
    let (Some((p, za, _)), Some((q, zb, _))) =
        (a.profile.delayed(a.overhang), b.profile.delayed(b.overhang))
    else {
        return false;
    };
    let (kp, kq) = (p.knots(), q.knots());
    (za - zb).abs() <= SURFACE_EPS
        && kp.len() == kq.len()
        && kp.iter().zip(kq).enumerate().all(|(i, (x, y))| {
            (i == 0 || (x.z - y.z).abs() <= SURFACE_EPS)
                && crate::predicates::same_slope(x.slope, y.slope)
        })
}

/// Starts the plane of a wall without length from the corner of the eave
/// lines beside it where its own eave line passes that corner closer than
/// `DRAWN_EPS` (MODEL-021): its overhang becomes what reaches the corner.
pub(super) fn from_corners(groups: &mut [Group]) {
    let m = groups.len();
    if m < 3 {
        return;
    }
    for g in 0..m {
        let (p, q) = (&groups[(g + m - 1) % m], &groups[(g + 1) % m]);
        if !groups[g].point || p.point || q.point {
            continue;
        }
        let Some(corner) = crate::predicates::meet(p.u.left(), line(p), q.u.left(), line(q)) else {
            continue;
        };
        let n = groups[g].u.left();
        let reach = n.dot(groups[g].a) - n.dot(corner);
        if reach.is_finite()
            && reach >= -POINT_EPS
            && (reach - groups[g].overhang).abs() <= DRAWN_EPS
        {
            groups[g].overhang = reach.max(0.0);
        }
    }
}

/// An overhang that reaches a facing eave line or the facing wall within
/// `DRAWN_EPS` meets it (MODEL-002): within `DRAWN_EPS` is the same
/// place. Where two walls face each other across open plan and their
/// overhangs together come within `DRAWN_EPS` of their distance apart,
/// the two are put on each other, each in its share, so that the recess
/// is the same whether they were drawn short of each other, on each other
/// or past.
pub(super) fn meet_facing(groups: &mut [Group]) {
    let m = groups.len();
    if m < 3 {
        return;
    }
    // Any two walls that face each other across open plan: the strip
    // between them, over the stretch they share, holds no other wall
    // (the back may have a jog, the pair may be at the mouth with a
    // wider part behind).
    let open = |i: usize, j: usize, s0: f64, s1: f64, gap: f64| {
        let (a, u) = (groups[i].a, groups[i].u);
        let n = -u.left();
        (0..m).filter(|&k| k != i && k != j).all(|k| {
            crate::work::tick(1);
            let g = &groups[k];
            let (p, q) = (g.a - a, g.b - a);
            let (ps, pd, qs, qd) = (u.dot(p), n.dot(p), u.dot(q), n.dot(q));
            // Clip the segment to the open rectangle (s0, s1) x (0, gap).
            let (mut t0, mut t1) = (0.0f64, 1.0f64);
            for (x0, dx, lo, hi) in [
                (ps, qs - ps, s0 + POINT_EPS, s1 - POINT_EPS),
                (pd, qd - pd, POINT_EPS, gap - POINT_EPS),
            ] {
                if dx.abs() <= f64::EPSILON {
                    if x0 <= lo || x0 >= hi {
                        return true;
                    }
                } else {
                    let (ta, tb) = ((lo - x0) / dx, (hi - x0) / dx);
                    t0 = t0.max(ta.min(tb));
                    t1 = t1.min(ta.max(tb));
                }
            }
            t0 >= t1
        })
    };
    let mut pairs: Vec<(usize, usize, f64)> = Vec::new();
    for i in 0..m {
        for j in i + 1..m {
            crate::work::tick(1);
            let (a, b) = (&groups[i], &groups[j]);
            if a.point || b.point || (a.u + b.u).len() > PARALLEL_EPS {
                continue;
            }
            let both = a.overhang + b.overhang;
            let gap = -a.u.left().dot(b.a - a.a);
            if both <= POINT_EPS || gap <= POINT_EPS || !level(gap, both) {
                continue;
            }
            let len = (a.b - a.a).len();
            let (t1, t2) = (a.u.dot(b.a - a.a), a.u.dot(b.b - a.a));
            let (s0, s1) = (t1.min(t2).max(0.0), t1.max(t2).min(len));
            if s1 - s0 > POINT_EPS && open(i, j, s0, s1, gap) {
                pairs.push((i, j, gap / both));
            }
        }
    }
    // Pairs of two overhangs first, then an overhang that reaches a wall
    // without one; a wall that faces two such walls of one kind is left
    // as drawn, since which of them it meets would be the order's.
    let bare: Vec<bool> = pairs
        .iter()
        .map(|&(i, j, _)| groups[i].overhang <= POINT_EPS || groups[j].overhang <= POINT_EPS)
        .collect();
    let mut done = vec![false; m];
    for zero in [false, true] {
        let kind: Vec<(usize, usize, f64)> = pairs
            .iter()
            .zip(&bare)
            .filter(|(_, b)| **b == zero)
            .map(|(p, _)| *p)
            .collect();
        let once = |w: usize| kind.iter().filter(|&&(i, j, _)| i == w || j == w).count() == 1;
        let fit: Vec<(usize, usize, f64)> = kind
            .iter()
            .copied()
            .filter(|&(i, j, _)| once(i) && once(j) && !done[i] && !done[j])
            .collect();
        for (i, j, k) in fit {
            groups[i].overhang *= k;
            groups[j].overhang *= k;
            done[i] = true;
            done[j] = true;
        }
    }
}
