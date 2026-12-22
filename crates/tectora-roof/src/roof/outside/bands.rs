//! The eave bands carried past their walls' ends over the lower roof
//! (MODEL-017).

use super::*;

/// A face of the walls' roof with a side on a band's wall line past the
/// wall's end: its plane, its wall's label and the side, as distances from
/// that end.
#[derive(Clone, Copy)]
struct Side {
    plane: Plane,
    label: usize,
    lo: f64,
    hi: f64,
}

/// The adjoining stretches of a band's wall line past its end behind which
/// the band's surface stands, from `lo` to `hi`: the band's planes, and the
/// planes that go on from them there in a hip.
struct Stretch {
    lo: f64,
    hi: f64,
    /// The walls whose planes stand behind it beside the band's own.
    beside: Vec<usize>,
    /// Whether the last plane behind it adjoins the next in a valley: which
    /// plane goes on out from there is not decided.
    valley: bool,
}

/// The end of the wall `i` a band is carried past.
struct End<'a> {
    i: usize,
    at_end: bool,
    f: &'a Frame,
    groups: &'a [Group],
    frames: &'a [Frame],
    bs: &'a [Vec<Band>],
    /// The walls whose planes lie over the band in front of its wall: its
    /// own and the neighbour's round its other end.
    over: Vec<usize>,
}

impl End<'_> {
    /// How far past the end `p` lies along the wall.
    fn past(&self, p: V2) -> f64 {
        if self.at_end {
            self.f.s(p) - self.f.len
        } else {
            -self.f.s(p)
        }
    }

    /// The band square in front of the wall line from `lo` to `hi` past the
    /// end.
    fn front(&self, lo: f64, hi: f64) -> Poly {
        let v = self.groups[self.i].overhang;
        match self.at_end {
            true => self.f.rect(self.f.len + lo, self.f.len + hi, -v, 0.0),
            false => self.f.rect(-hi, -lo, -v, 0.0),
        }
    }

    /// Whether `pl` is one of the planes over the band in front of its wall.
    fn of_band(&self, pl: &Plane) -> bool {
        self.over
            .iter()
            .any(|&o| self.bs[o].iter().any(|b| one_as_drawn(pl, &b.plane)))
    }

    /// The span past the end, nearest and farthest, of a piece of roof that
    /// lies in the band there.
    fn span(&self, t: &Poly) -> Option<(f64, f64)> {
        let v = self.groups[self.i].overhang;
        let (mut s0, mut s1) = (f64::INFINITY, f64::NEG_INFINITY);
        let (mut d0, mut d1) = (f64::INFINITY, f64::NEG_INFINITY);
        for &(p, _) in t {
            let (s, d) = (self.past(p), self.f.d(p));
            (s0, s1) = (s0.min(s), s1.max(s));
            (d0, d1) = (d0.min(d), d1.max(d));
        }
        (s1 > POINT_EPS && d0 < -POINT_EPS && d1 > -v + POINT_EPS).then_some((s0, s1))
    }
}

/// A piece of the roof under a band: plane, plan and span past the end.
type Under<'a> = (&'a Plane, &'a Poly, (f64, f64));

/// The eave band of a wall carried past its end where that end is not an
/// outside corner (`MODEL-017`): the lower end of the faces of the walls'
/// roof `w` of its planes, going on over the upright step on its wall line
/// past the wall's end ([`stretches`]), as far as its eave line, over the
/// lower roof there where it lies above it: every face of `w` and the
/// pieces `outside` in front of a gable or of a wall that stands in the
/// band ([`stands_in`]). Candidates of the walls whose planes they are,
/// joined across the sides of those planes' faces on the wall line (rule
/// 2). Over the band are the planes over it in front of its wall, its own
/// and those of its neighbours round an outside corner, each where it is
/// the lowest of them, and the planes that go on from them behind the wall
/// line, as far as their common hip; the band ends where it meets the roof
/// below it (the valley), and that roof stays under it. With them, whether
/// the definition leaves the roof undecided: where one of these planes
/// adjoins the next behind the wall line in a valley.
pub(super) fn carry_cells(
    groups: &[Group],
    w: &Roof,
    runs: &[usize],
    outside: &[Cell],
) -> Result<(Vec<Cell>, Option<Refusal>), RoofError> {
    let m = groups.len();
    let frames: Vec<Frame> = groups.iter().map(Frame::of).collect();
    let bs: Vec<Vec<Band>> = groups
        .iter()
        .zip(&frames)
        .map(|(g, f)| bands(g, f))
        .collect();
    let below = below_faces(groups, w)?;
    let mut out: Vec<Cell> = Vec::new();
    let mut held = None;
    for i in 0..m {
        let g = &groups[i];
        if g.overhang <= POINT_EPS {
            continue;
        }
        let (h, k) = ((i + m - 1) % m, (i + 1) % m);
        let mut over = vec![i];
        over.extend(convex(&groups[h], g).then_some(h));
        over.extend((convex(g, &groups[k]) && k != h).then_some(k));
        for at_end in [false, true] {
            if (at_end && convex(g, &groups[k])) || (!at_end && convex(&groups[h], g)) {
                continue;
            }
            let end = End {
                i,
                at_end,
                f: &frames[i],
                groups,
                frames: &frames,
                bs: &bs,
                over: over.clone(),
            };
            let behind = stretches(&end, w, &below);
            if behind.is_empty() {
                continue;
            }
            let (near, own) = under_band(&end, &behind, &below, outside);
            if near.is_empty() {
                continue;
            }
            for (o, band, base) in surfaces(&end, &behind) {
                // Where the band is the lower roof's own plane it is no band
                // carried over it.
                let mut base = base;
                for (pl, t) in near.iter().map(|x| (x.0, x.1)).chain(own.iter().copied()) {
                    if one_as_drawn(pl, &band.plane) {
                        crate::work::tick(base.len());
                        base = base.iter().flat_map(|x| cut_out(x, t)).collect();
                    }
                }
                let pieces = over_lower_roof(base, &band.plane, &near)?;
                if pieces.is_empty() {
                    continue;
                }
                if behind.iter().any(|b| b.valley) {
                    held = Some(Refusal::NotCarried);
                }
                out.push(Cell {
                    g: o,
                    seg: band.seg,
                    slope: band.slope,
                    plane: band.plane,
                    e: groups[o].profile.first_knot().unwrap_or(f64::NAN),
                    over_e: g.profile.first_knot().unwrap_or(f64::NAN),
                    kind: Kind::Carry,
                    bbox: poly_bounds(&pieces),
                    pieces,
                    run: runs[o],
                    joined_to: sides_behind(&end, &behind, &below, &band.plane),
                    into: None,
                });
            }
        }
    }
    Ok((out, held))
}

/// The roof under the band past `end`: the faces of the walls' roof `below`
/// and the pieces `outside` that stand in the band, as far as they lie along
/// it without a gap and in front of `behind`; and the pieces of the band's
/// own planes in front of other walls.
fn under_band<'a>(
    end: &End<'_>,
    behind: &[Stretch],
    below: &'a [(Plane, Poly, f64, usize)],
    outside: &'a [Cell],
) -> (Vec<Under<'a>>, Vec<(&'a Plane, &'a Poly)>) {
    crate::work::tick(below.len() + outside.len());
    let mut near: Vec<Under<'a>> = below
        .iter()
        .filter_map(|(pl, t, _, _)| Some((pl, t, end.span(t)?)))
        .collect();
    let mut own: Vec<(&Plane, &Poly)> = Vec::new();
    for c in outside {
        let under = c.kind == Kind::Gable || stands_in(c, end);
        if !(under || end.of_band(&c.plane)) {
            continue;
        }
        for x in &c.pieces {
            match end.span(x) {
                Some(at) if under => near.push((&c.plane, x, at)),
                Some(_) => own.push((&c.plane, x)),
                None => {}
            }
        }
    }
    near.sort_by(|a, b| a.2.0.total_cmp(&b.2.0));
    let mut far = POINT_EPS;
    let gap = near.iter().position(|x| {
        let gap = x.2.0 > far + BESIDE_EPS;
        far = far.max(x.2.1);
        gap
    });
    near.truncate(gap.unwrap_or(near.len()));
    near.retain(|x| behind.iter().any(|b| x.2.0 < b.hi && x.2.1 > b.lo));
    (near, own)
}

/// The band's surface over each of `behind`, from the wall line to the eave
/// line: per plane its wall, its segment and where it is the roof, the
/// lowest of the planes there.
fn surfaces(end: &End<'_>, behind: &[Stretch]) -> Vec<(usize, Band, Vec<Poly>)> {
    let mut out: Vec<(usize, Band, Vec<Poly>)> = Vec::new();
    for b in behind {
        let past = end.front(b.lo, b.hi);
        let walls: Vec<usize> = end.over.iter().chain(&b.beside).copied().collect();
        for &o in &walls {
            for band in &end.bs[o] {
                let mut part = vec![in_band(&end.frames[o], band, &past)];
                if part[0].is_empty() {
                    continue;
                }
                for &q in walls.iter().filter(|&&q| q != o) {
                    for other in &end.bs[q] {
                        let within = in_band(&end.frames[q], other, &past);
                        if within.is_empty() {
                            continue;
                        }
                        part = less_where_above(part, &within, &band.plane, &other.plane);
                    }
                }
                match out.iter_mut().find(|x| x.0 == o && x.1.seg == band.seg) {
                    Some(x) => x.2.append(&mut part),
                    None => out.push((o, *band, part)),
                }
            }
        }
    }
    out
}

/// The parts of `base`, each once, where the plane `band` lies above a piece
/// of the lower roof `near`.
fn over_lower_roof(
    base: Vec<Poly>,
    band: &Plane,
    near: &[Under<'_>],
) -> Result<Vec<Poly>, RoofError> {
    let mut cand: Vec<Poly> = Vec::new();
    let mut rest = base;
    for &(pl, t, _) in near {
        crate::work::tick(rest.len());
        let mut next = Vec::with_capacity(rest.len());
        for x in rest {
            let y = common(&x, t);
            let y = if area(&y) <= POINT_EPS_SQ {
                y
            } else {
                above(&y, band, pl)
            };
            if area(&y) <= POINT_EPS_SQ {
                next.push(x);
                continue;
            }
            next.extend(cut_out(&x, &y));
            cand.push(y);
        }
        rest = next;
        if cand.len() > MAX_PIECES {
            return Err(RoofError::NotCovered(Refusal::TooMany));
        }
        if rest.is_empty() {
            break;
        }
    }
    Ok(cand)
}

/// The sides on the band's wall line past `end`, in `behind`, of the faces
/// of the walls' roof `below` of the plane `band`.
fn sides_behind(
    end: &End<'_>,
    behind: &[Stretch],
    below: &[(Plane, Poly, f64, usize)],
    band: &Plane,
) -> Vec<Poly> {
    below
        .iter()
        .filter(|(pl, _, _, _)| one_as_drawn(pl, band))
        .filter_map(|(_, t, _, _)| side_on_line(end.f, t))
        .filter(|&(p, q)| {
            let (a, b) = (end.past(p), end.past(q));
            behind
                .iter()
                .any(|x| a.min(b).max(x.lo) < a.max(b).min(x.hi))
        })
        .map(|(p, q)| vec![(p, Tag::Inner), (q, Tag::Inner)])
        .collect()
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

/// The stretches of the wall line past `end` just inside which the walls'
/// roof `below` has one of the planes over the band, each longer than
/// `DRAWN_EPS`, with those adjoining them there whose plane goes on from the
/// band's in a hip: what stands behind the band carried there, and so how
/// wide it is (`MODEL-017`). Up to the next wall on that line, whose overhang
/// is its own.
fn stretches(end: &End<'_>, w: &Roof, below: &[(Plane, Poly, f64, usize)]) -> Vec<Stretch> {
    crate::work::tick(below.len() + end.frames.len());
    let f = end.f;
    let next = end
        .frames
        .iter()
        .map(|o| (o.at(0.0, 0.0), o.at(o.len, 0.0)))
        .filter(|&(p, q)| f.d(p).abs() <= POINT_EPS_X16 && f.d(q).abs() <= POINT_EPS_X16)
        .map(|(p, q)| end.past(p).min(end.past(q)))
        .filter(|&a| a >= -POINT_EPS_X16)
        .fold(f64::INFINITY, f64::min);
    let mut sides: Vec<Side> = below
        .iter()
        .filter_map(|&(plane, ref t, _, label)| {
            let (p, q) = side_on_line(f, t)?;
            let (a, b) = (end.past(p), end.past(q));
            let (lo, hi) = (a.min(b).max(0.0), a.max(b).min(next));
            (hi > lo).then_some(Side {
                plane,
                label,
                lo,
                hi,
            })
        })
        .collect();
    sides.sort_by(|x, y| x.lo.total_cmp(&y.lo));
    // The sides of one plane that go on from each other are one.
    let mut faces: Vec<Side> = Vec::new();
    for x in sides {
        match faces.last_mut() {
            Some(last)
                if x.lo <= last.hi + POINT_EPS_X16
                    && (one_as_drawn(&last.plane, &x.plane)
                        || (end.of_band(&last.plane) && end.of_band(&x.plane))) =>
            {
                last.hi = last.hi.max(x.hi);
            }
            _ => faces.push(x),
        }
    }
    faces.retain(|x| x.hi - x.lo > DRAWN_EPS);
    let mut out: Vec<Stretch> = Vec::new();
    for k in (0..faces.len()).filter(|&k| end.of_band(&faces[k].plane)) {
        // A stretch the one before it goes on to is part of it.
        if out.last().is_some_and(|x| x.hi > faces[k].lo + POINT_EPS) {
            continue;
        }
        let mut run = Stretch {
            lo: faces[k].lo,
            hi: faces[k].hi,
            beside: Vec::new(),
            valley: false,
        };
        let mut j = k;
        while j > 0 && go_on(end, w, below, &faces, (j, j - 1), &mut run) {
            j -= 1;
        }
        let mut j = k;
        while j + 1 < faces.len() && go_on(end, w, below, &faces, (j, j + 1), &mut run) {
            j += 1;
        }
        out.push(run);
    }
    out
}

/// Whether the band's surface goes on from the face `a` behind the wall
/// line to the face `b` beside it: the two adjoin there in a hip, over the
/// step to the lower roof (where that comes up to them the band ends at its
/// valley with it). Then `run` is widened by `b`. Where they adjoin in a
/// valley, one that starts at an inside corner behind the wall line and comes
/// out on it, `run` is marked.
fn go_on(
    end: &End<'_>,
    w: &Roof,
    below: &[(Plane, Poly, f64, usize)],
    faces: &[Side],
    (a, b): (usize, usize),
    run: &mut Stretch,
) -> bool {
    let (x, y) = (&faces[a], &faces[b]);
    let at = if b > a { x.hi } else { x.lo };
    let from = if b > a { y.lo } else { y.hi };
    let point = |s: f64| {
        let s = if end.at_end { end.f.len + s } else { -s };
        end.f.at(s, 0.0)
    };
    let c = point(at);
    if (from - at).abs() > POINT_EPS_X16 || (x.plane.at(c) - y.plane.at(c)).abs() > SURFACE_EPS {
        return false;
    }
    let side = if at == x.hi { 1.0 } else { -1.0 } * BESIDE_EPS_X4;
    let front = point(at + side) + end.f.n * BESIDE_EPS_X4;
    crate::work::tick(below.len());
    if below.iter().any(|(pl, t, _, _)| {
        pl.at(c) > x.plane.at(c) - SEAM_EPS && matches!(locate_poly(t, front), Where::Inside)
    }) {
        return false;
    }
    let wall_of = |s: &Side| {
        (0..end.groups.len()).find(|&o| {
            let lead = end.groups[o].lead;
            w.lead.get(lead).copied().unwrap_or(lead) == s.label
                && end.bs[o].iter().any(|b| one_as_drawn(&b.plane, &s.plane))
        })
    };
    let (Some(ox), Some(oy)) = (wall_of(x), wall_of(y)) else {
        return false;
    };
    let mid = point(0.5 * (y.lo + y.hi));
    if ox != oy && x.plane.at(mid) < y.plane.at(mid) {
        run.valley = true;
        return false;
    }
    if !end.over.contains(&oy) && !run.beside.contains(&oy) {
        run.beside.push(oy);
    }
    (run.lo, run.hi) = (run.lo.min(y.lo), run.hi.max(y.hi));
    true
}

/// Whether the piece `c` outside the walls lies in front of a wall that
/// stands in the band past `end`: a wall of the lower roof under the band,
/// such as the side or the front of a wing (`MODEL-017`). In front of a wall on the band's wall
/// line or behind it no lower roof lies under the band.
fn stands_in(c: &Cell, end: &End<'_>) -> bool {
    let (f, v, frames) = (end.f, end.groups[end.i].overhang, end.frames);
    let m = frames.len();
    let stands = |g: usize| {
        let (a, b) = (frames[g].at(0.0, 0.0), frames[g].at(frames[g].len, 0.0));
        let (sa, sb) = (end.past(a), end.past(b));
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
