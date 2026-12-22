//! The pieces outside the walls built from the fixpoint: what is undecided
//! where, the cells carried round gables and the roof they make.

use super::*;

/// The walls' roof: every wall upright on its wall line until its plane
/// is over it.
pub(super) fn walls_roof(groups: &[Group], lead: &[usize]) -> Result<Roof, RoofError> {
    swept(groups, lead, &vec![true; groups.len()])
}

/// Plan below which a piece left without roof is not looked at: a sliver
/// thinner than `BESIDE_EPS` along a side of one metre.
pub(super) const BARE_EPS: f64 = BESIDE_EPS_SQ;

/// Whether the fixpoint `e` is one the definition leaves undecided and the
/// direct construction refuses (`MODEL-017`, undecided: refused): (a) rule
/// 2 drops a piece of a wall's declared overhang (its Front or Corner zone)
/// that rule 1 keeps; (b) a plane is roofed outside the walls whose run
/// carries it on no wall line, or a Wrap ends square on the end of the
/// run it lies in front of with another surface beyond that is not level
/// with it.
pub(super) fn undecided_here(
    groups: &[Group],
    cs: &[Cell],
    frames: &[Frame],
    carries: &[Vec<(f64, f64)>],
    runs: &[usize],
    e: &[Vec<Poly>],
) -> Result<Option<Refusal>, RoofError> {
    let free = rule_1(cs, e)?;
    for ((c, f), k) in cs.iter().zip(&free).zip(e) {
        if !matches!(c.kind, Kind::Front | Kind::Corner | Kind::Gable) {
            continue;
        }
        let dropped = f.iter().map(area).sum::<f64>() - k.iter().map(area).sum::<f64>();
        if dropped > BARE_EPS {
            return Ok(Some(Refusal::LeftBare));
        }
    }
    let m = groups.len();
    let run_carries = |r: usize| {
        (0..m).any(|g| runs[g] == r && carries[g].iter().any(|&(a, b)| b - a > DRAWN_EPS))
    };
    for (c, k) in cs.iter().zip(e) {
        if c.kind != Kind::Carry && k.iter().any(|x| area(x) > BARE_EPS) && !run_carries(c.run) {
            return Ok(Some(Refusal::NotCarried));
        }
    }
    for (c, k) in cs.iter().zip(e) {
        let (Kind::Wrap(_), Some(t)) = (c.kind, c.into) else {
            continue;
        };
        let ft = &frames[t];
        for (end, beyond) in [(0.0, (t + m - 1) % m), (ft.len, (t + 1) % m)] {
            // Not the end towards the wall whose plane it is, nor a joint
            // within the run.
            if beyond == c.g
                || (runs[beyond] == runs[t] && same_direction(groups[beyond].u, groups[t].u))
            {
                continue;
            }
            let out_dir = if end == 0.0 { -1.0 } else { 1.0 };
            for x in k {
                let n = x.len();
                crate::work::tick(n * cs.len());
                for j in 0..n {
                    let (p, q) = (x[j].0, x[(j + 1) % n].0);
                    if (ft.s(p) - end).abs() > POINT_EPS_X16
                        || (ft.s(q) - end).abs() > POINT_EPS_X16
                        || (q - p).len() <= BESIDE_EPS
                    {
                        continue;
                    }
                    let mid = (p + q) * 0.5;
                    let past = mid + ft.u * (out_dir * 4.0 * BESIDE_EPS);
                    let z = c.plane.at(mid);
                    let mut level = false;
                    let mut other = false;
                    for (o, ko) in cs.iter().zip(e) {
                        if !ko
                            .iter()
                            .any(|y| matches!(locate_poly(y, past), Where::Inside))
                        {
                            continue;
                        }
                        if (o.plane.at(mid) - z).abs() <= SURFACE_EPS {
                            level = true;
                        } else {
                            other = true;
                        }
                    }
                    if other && !level {
                        return Ok(Some(Refusal::NotCarried));
                    }
                }
            }
        }
    }
    Ok(None)
}

pub(super) fn locate_poly(x: &Poly, p: V2) -> Where {
    locate(&x.iter().map(|(q, _)| *q).collect::<Vec<_>>(), p)
}

/// The pieces outside the walls of an in-scope roof: (group lead wall,
/// segment, plan) for each convex piece.
pub(in crate::roof) fn pieces_of(
    groups: &[Group],
    lead: &[usize],
) -> Result<(Roof, Vec<Piece>), RoofError> {
    let (w, pieces, _, _) = built(groups, lead)?;
    Ok((w, pieces))
}

pub(super) type Built = (Roof, Vec<Piece>, Vec<(Piece, f64)>, Option<Refusal>);

/// The walls' roof, the pieces outside the walls and the bands carried
/// over the walls' roof and its continuation in front of a gable, with the
/// eave of the wall whose band each is.
pub(super) fn built(groups: &[Group], lead: &[usize]) -> Result<Built, RoofError> {
    let w = walls_roof(groups, lead)?;
    let runs = runs_of(groups);
    let mut cs = cells(groups, &runs);
    let gables = gable_cells(groups, &w, &runs)?;
    cs.extend(gables);
    let bands = carry_cells(groups, &w, &runs, &cs)?;
    cs.extend(bands);
    let frames: Vec<Frame> = groups.iter().map(Frame::of).collect();
    let carries = carried(groups, &w);
    let mut e = fixpoint(&cs, &frames, &carries)?;
    let held = undecided_here(groups, &cs, &frames, &carries, &runs, &e)?;
    // The carried bands, each part once where bands of one plane as drawn
    // are carried over it from both sides.
    let mut carried_out: Vec<(Piece, f64)> = Vec::new();
    for (c, ps) in cs.iter().zip(e.iter_mut()) {
        if c.kind != Kind::Carry {
            continue;
        }
        for p in std::mem::take(ps) {
            let mut rest = vec![p];
            for ((_, _, _, plane, q), _) in &carried_out {
                if one_as_drawn(plane, &c.plane) {
                    crate::work::tick(rest.len());
                    rest = rest.iter().flat_map(|r| cut_out(r, q)).collect();
                }
            }
            for r in rest {
                if area(&r) > POINT_EPS_SQ {
                    carried_out.push(((c.g, c.seg, c.slope, c.plane, r), c.over_e));
                }
            }
        }
    }
    Ok((w, once_per_plane(&cs, e), carried_out, held))
}

/// The kept pieces, where pieces of planes that are one as drawn lie over
/// each other, as one surface (`MODEL-017` rule 1, `MODEL-013`): a piece
/// keeps only what no piece before it of that plane has, Fronts before
/// Corner zones before Wraps.
pub(super) fn once_per_plane(cs: &[Cell], e: Vec<Vec<Poly>>) -> Vec<Piece> {
    let rank = |k: Kind| match k {
        Kind::Front => 0,
        Kind::Corner => 1,
        Kind::Gable => 2,
        Kind::Wrap(_) => 3,
        Kind::Carry => 4,
    };
    let mut order: Vec<usize> = (0..cs.len()).collect();
    order.sort_by_key(|&i| (rank(cs[i].kind), cs[i].g, i));
    let mut e: Vec<Option<Vec<Poly>>> = e.into_iter().map(Some).collect();
    let mut out: Vec<Piece> = Vec::new();
    for i in order {
        let c = &cs[i];
        for p in e[i].take().unwrap_or_default() {
            let mut rest = vec![p];
            for (g, _, _, plane, q) in &out {
                if *g == c.g || !one_as_drawn(plane, &c.plane) {
                    continue;
                }
                crate::work::tick(rest.len());
                rest = rest.iter().flat_map(|r| cut_out(r, q)).collect();
                if rest.is_empty() {
                    break;
                }
            }
            for r in rest {
                if area(&r) > POINT_EPS_SQ {
                    out.push((c.g, c.seg, c.slope, c.plane, r));
                }
            }
        }
    }
    out
}

/// The faces of the walls' roof as convex pieces: plane, plan and the eave
/// of their wall.
pub(super) fn below_faces(
    groups: &[Group],
    w: &Roof,
) -> Result<Vec<(Plane, Poly, f64, usize)>, RoofError> {
    let eave_of = |label: usize| {
        groups
            .iter()
            .find(|g| w.lead.get(g.lead).copied().unwrap_or(g.lead) == label)
            .and_then(|g| g.profile.first_knot())
            .unwrap_or(f64::NAN)
    };
    let mut below: Vec<(Plane, Poly, f64, usize)> = Vec::new();
    for f in &w.faces {
        let Some(pl) = Plane::of(&f.polygon) else {
            continue;
        };
        let e = eave_of(f.wall);
        let plan: Vec<V2> = f.polygon.iter().map(|p| V2::new(p[0], p[1])).collect();
        crate::work::tick(plan.len());
        for t in triangles(&plan, |_| Tag::Inner)? {
            below.push((pl, t, e, f.wall));
        }
    }
    Ok(below)
}

/// The eave band of a wall carried past its end where that end is not an
/// outside corner (`MODEL-017`): the lower end of the faces of the walls'
/// roof `w` of its planes, going on over the upright step on its wall line
/// past the wall's end ([`stretches`]), square to that line as far as its
/// eave line, over the lower roof there where it lies above it: every face
/// of `w` and the pieces `outside` in front of a gable or of a wall that
/// stands in the band ([`stands_in`]). Candidates of the wall's run, joined
/// like its Front (rule 2), also across those stretches. Over the band are
/// the planes over it in front of its wall, its own and those of its
/// neighbours round an outside corner, each where it is the lowest of them,
/// as in front of the wall; the band ends where it meets the roof below it
/// (the valley), and that roof stays under it.
pub(super) fn carry_cells(
    groups: &[Group],
    w: &Roof,
    runs: &[usize],
    outside: &[Cell],
) -> Result<Vec<Cell>, RoofError> {
    let m = groups.len();
    let frames: Vec<Frame> = groups.iter().map(Frame::of).collect();
    let bs: Vec<Vec<Band>> = groups
        .iter()
        .zip(&frames)
        .map(|(g, f)| bands(g, f))
        .collect();
    let below = below_faces(groups, w)?;
    let mut out: Vec<Cell> = Vec::new();
    for i in 0..m {
        let g = &groups[i];
        let v = g.overhang;
        if v <= POINT_EPS {
            continue;
        }
        let f = &frames[i];
        let (h, k) = ((i + m - 1) % m, (i + 1) % m);
        // The planes over the band: its own and those that wrap into it.
        let mut over: Vec<(usize, Band)> = bs[i].iter().map(|b| (i, *b)).collect();
        if convex(&groups[h], g) {
            over.extend(bs[h].iter().map(|b| (h, *b)));
        }
        if convex(g, &groups[k]) && k != h {
            over.extend(bs[k].iter().map(|b| (k, *b)));
        }
        for at_end in [false, true] {
            if (at_end && convex(g, &groups[k])) || (!at_end && convex(&groups[h], g)) {
                continue;
            }
            let behind = stretches(f, at_end, &frames, &over, &below);
            if behind.is_empty() {
                continue;
            }
            // How far past the end a piece of roof reaches that lies in the
            // band there, nearest and farthest.
            let span = |t: &Poly| -> Option<(f64, f64)> {
                let (mut s0, mut s1) = (f64::INFINITY, f64::NEG_INFINITY);
                let (mut d0, mut d1) = (f64::INFINITY, f64::NEG_INFINITY);
                for &(p, _) in t {
                    let s = if at_end { f.s(p) - f.len } else { -f.s(p) };
                    (s0, s1) = (s0.min(s), s1.max(s));
                    (d0, d1) = (d0.min(f.d(p)), d1.max(f.d(p)));
                }
                (s1 > POINT_EPS && d0 < -POINT_EPS && d1 > -v + POINT_EPS).then_some((s0, s1))
            };
            // Of the roof there: plane, plan, span.
            crate::work::tick(below.len() + outside.len());
            let mut near: Vec<(&Plane, &Poly, (f64, f64))> = below
                .iter()
                .filter_map(|(pl, t, _, _)| Some((pl, t, span(t)?)))
                .collect();
            // The bands' own planes in front of other walls.
            let mut own: Vec<(&Plane, &Poly)> = Vec::new();
            for c in outside {
                let under = c.kind == Kind::Gable || stands_in(c, f, v, at_end, &frames);
                let same = over.iter().any(|(_, b)| one_as_drawn(&c.plane, &b.plane));
                if !(under || same) {
                    continue;
                }
                for x in &c.pieces {
                    match span(x) {
                        Some(at) if under => near.push((&c.plane, x, at)),
                        Some(_) => own.push((&c.plane, x)),
                        None => {}
                    }
                }
            }
            // Only as far as they lie along the band without a gap.
            near.sort_by(|a, b| a.2.0.total_cmp(&b.2.0));
            let mut far = POINT_EPS;
            let ends = near.iter().position(|x| {
                let gap = x.2.0 > far + BESIDE_EPS;
                far = far.max(x.2.1);
                gap
            });
            near.truncate(ends.unwrap_or(near.len()));
            near.retain(|x| behind.iter().any(|&(a, b)| x.2.0 < b && x.2.1 > a));
            if near.is_empty() {
                continue;
            }
            // The band square in front of each stretch.
            let fronts: Vec<Poly> = behind
                .iter()
                .map(|&(a, b)| match at_end {
                    true => f.rect(f.len + a, f.len + b, -v, 0.0),
                    false => f.rect(-b, -a, -v, 0.0),
                })
                .collect();
            for &(o, band) in &over {
                let mut base: Vec<Poly> = Vec::with_capacity(fronts.len());
                for past in &fronts {
                    let mut part = vec![in_band(&frames[o], &band, past)];
                    if part[0].is_empty() {
                        continue;
                    }
                    // The lowest of the planes over the band.
                    for &(q, other) in &over {
                        if q == o {
                            continue;
                        }
                        let within = in_band(&frames[q], &other, past);
                        if !within.is_empty() {
                            part = less_where_above(part, &within, &band.plane, &other.plane);
                        }
                    }
                    base.append(&mut part);
                }
                // Over every face of the lower roof it lies above, each part
                // once; where the band is that roof's own plane it is no
                // band carried over it.
                if base.is_empty() {
                    continue;
                }
                for (pl, t) in near.iter().map(|x| (x.0, x.1)).chain(own.iter().copied()) {
                    if one_as_drawn(pl, &band.plane) {
                        crate::work::tick(base.len());
                        base = base.iter().flat_map(|x| cut_out(x, t)).collect();
                    }
                }
                let mut cand: Vec<Poly> = Vec::new();
                let mut rest = base;
                for &(pl, t, _) in &near {
                    crate::work::tick(rest.len());
                    let mut next = Vec::with_capacity(rest.len());
                    for x in rest {
                        let y = common(&x, t);
                        let y = if area(&y) <= POINT_EPS_SQ {
                            y
                        } else {
                            above(&y, &band.plane, pl)
                        };
                        if area(&y) <= POINT_EPS_SQ {
                            next.push(x);
                            continue;
                        }
                        next.extend(cut_out(&x, &y));
                        cand.push(y);
                    }
                    rest = next;
                    if rest.is_empty() || cand.len() > MAX_PIECES {
                        break;
                    }
                }
                if cand.len() > MAX_PIECES {
                    return Err(RoofError::NotCovered(Refusal::TooMany));
                }
                if cand.is_empty() {
                    continue;
                }
                // The sides on the band's wall line, past its end, of the
                // faces of the walls' roof of its plane.
                let joined_to: Vec<Poly> = below
                    .iter()
                    .filter(|(pl, _, _, _)| one_as_drawn(pl, &band.plane))
                    .filter_map(|(_, t, _, _)| side_on_line(f, t))
                    .filter(|&(p, q)| {
                        let (a, b) = past_end(f, at_end, p, q);
                        behind.iter().any(|&(x, y)| a.max(x) < b.min(y))
                    })
                    .map(|(p, q)| vec![(p, Tag::Inner), (q, Tag::Inner)])
                    .collect();
                out.push(Cell {
                    g: o,
                    seg: band.seg,
                    slope: band.slope,
                    plane: band.plane,
                    e: groups[o].profile.first_knot().unwrap_or(f64::NAN),
                    over_e: g.profile.first_knot().unwrap_or(f64::NAN),
                    kind: Kind::Carry,
                    bbox: poly_bounds(&cand),
                    pieces: cand,
                    run: runs[o],
                    joined_to,
                    into: None,
                });
            }
        }
    }
    Ok(out)
}

/// The side of the convex `t`, a piece of a face of the walls' roof, on the
/// wall line of frame `f`, where `t` lies just inside that line.
fn side_on_line(f: &Frame, t: &Poly) -> Option<(V2, V2)> {
    let n = t.len();
    if f.d(mean(t)) <= 0.0 {
        return None;
    }
    (0..n)
        .map(|j| (t[j].0, t[(j + 1) % n].0))
        .find(|&(p, q)| f.d(p).abs() <= POINT_EPS_X16 && f.d(q).abs() <= POINT_EPS_X16)
}

/// How far past the end of the wall of frame `f` the points `p` and `q` lie
/// along it, the nearer first.
fn past_end(f: &Frame, at_end: bool, p: V2, q: V2) -> (f64, f64) {
    let past = |p: V2| if at_end { f.s(p) - f.len } else { -f.s(p) };
    (past(p).min(past(q)), past(p).max(past(q)))
}

/// The stretches of the wall line of frame `f` past the wall's end (as
/// distances from it) just inside which the walls' roof `below` has one of
/// the planes `over` the wall's band, each longer than `DRAWN_EPS`: what
/// stands behind the band carried there, and so how wide it is
/// (`MODEL-017`). Up to the next wall on that line, whose overhang is its
/// own.
fn stretches(
    f: &Frame,
    at_end: bool,
    frames: &[Frame],
    over: &[(usize, Band)],
    below: &[(Plane, Poly, f64, usize)],
) -> Vec<(f64, f64)> {
    crate::work::tick(below.len() + frames.len());
    let next = frames
        .iter()
        .map(|o| (o.at(0.0, 0.0), o.at(o.len, 0.0)))
        .filter(|&(p, q)| f.d(p).abs() <= POINT_EPS_X16 && f.d(q).abs() <= POINT_EPS_X16)
        .map(|(p, q)| past_end(f, at_end, p, q).0)
        .filter(|&a| a >= -POINT_EPS_X16)
        .fold(f64::INFINITY, f64::min);
    let mut on: Vec<(f64, f64)> = below
        .iter()
        .filter_map(|(pl, t, _, _)| {
            let (p, q) = side_on_line(f, t)?;
            let (a, b) = past_end(f, at_end, p, q);
            let (a, b) = (a.max(0.0), b.min(next));
            (b > a && over.iter().any(|(_, x)| one_as_drawn(pl, &x.plane))).then_some((a, b))
        })
        .collect();
    on.sort_by(|x, y| x.0.total_cmp(&y.0));
    let mut out: Vec<(f64, f64)> = Vec::new();
    for (a, b) in on {
        match out.last_mut() {
            Some(last) if a <= last.1 + POINT_EPS_X16 => last.1 = last.1.max(b),
            _ => out.push((a, b)),
        }
    }
    out.retain(|(a, b)| b - a > DRAWN_EPS);
    out
}

/// Whether the piece `c` outside the walls lies in front of a wall that
/// stands in the band of the wall of frame `f` with overhang `v`, past that
/// wall's end: a wall of the lower roof under the band, such as the side or
/// the front of a wing (`MODEL-017`). In front of a wall on the band's wall
/// line or behind it no lower roof lies under the band.
fn stands_in(c: &Cell, f: &Frame, v: f64, at_end: bool, frames: &[Frame]) -> bool {
    let m = frames.len();
    let stands = |g: usize| {
        let (a, b) = (frames[g].at(0.0, 0.0), frames[g].at(frames[g].len, 0.0));
        let past = |p: V2| if at_end { f.s(p) - f.len } else { -f.s(p) };
        let (sa, sb) = (past(a), past(b));
        let (da, db) = (f.d(a), f.d(b));
        sa.max(sb) > -POINT_EPS && da.min(db) < -DRAWN_EPS && da.max(db) > -v + DRAWN_EPS
    };
    match (c.kind, c.into) {
        (Kind::Wrap(_), Some(t)) => stands(t),
        // Between its wall and the neighbour round the corner it lies at.
        (Kind::Corner, _) => {
            let past_end = c
                .pieces
                .first()
                .is_some_and(|x| frames[c.g].s(mean(x)) > 0.5 * frames[c.g].len);
            stands(c.g) || stands((c.g + if past_end { 1 } else { m - 1 }) % m)
        }
        _ => stands(c.g),
    }
}

/// The candidates in front of each gable with an overhang (`MODEL-017`, in
/// front of a gable): every face of the walls' roof `w` with a side on the
/// gable's wall line longer than `DRAWN_EPS` goes on over the gable's Front
/// as the same plane, between the straight continuations of the two sides
/// of the face that bound that side, joined to it across the side. A face
/// whose side there is no longer than `DRAWN_EPS` does not go on: its
/// neighbour on the wall line takes its width, to the gable's end where it
/// lies at an end, and to the line where the two neighbours are level (or
/// square at its middle) between two (as the oracle's `Strip`). Rule 1 asks
/// them with the eave of the wall whose plane they are.
pub(super) fn gable_cells(
    groups: &[Group],
    w: &Roof,
    runs: &[usize],
) -> Result<Vec<Cell>, RoofError> {
    /// A face's side on the gable's wall line, from `s` `lo` to `hi`, and
    /// the lines bounding its piece in front: each a point on the wall
    /// line and one on the eave line.
    struct Chain {
        o: usize,
        band: Band,
        side: (V2, V2),
        lo: f64,
        hi: f64,
        lo_line: Option<(V2, V2)>,
        hi_line: Option<(V2, V2)>,
    }
    let frames: Vec<Frame> = groups.iter().map(Frame::of).collect();
    let label = |g: &Group| w.lead.get(g.lead).copied().unwrap_or(g.lead);
    let on = |f: &Frame, p: V2| f.d(p).abs() <= POINT_EPS_X16;
    let mut out: Vec<Cell> = Vec::new();
    for (i, g) in groups.iter().enumerate() {
        let v = g.overhang;
        if planed(g) || v <= POINT_EPS {
            continue;
        }
        let f = &frames[i];
        let mut chains: Vec<Chain> = Vec::new();
        for face in &w.faces {
            let plan: Vec<V2> = face.polygon.iter().map(|p| V2::new(p[0], p[1])).collect();
            let n = plan.len();
            crate::work::tick(n);
            if n < 3 || plan.iter().all(|&p| !on(f, p)) {
                continue;
            }
            let Some(fp) = Plane::of(&face.polygon) else {
                continue;
            };
            // The wall and profile segment whose plane the face is.
            let Some((o, band)) = groups.iter().enumerate().find_map(|(o, go)| {
                (planed(go) && label(go) == face.wall)
                    .then(|| bands(go, &frames[o]))
                    .and_then(|bs| bs.into_iter().find(|b| one_as_drawn(&b.plane, &fp)))
                    .map(|b| (o, b))
            }) else {
                return Err(RoofError::NotCovered(Refusal::GableUndecided));
            };
            // Maximal chains of the face's sides on the wall line.
            let side_on = |k: usize| on(f, plan[k]) && on(f, plan[(k + 1) % n]);
            let Some(off) = (0..n).find(|&k| !side_on(k)) else {
                continue;
            };
            let mut k = 0;
            while k < n {
                let first = (off + 1 + k) % n;
                if !side_on(first) {
                    k += 1;
                    continue;
                }
                let mut len = 0;
                while len < n && side_on((first + len) % n) {
                    len += 1;
                }
                k += len;
                let (p, q) = (plan[first], plan[(first + len) % n]);
                let (sp, sq) = (f.s(p), f.s(q));
                let (lo, hi) = (sp.min(sq).max(0.0), sp.max(sq).min(f.len));
                if hi - lo <= POINT_EPS {
                    continue;
                }
                // The face's sides that bound it, continued past the wall
                // line to the eave line `d = -v`; a face too narrow to go
                // on needs none.
                let prev = plan[(first + n - 1) % n];
                let next = plan[(first + len + 1) % n];
                let reach = |from: V2, at: V2| -> Option<V2> {
                    let dir = at - from;
                    let dd = f.d(at + dir) - f.d(at);
                    (dd < -PARALLEL_EPS * dir.len().max(1.0))
                        .then(|| at + dir * ((-v - f.d(at)) / dd))
                };
                let lines = match (reach(prev, p), reach(next, q)) {
                    (Some(p2), Some(q2)) => Some(((p, p2), (q, q2))),
                    _ if hi - lo <= DRAWN_EPS => None,
                    _ => return Err(RoofError::NotCovered(Refusal::GableUndecided)),
                };
                let (lo_line, hi_line) = match lines {
                    Some((pl, ql)) if sp <= sq => (Some(pl), Some(ql)),
                    Some((pl, ql)) => (Some(ql), Some(pl)),
                    None => (None, None),
                };
                chains.push(Chain {
                    o,
                    band,
                    side: (p, q),
                    lo,
                    hi,
                    lo_line,
                    hi_line,
                });
            }
        }
        chains.sort_by(|a, b| a.lo.total_cmp(&b.lo));
        // The faces too narrow to go on, narrowest first: their neighbours
        // take their width. One at an end of the gable of the plane of the
        // eave wall round that corner goes on into that wall's Corner
        // piece, its neighbour across the end.
        let square = |s: f64| Some((f.at(s, 0.0), f.at(s, -v)));
        let touch = |a: f64, b: f64| (a - b).abs() <= POINT_EPS_X16;
        let m = groups.len();
        let into_corner = |c: &Chain| {
            c.lo_line.is_some()
                && ((touch(c.hi, f.len) && c.o == (i + 1) % m)
                    || (touch(c.lo, 0.0) && c.o == (i + m - 1) % m))
        };
        let mut kept: Vec<Chain> = Vec::new();
        while let Some(k) = (0..chains.len())
            .filter(|&k| chains[k].hi - chains[k].lo <= DRAWN_EPS)
            .min_by(|&a, &b| {
                (chains[a].hi - chains[a].lo).total_cmp(&(chains[b].hi - chains[b].lo))
            })
        {
            crate::work::tick(chains.len());
            let c = chains.remove(k);
            if into_corner(&c) {
                kept.push(c);
                continue;
            }
            let before = k.checked_sub(1).filter(|&x| touch(chains[x].hi, c.lo));
            let after = (k < chains.len() && touch(chains[k].lo, c.hi)).then_some(k);
            match (before, after) {
                (None, None) => {}
                (Some(a), None) => {
                    chains[a].hi = c.hi;
                    chains[a].hi_line = square(c.hi);
                }
                (None, Some(b)) => {
                    chains[b].lo = c.lo;
                    chains[b].lo_line = square(c.lo);
                }
                (Some(a), Some(b)) => {
                    let mid = 0.5 * (c.lo + c.hi);
                    let (pa, pb) = (chains[a].band.plane, chains[b].band.plane);
                    // Where the two planes are level on the wall line and
                    // on the eave line, if near the face that went.
                    let level = |d: f64| {
                        let (x0, x1) = (f.at(0.0, d), f.at(1.0, d));
                        let (y0, y1) = (pa.at(x0) - pb.at(x0), pa.at(x1) - pb.at(x1));
                        let t = y0 / (y0 - y1);
                        t.is_finite().then_some(t)
                    };
                    let line = match (level(0.0), level(-v)) {
                        (Some(s0), Some(s1))
                            if !one_as_drawn(&pa, &pb)
                                && s0 >= c.lo - DRAWN_EPS
                                && s0 <= c.hi + DRAWN_EPS =>
                        {
                            (f.at(s0, 0.0), f.at(s1, -v))
                        }
                        _ => (f.at(mid, 0.0), f.at(mid, -v)),
                    };
                    let s0 = f.s(line.0);
                    chains[a].hi = s0;
                    chains[a].hi_line = Some(line);
                    chains[b].lo = s0;
                    chains[b].lo_line = Some(line);
                }
            }
        }
        for c in chains.into_iter().chain(kept) {
            let (Some((p, p2)), Some((q, q2))) = (c.lo_line, c.hi_line) else {
                return Err(RoofError::NotCovered(Refusal::GableUndecided));
            };
            let inside = |x: V2| f.s(x) >= -POINT_EPS_X16 && f.s(x) <= f.len + POINT_EPS_X16;
            if f.s(p2) >= f.s(q2) || !inside(p2) || !inside(q2) {
                return Err(RoofError::NotCovered(Refusal::GableUndecided));
            }
            let mut quad: Poly = [p, q, q2, p2].iter().map(|&x| (x, Tag::Inner)).collect();
            if signed_area(&quad.iter().map(|x| x.0).collect::<Vec<_>>()) < 0.0 {
                quad.reverse();
            }
            let quad = f.s_at_most(&f.s_at_least(&quad, 0.0), f.len);
            if area(&quad) <= POINT_EPS_SQ {
                continue;
            }
            let (o, band) = (c.o, c.band);
            out.push(Cell {
                g: o,
                seg: band.seg,
                slope: band.slope,
                plane: band.plane,
                e: groups[o].profile.first_knot().unwrap_or(f64::NAN),
                over_e: groups[o].profile.first_knot().unwrap_or(f64::NAN),
                kind: Kind::Gable,
                bbox: poly_bounds(std::slice::from_ref(&quad)),
                pieces: vec![quad],
                run: runs[o],
                joined_to: vec![vec![(c.side.0, Tag::Inner), (c.side.1, Tag::Inner)]],
                into: None,
            });
        }
    }
    Ok(out)
}
