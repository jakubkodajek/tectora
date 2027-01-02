//! The roof in front of a gable: the faces of the walls' roof on its wall
//! line gone on with to its eave line (MODEL-017).

use super::*;

/// A face's side on the gable's wall line, from `s` `lo` to `hi`, and
/// the lines bounding its piece in front: each a point on the wall
/// line and one on the eave line.
pub(super) struct Chain {
    pub(super) o: usize,
    pub(super) band: Band,
    pub(super) side: (V2, V2),
    pub(super) lo: f64,
    pub(super) hi: f64,
    lo_line: Option<(V2, V2)>,
    hi_line: Option<(V2, V2)>,
}

/// A piece in front of a gable: the wall and band of its plane, where it
/// lies, and the sides on the gable's wall line it is joined across.
type InFront = (usize, Band, Vec<Poly>, Vec<Poly>);

/// The faces on a gable's wall line gone on with to its eave line, each
/// between the straight continuations of the lines that bound it; `None`
/// where two of those cross in front of the gable, one leaves it through
/// an end, two faces beside each other end on the wall line in one point
/// with lines that go on apart (a third line ends there too: the line
/// between the two is none of theirs), or a wall's pitch break lies in
/// between: its plane is not one there (`MODEL-006`).
fn straight(frames: &[Frame], i: usize, v: f64, chains: &[Chain]) -> Option<Vec<InFront>> {
    let f = &frames[i];
    let inside = |x: V2| f.s(x) >= -POINT_EPS_X16 && f.s(x) <= f.len + POINT_EPS_X16;
    debug_assert!(v > 0.0);
    let parted = |x: &[Chain]| match (x[0].hi_line, x[1].lo_line) {
        (Some((p, p2)), Some((q, q2))) => {
            same_point(p, q) && (f.s(p2) - f.s(q2)).abs() > POINT_EPS_X16
        }
        _ => false,
    };
    if chains.windows(2).any(parted) {
        return None;
    }
    chains
        .iter()
        .map(|c| {
            let ((p, p2), (q, q2)) = (c.lo_line?, c.hi_line?);
            if f.s(q2) - f.s(p2) <= POINT_EPS_X16 || !inside(p2) || !inside(q2) {
                return None;
            }
            let on_its_segment = |x: V2| {
                let d = frames[c.o].d(x);
                d >= c.band.lo - POINT_EPS_X16 && d <= c.band.hi + POINT_EPS_X16
            };
            if ![p, q, q2, p2].into_iter().all(on_its_segment) {
                return None;
            }
            let mut quad: Poly = [p, q, q2, p2].iter().map(|&x| (x, Tag::Inner)).collect();
            if signed_area(&quad.iter().map(|x| x.0).collect::<Vec<_>>()) < 0.0 {
                quad.reverse();
            }
            let quad = f.s_at_most(&f.s_at_least(&quad, 0.0), f.len);
            let side = vec![(c.side.0, Tag::Inner), (c.side.1, Tag::Inner)];
            Some((c.o, c.band, vec![quad], vec![side]))
        })
        .collect()
}

/// Whether the faces on the wall line of the gable `f` leave the roof in front
/// of it open: the line that bounds the first or the last of them runs in from
/// the gable's end, and what lies beyond it is the plane of a face with no side
/// on the wall line; or the two lines that bound the faces of one wall meet on the
/// eave line, where they cross as much as they do not (`MODEL-017`).
fn left_open(f: &Frame, chains: &[Chain]) -> [bool; 2] {
    let end = |line: Option<(V2, V2)>| line.map(|(_, to)| f.s(to));
    let from = chains.first().and_then(|c| end(c.lo_line));
    let to = chains.last().and_then(|c| end(c.hi_line));
    let meet = |of_one_wall: &[Chain]| {
        let (a, b) = (&of_one_wall[0], &of_one_wall[of_one_wall.len() - 1]);
        (end(a.lo_line).zip(end(b.hi_line))).is_some_and(|(a, b)| (a - b).abs() <= POINT_EPS_X16)
    };
    let runs_in =
        from.is_some_and(|s| s > POINT_EPS_X16) || to.is_some_and(|s| s < f.len - POINT_EPS_X16);
    [runs_in, chains.chunk_by(|a, b| a.o == b.o).any(meet)]
}

/// Each face on the wall line of the gable `f` as far as its own two lines and
/// its own profile segment go, no farther: what is certain in front of a gable
/// that is [`left_open`], to compare the sweeps' roof with.
fn within_its_lines(frames: &[Frame], i: usize, v: f64, chains: &[Chain]) -> Vec<InFront> {
    let f = &frames[i];
    // The normal of a line towards the gable's end.
    let onward = |(from, to): (V2, V2)| {
        let n = (to - from).left();
        if n.dot(f.u) < 0.0 { -n } else { n }
    };
    (chains.iter())
        .filter_map(|c| {
            let (lo, hi) = (c.lo_line?, c.hi_line?);
            let (nl, nh) = (onward(lo), onward(hi));
            let x = clip(&f.rect(0.0, f.len, -v, 0.0), -nl, -nl.dot(lo.0), Tag::Inner);
            let x = clip(&x, nh, nh.dot(hi.0), Tag::Inner);
            let side = vec![(c.side.0, Tag::Inner), (c.side.1, Tag::Inner)];
            let x = in_band(&frames[c.o], &c.band, &x);
            Some((c.o, c.band, vec![x], vec![side]))
        })
        .collect()
}

/// A wall's surface (its profile) in front of a gable.
struct Surface<'a> {
    o: usize,
    f: &'a Frame,
    bands: Vec<Band>,
}

/// Where two surfaces beside each other in front of a gable part: at `s`
/// along the gable, going by `rate` per metre outward; level there, or a
/// step, whose line is square to the gable.
#[derive(Clone, Copy)]
struct Parting {
    s: f64,
    rate: f64,
    step: bool,
}

/// How far outward the pieces of [`bent`] go on from one event to the next
/// at least.
const EVENT_STEP: f64 = POINT_EPS;

/// As [`straight`] where the lines between the faces bend at a pitch break
/// or cross in front of the gable `i`: from the wall line outward the faces
/// of one wall are one surface, its profile, and the line between two walls'
/// surfaces is where they are level. A surface whose two lines meet ends
/// there and its two neighbours meet beyond, as inside the walls. With the
/// pieces whether one ended so or left through an end of the gable: there
/// the roof is not decided.
fn bent(
    groups: &[Group],
    frames: &[Frame],
    i: usize,
    chains: &[Chain],
) -> Result<(Vec<InFront>, bool), RoofError> {
    let (f, v) = (&frames[i], groups[i].overhang);
    let mut on: Vec<Surface<'_>> = Vec::new();
    let mut at: Vec<Parting> = Vec::new();
    for (k, c) in chains.iter().enumerate() {
        let before = k.checked_sub(1).map(|j| &chains[j]);
        if before.is_some_and(|b| b.o == c.o) {
            continue;
        }
        if let Some(b) = before {
            let p = f.at(c.lo, 0.0);
            at.push(Parting {
                s: c.lo,
                rate: 0.0,
                step: (b.band.plane.at(p) - c.band.plane.at(p)).abs() > SEAM_EPS,
            });
        }
        on.push(Surface {
            o: c.o,
            f: &frames[c.o],
            bands: bands(&groups[c.o], &frames[c.o]),
        });
    }
    let mut out: Vec<InFront> = Vec::new();
    let mut crossed = false;
    let mut t = 0.0;
    for _ in 0..4 * (chains.len() + 2) * (chains.len() + 2) {
        crate::work::tick(on.len());
        // The directions of the lines from here, and the first event.
        let mut k = 0;
        let mut to = v;
        while k < at.len() {
            if !at[k].step {
                match rate(f, &on[k], &on[k + 1], at[k].s, t) {
                    Goes::On(r, until) => {
                        at[k].rate = r;
                        to = to.min(until.max(t + EVENT_STEP));
                    }
                    // Level along the gable: the surface that is the lower
                    // beyond takes the other's place.
                    Goes::Over(first) => {
                        crossed = true;
                        on.remove(if first { k + 1 } else { k });
                        at.remove(k);
                        k = 0;
                        to = v;
                        continue;
                    }
                    Goes::None => return Err(RoofError::NotCovered(Refusal::GableUndecided)),
                }
            }
            k += 1;
        }
        for x in 0..=at.len() {
            // The surface between two lines ends where they meet; the first
            // and the last where their line reaches the gable's end.
            let (s0, r0) = x
                .checked_sub(1)
                .map_or((0.0, 0.0), |j| (at[j].s, at[j].rate));
            let (s1, r1) = at.get(x).map_or((f.len, 0.0), |j| (j.s, j.rate));
            if r0 - r1 > PARALLEL_EPS {
                to = to.min((t + (s1 - s0) / (r0 - r1)).max(t));
            }
        }
        // The pieces up to there.
        if to - t > POINT_EPS {
            for (x, sf) in on.iter().enumerate() {
                let end = |j: &Parting| (f.at(j.s, -t), f.at(j.s + j.rate * (to - t), -to));
                let square = |s: f64| (f.at(s, -t), f.at(s, -to));
                let (a, a2) = x.checked_sub(1).map_or(square(0.0), |j| end(&at[j]));
                let (b, b2) = at.get(x).map_or(square(f.len), end);
                let mut quad: Poly = [a2, b2, b, a].iter().map(|&p| (p, Tag::Inner)).collect();
                if signed_area(&quad.iter().map(|p| p.0).collect::<Vec<_>>()) < 0.0 {
                    quad.reverse();
                }
                for band in &sf.bands {
                    let part = in_band(sf.f, band, &quad);
                    if area(&part) <= POINT_EPS_SQ {
                        continue;
                    }
                    match out.iter_mut().find(|p| p.0 == sf.o && p.1.seg == band.seg) {
                        Some(p) => p.2.push(part),
                        None => {
                            let sides = chains
                                .iter()
                                .filter(|c| c.o == sf.o && c.band.seg == band.seg)
                                .map(|c| vec![(c.side.0, Tag::Inner), (c.side.1, Tag::Inner)])
                                .collect();
                            out.push((sf.o, *band, vec![part], sides));
                        }
                    }
                }
            }
        }
        for p in &mut at {
            p.s += p.rate * (to - t);
        }
        t = to;
        if v - t <= POINT_EPS {
            return Ok((out, crossed));
        }
        // Surfaces that ended here go.
        while let Some(x) = (0..on.len()).filter(|_| on.len() > 1).find(|&x| {
            let s0 = x.checked_sub(1).map_or(0.0, |j| at[j].s);
            let s1 = at.get(x).map_or(f.len, |p| p.s);
            s1 - s0 <= POINT_EPS_X16
        }) {
            crossed = true;
            on.remove(x);
            let gone = at.remove(x.min(at.len() - 1));
            // Its two neighbours meet where it ended: level there, or a step,
            // whichever of its two lines comes first (`MODEL-012`).
            if let Some(b) = on.get(x).filter(|_| x > 0) {
                let s = 0.5 * (at[x - 1].s + gone.s);
                let step = match (height(&on[x - 1], f.at(s, -t)), height(b, f.at(s, -t))) {
                    (Some(a), Some(b)) => (a - b).abs() > SEAM_EPS,
                    _ => return Err(RoofError::NotCovered(Refusal::GableUndecided)),
                };
                at[x - 1] = Parting { s, rate: 0.0, step };
            }
        }
    }
    // Every round ends a surface or passes a pitch break, so the bound is not
    // reached by a roof that has an answer: it is a bound of the calculation.
    Err(RoofError::NotCovered(Refusal::TooMany))
}

/// The height of the surface `x` over `p`, `None` where its profile does not reach.
fn height(x: &Surface<'_>, p: V2) -> Option<f64> {
    let d = x.f.d(p);
    (x.bands.iter())
        .find(|b| d >= b.lo - POINT_EPS_X16 && d <= b.hi + POINT_EPS_X16)
        .map(|b| b.plane.at(p))
}

/// How the line between two surfaces goes on.
enum Goes {
    /// By this much along the gable per metre outward, until a pitch break
    /// of either.
    On(f64, f64),
    /// The two are level along the gable: beyond, the first (or the second)
    /// is the lower.
    Over(bool),
    None,
}

/// The direction outward of the line where the surfaces `a` and `b` are
/// level, from the point `s` along and `t` in front of the gable of frame
/// `f`.
fn rate(f: &Frame, a: &Surface<'_>, b: &Surface<'_>, s: f64, t: f64) -> Goes {
    let p = f.at(s, -t);
    // How far inward of its wall line a surface is, here and per metre
    // outward along the line.
    let within = |x: &Surface<'_>, band: &Band, r: f64| -> Option<f64> {
        let d = x.f.d(p);
        let per = x.f.d(p + f.u * r + f.n) - d;
        let near = |e: f64| (d - e).abs() <= POINT_EPS_X16;
        if (near(band.lo) && per < -PARALLEL_EPS) || (near(band.hi) && per > PARALLEL_EPS) {
            return None;
        }
        if d < band.lo - POINT_EPS_X16 || d > band.hi + POINT_EPS_X16 {
            return None;
        }
        let e = match per {
            x if x > PARALLEL_EPS => (band.hi - d) / per,
            x if x < -PARALLEL_EPS => (band.lo - d) / per,
            _ => f64::INFINITY,
        };
        Some(e.max(0.0))
    };
    for ba in &a.bands {
        for bb in &b.bands {
            let g = ba.plane.g - bb.plane.g;
            let (along, out) = (g.dot(f.u), g.dot(f.n));
            if along.abs() <= PARALLEL_EPS {
                if within(a, ba, 0.0).is_some() && within(b, bb, 0.0).is_some() {
                    return Goes::Over(out < 0.0);
                }
                continue;
            }
            let r = -out / along;
            if let (Some(x), Some(y)) = (within(a, ba, r), within(b, bb, r)) {
                return Goes::On(r, t + x.min(y));
            }
        }
    }
    Goes::None
}

/// The pieces in front of the gables, for each wall whether its Front is
/// roofed by the faces on its wall line, and the gables with a line that bounds
/// those faces running in from an end ([`left_open`]).
type GableCells = (Vec<Cell>, Vec<bool>, Vec<usize>);

/// The candidates in front of each gable with an overhang (`MODEL-017`, in
/// front of a gable): every face of the walls' roof `w` with a side on the
/// gable's wall line longer than `DRAWN_EPS` goes on over the gable's Front
/// as the same plane, between the straight continuations of the two sides
/// of the face that bound that side, joined to it across the side. A face
/// whose side there is no longer than `DRAWN_EPS` does not go on: its
/// neighbour on the wall line takes its width, to the gable's end where it
/// lies at an end, and to the line where the two neighbours are level (or
/// square at its middle) between two (as the oracle's `Strip`). Rule 1 asks
/// them with the eave of the wall whose plane they are. A gable with a
/// half-hip between two outside corners is roofed so too, its own plane
/// among the faces on its wall line. With them, for every wall, whether its
/// Front is roofed by those faces. Where two lines cross in front of a gable
/// the definition leaves the roof undecided (`doubt`).
pub(super) fn gable_cells(
    groups: &[Group],
    w: &Roof,
    runs: &[usize],
    doubt: Doubt,
) -> Result<GableCells, RoofError> {
    let frames: Vec<Frame> = groups.iter().map(Frame::of).collect();
    let m = groups.len();
    let mut by_faces = vec![false; m];
    let mut out: Vec<Cell> = Vec::new();
    let mut at_an_end = Vec::new();
    for (i, g) in groups.iter().enumerate() {
        let v = g.overhang;
        if g.eave_wall || v <= POINT_EPS {
            continue;
        }
        let f = &frames[i];
        let mut here: Vec<Cell> = Vec::new();
        let chains = without_narrow(chains_on(groups, &frames, w, i)?, groups, &frames, i);
        let [runs_in, meet] = left_open(f, &chains);
        doubt.known(meet.then_some(Refusal::GableUndecided))?;
        let open = runs_in || meet;
        if runs_in {
            at_an_end.push(i);
        }
        let quads = match straight(&frames, i, v, &chains) {
            _ if open => within_its_lines(&frames, i, v, &chains),
            Some(q) => q,
            None => {
                let (q, crossed) = bent(groups, &frames, i, &chains)?;
                doubt.known(crossed.then_some(Refusal::GableUndecided))?;
                q
            }
        };
        for (o, band, pieces, sides) in quads {
            let pieces: Vec<Poly> = pieces
                .into_iter()
                .filter(|x| area(x) > POINT_EPS_SQ)
                .collect();
            if pieces.is_empty() {
                continue;
            }
            here.push(Cell {
                g: o,
                seg: band.seg,
                slope: band.slope,
                plane: band.plane,
                e: groups[o].profile.first_knot().unwrap_or(f64::NAN),
                over_e: groups[o].profile.first_knot().unwrap_or(f64::NAN),
                kind: Kind::Gable,
                bbox: poly_bounds(&pieces),
                pieces,
                run: runs[o],
                joined_to: sides,
                into: None,
            });
        }
        if planed(g) && here.iter().all(|c| c.g != i) {
            half_hip_in_its_overhang(g, f, i, runs[i], &mut here);
        }
        by_faces[i] = true;
        out.append(&mut here);
    }
    Ok((out, by_faces, at_an_end))
}

/// The sides of the faces of the walls' roof `w` on the wall line of the
/// wall `i`, each face's unbroken stretch of them as one; for a gable with the
/// lines that bound the face there continued to the gable's eave line.
pub(super) fn chains_on(
    groups: &[Group],
    frames: &[Frame],
    w: &Roof,
    i: usize,
) -> Result<Vec<Chain>, RoofError> {
    let (f, v) = (&frames[i], groups[i].overhang);
    let label = |g: &Group| w.lead.get(g.lead).copied().unwrap_or(g.lead);
    let on = |f: &Frame, p: V2| f.d(p).abs() <= POINT_EPS_X16;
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
            // on needs none, nor one in front of an eave wall, whose piece
            // is square.
            let prev = plan[(first + n - 1) % n];
            let next = plan[(first + len + 1) % n];
            let reach = |from: V2, at: V2| -> Option<V2> {
                let dir = at - from;
                let dd = f.d(at + dir) - f.d(at);
                (dd < -PARALLEL_EPS * dir.len().max(1.0)).then(|| at + dir * ((-v - f.d(at)) / dd))
            };
            // A side on the line of the wall round the gable's end goes on along
            // that wall, not over the Front: the plane is the roof to the end
            // of the Front, which that line meets square only round a right
            // angle.
            let m = groups.len();
            let to_the_end = |from: V2, at: V2| {
                let (s, k) = match f.s(at) {
                    s if s.abs() <= POINT_EPS_X16 => (0.0, (i + m - 1) % m),
                    s if (s - f.len).abs() <= POINT_EPS_X16 => (f.len, (i + 1) % m),
                    _ => return None,
                };
                let own = planed(&groups[k]) && on(&frames[k], from) && on(&frames[k], at);
                own.then(|| f.at(s, -v))
            };
            let reach = |from: V2, at: V2| {
                let line = reach(from, at)?;
                let end = to_the_end(from, at).filter(|e| (*e - line).len() > POINT_EPS_X16);
                Some(end.unwrap_or(line))
            };
            let lines = match (reach(prev, p), reach(next, q)) {
                (Some(p2), Some(q2)) => Some(((p, p2), (q, q2))),
                _ if hi - lo <= DRAWN_EPS || groups[i].eave_wall => None,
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
    Ok(chains)
}

/// The `chains` on the wall line of the gable `i` (of `m` walls), in order,
/// without those too narrow to go on, narrowest first: their neighbours
/// take their width. One at an end of the gable of the plane of the eave
/// wall round that corner goes on into that wall's Corner piece, its
/// neighbour across the end.
fn without_narrow(
    mut chains: Vec<Chain>,
    groups: &[Group],
    frames: &[Frame],
    i: usize,
) -> Vec<Chain> {
    let (f, v, m) = (&frames[i], groups[i].overhang, groups.len());
    chains.sort_by(|a, b| a.lo.total_cmp(&b.lo));
    let square = |s: f64| Some((f.at(s, 0.0), f.at(s, -v)));
    let touch = |a: f64, b: f64| (a - b).abs() <= POINT_EPS_X16;
    // A face of two walls in line is found by the first of them, wherever the
    // corner is: its plane is asked, not its wall.
    let of_wall = |c: &Chain, k: usize| {
        planed(&groups[k])
            && bands(&groups[k], &frames[k])
                .iter()
                .any(|b| one_as_drawn(&b.plane, &c.band.plane))
    };
    let into_corner = |c: &Chain| {
        c.lo_line.is_some()
            && ((touch(c.hi, f.len) && of_wall(c, (i + 1) % m))
                || (touch(c.lo, 0.0) && of_wall(c, (i + m - 1) % m)))
    };
    let mut kept: Vec<Chain> = Vec::new();
    while let Some(k) = (0..chains.len())
        .filter(|&k| chains[k].hi - chains[k].lo <= DRAWN_EPS)
        .min_by(|&a, &b| (chains[a].hi - chains[a].lo).total_cmp(&(chains[b].hi - chains[b].lo)))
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
    chains.append(&mut kept);
    chains.sort_by(|a, b| a.lo.total_cmp(&b.lo));
    chains
}

/// A half-hip `g` (wall `i`) whose plane is the lower somewhere in front of
/// its wall but reaches its wall line nowhere lies wholly in its overhang.
/// It cuts the faces `here` as it does where it reaches the line, and is
/// joined to them across their level line.
fn half_hip_in_its_overhang(g: &Group, f: &Frame, i: usize, run: usize, here: &mut Vec<Cell>) {
    let v = g.overhang;
    let front = f.rect(0.0, f.len, -v, 0.0);
    for band in bands(g, f) {
        let within = in_band(f, &band, &front);
        let mut pieces: Vec<Poly> = Vec::new();
        for c in here.iter_mut().filter(|_| !within.is_empty()) {
            let lower: Vec<Poly> = c
                .pieces
                .iter()
                .map(|x| above(&common(x, &within), &c.plane, &band.plane))
                .filter(|x| area(x) > BARE_EPS)
                .collect();
            for x in &lower {
                c.pieces = c.pieces.iter().flat_map(|y| cut_out(y, x)).collect();
                c.into = Some(i);
            }
            pieces.extend(lower);
        }
        if pieces.is_empty() {
            continue;
        }
        let e = g.profile.first_knot().unwrap_or(f64::NAN);
        here.push(Cell {
            g: i,
            seg: band.seg,
            slope: band.slope,
            plane: band.plane,
            e,
            over_e: e,
            kind: Kind::Front,
            bbox: poly_bounds(&pieces),
            pieces,
            run,
            joined_to: Vec::new(),
            into: None,
        });
    }
}
