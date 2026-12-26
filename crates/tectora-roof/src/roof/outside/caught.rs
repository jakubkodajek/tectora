//! Two walls in line, the plane of one caught up by the other's behind the
//! wall line (`MODEL-008`), round the outside corner beyond them.

use super::*;

/// A face behind a neighbour's wall line: the wall and band of its plane, its
/// side on that line, and how far behind the wall at the corner it is the roof;
/// the last of them has no end.
pub(super) struct Later {
    o: usize,
    band: Band,
    side: (V2, V2),
    from: f64,
    to: Option<f64>,
}

/// The planes of `later_planes` that go on round one outside corner: of the wall
/// at the corner and the neighbour in front of which they come to lie.
pub(super) struct CaughtUp {
    i: usize,
    t: usize,
    later: Vec<Later>,
}

/// Where the plane of a wall that goes round an outside corner (a Wrap of `cs`)
/// was caught up behind the neighbour's wall line by one of a wall in its line
/// (`MODEL-008`).
pub(super) fn caught_up(
    groups: &[Group],
    w: &Roof,
    cs: &[Cell],
) -> Result<Vec<CaughtUp>, RoofError> {
    let frames: Vec<Frame> = groups.iter().map(Frame::of).collect();
    let mut wraps: Vec<(usize, usize)> = (cs.iter())
        .filter(|c| matches!(c.kind, Kind::Wrap(_)))
        .filter_map(|c| c.into.map(|t| (c.g, t)))
        .collect();
    wraps.dedup();
    let mut out = Vec::new();
    for (i, t) in wraps {
        let later = later_planes(groups, &frames, w, (i, t))?;
        if !later.is_empty() {
            out.push(CaughtUp { i, t, later });
        }
    }
    Ok(out)
}

/// How far behind the wall `i` its plane goes in front of the wall `t`, where
/// another caught it up.
pub(super) fn ends_at(rounds: &[CaughtUp], i: usize, t: usize) -> Option<f64> {
    let at = rounds.iter().find(|r| (r.i, r.t) == (i, t))?;
    at.later.first().map(|x| x.from)
}

/// In front of the neighbour the roof goes on from the one behind it: each of
/// the planes of `rounds` as far behind the wall at the corner as on the wall
/// line, where it is lower than the neighbour's. For every wall the walls whose
/// planes so come to lie in front of it.
pub(super) fn go_on_round(
    groups: &[Group],
    runs: &[usize],
    rounds: &[CaughtUp],
    cs: &mut Vec<Cell>,
) -> Vec<Vec<usize>> {
    let frames: Vec<Frame> = groups.iter().map(Frame::of).collect();
    let mut over = vec![Vec::new(); groups.len()];
    for CaughtUp { i, t, later } in rounds {
        let (t, g, f, fi) = (*t, &groups[*t], &frames[*t], &frames[*i]);
        let strip = f.rect(0.0, f.len, -g.overhang, 0.0);
        let mut new: Vec<Cell> = Vec::new();
        for x in later {
            let mut part = fi.d_at_least(&strip, x.from);
            if let Some(to) = x.to {
                part = fi.d_at_most(&part, to);
            }
            let mine = in_band(&frames[x.o], &x.band, &part);
            if mine.is_empty() {
                continue;
            }
            let mut pieces = vec![mine.clone()];
            for b in bands(g, f) {
                let within = in_band(f, &b, &strip);
                if !within.is_empty() {
                    pieces = less_where_above(pieces, &within, &x.band.plane, &b.plane);
                }
            }
            pieces.retain(|x| area(x) > POINT_EPS_SQ);
            if pieces.is_empty() {
                continue;
            }
            for c in cs.iter_mut().filter(|c| c.kind == Kind::Front && c.g == t) {
                let own = std::mem::take(&mut c.pieces);
                c.pieces = less_where_above(own, &mine, &c.plane, &x.band.plane);
            }
            let eave = |g: usize| groups[g].profile.first_knot().unwrap_or(f64::NAN);
            new.push(Cell {
                g: x.o,
                seg: x.band.seg,
                slope: x.band.slope,
                plane: x.band.plane,
                e: eave(x.o),
                over_e: eave(t),
                kind: Kind::Pass,
                bbox: poly_bounds(&pieces),
                pieces,
                run: runs[x.o],
                joined_to: vec![vec![(x.side.0, Tag::Inner), (x.side.1, Tag::Inner)]],
                into: Some(t),
            });
            if !over[t].contains(&x.o) {
                over[t].push(x.o);
            }
        }
        // Over a plane that comes round the run's other corner the lower of the
        // two is the roof, as of two Wraps.
        for c in cs.iter_mut().filter(|c| c.into == Some(t) && c.g != *i) {
            let there = c.pieces.clone();
            for x in &mut new {
                for y in &x.pieces {
                    let own = std::mem::take(&mut c.pieces);
                    c.pieces = less_where_above(own, y, &c.plane, &x.plane);
                }
                for y in &there {
                    let own = std::mem::take(&mut x.pieces);
                    x.pieces = less_where_above(own, y, &x.plane, &c.plane);
                }
            }
        }
        cs.extend(new);
    }
    for c in cs.iter_mut() {
        c.pieces.retain(|x| area(x) > POINT_EPS_SQ);
    }
    cs.retain(|c| !c.pieces.is_empty());
    over
}

/// The faces of the walls' roof `w` behind the wall `t`, one after the other
/// from its corner with the wall `i` and level where they meet, of walls that
/// look the same way as `i`: those from where a plane not `i`'s is the lower. The
/// last of them goes on as far as its plane does.
fn later_planes(
    groups: &[Group],
    frames: &[Frame],
    w: &Roof,
    (i, t): (usize, usize),
) -> Result<Vec<Later>, RoofError> {
    let (f, fi) = (&frames[t], &frames[i]);
    let from_start = fi.d(f.at(0.0, 0.0)) < fi.d(f.at(f.len, 0.0));
    let mut chains = chains_on(groups, frames, w, t)?;
    let ends = |c: &Chain| match from_start {
        true => (c.lo, c.hi),
        false => (c.hi, c.lo),
    };
    chains.sort_by(|a, b| {
        let (a, b) = (ends(a).0, ends(b).0);
        if from_start {
            a.total_cmp(&b)
        } else {
            b.total_cmp(&a)
        }
    });
    let own = bands(&groups[i], fi);
    let mut out: Vec<Later> = Vec::new();
    let mut last: Option<(usize, Plane, f64)> = None;
    for c in chains {
        let (near, far) = ends(&c);
        if !same_direction(groups[c.o].u, groups[i].u) {
            break;
        }
        let its_own = own.iter().any(|b| one_as_drawn(&b.plane, &c.band.plane));
        if let Some((o, plane, end)) = last {
            let (at, mid) = (f.at(near, 0.0), f.at(0.5 * (near + far), 0.0));
            let on = (near - end).abs() <= POINT_EPS_X16
                && (plane.at(at) - c.band.plane.at(at)).abs() <= SURFACE_EPS;
            // Another wall's plane caught this one up only where it is the lower
            // beyond; one that stands ahead of it is another matter.
            if !on || o != c.o && plane.at(mid) < c.band.plane.at(mid) {
                break;
            }
        }
        last = Some((c.o, c.band.plane, far));
        if its_own && out.is_empty() {
            continue;
        }
        let from = fi.d(f.at(near, 0.0));
        if let Some(x) = out.last_mut() {
            x.to = Some(from);
        }
        out.push(Later {
            o: c.o,
            band: c.band,
            side: c.side,
            from,
            to: None,
        });
    }
    Ok(out)
}
