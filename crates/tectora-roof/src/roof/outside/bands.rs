//! The eave bands carried past their walls' ends over the lower roof
//! (MODEL-017).

use super::*;

/// A face of the walls' roof with a side on a band's wall line, or several
/// of the band's planes that go on from each other there: the plane and its
/// wall's label at each end, and the side, as distances past the wall's end
/// (negative along the wall itself).
#[derive(Clone, Copy)]
struct Side {
    planes: [(Plane, usize); 2],
    /// Whether the wall's own plane is one of them, however short.
    own: bool,
    lo: f64,
    hi: f64,
}

/// The adjoining stretches of a band's wall line behind which the band's
/// surface stands, from `lo` to `hi` past the wall's end: the band's planes,
/// and the planes that go on from them there in a hip.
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
    /// own, the neighbour's round its other end and those that caught that one
    /// up (`go_on_round`); none where the wall's own
    /// plane is no roof.
    over: Vec<usize>,
    /// Whether the wall's own plane is no roof (`passed_walls`): its band is
    /// then of the planes that pass along it.
    passed: bool,
    /// Whether the wall is a half-hip whose plane lies wholly in its overhang:
    /// the faces on its wall line are over the band beside its own.
    tip: bool,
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

    /// The point of the wall line `s` past the end.
    fn at(&self, s: f64) -> V2 {
        self.f
            .at(if self.at_end { self.f.len + s } else { -s }, 0.0)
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

    /// The part of `x` past the end.
    fn beyond(&self, x: &Poly) -> Poly {
        match self.at_end {
            true => self.f.s_at_least(x, self.f.len),
            false => self.f.s_at_most(x, 0.0),
        }
    }

    /// The part of `x` in front of the wall itself.
    fn before(&self, x: &Poly) -> Poly {
        match self.at_end {
            true => self.f.s_at_most(x, self.f.len),
            false => self.f.s_at_least(x, 0.0),
        }
    }

    /// How long the piece `x` lies at the end, square to the wall.
    fn along(&self, x: &Poly) -> f64 {
        let at: Vec<f64> = (self.before(x).iter().chain(&self.beyond(x)))
            .filter(|(p, _)| self.past(*p).abs() <= POINT_EPS_X16)
            .map(|(p, _)| self.f.d(*p))
            .collect();
        let far = |f: fn(f64, f64) -> f64, from| at.iter().copied().fold(from, f);
        (far(f64::max, f64::NEG_INFINITY) - far(f64::min, f64::INFINITY)).max(0.0)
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
/// below it (the valley), and that roof stays under it. Where such a plane
/// stands behind the wall itself it goes on in front of the wall too, and
/// the pieces `outside` there end where it is lower. Where one of these
/// planes adjoins the next behind the wall line in a valley the definition
/// leaves the roof undecided (`doubt`). So it does in front of a gable of `open`,
/// where a line that bounds its faces runs in from its end, unless a half-hip
/// wholly in its overhang is carried past that end and roofs what lies beyond.
pub(super) fn carry_cells(
    groups: &[Group],
    w: &Roof,
    runs: &[usize],
    (passed, caught, open): (&[bool], &[Vec<usize>], &[usize]),
    outside: &mut [Cell],
    doubt: Doubt,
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
    let mut in_front: Vec<(usize, Plane, Vec<Poly>)> = Vec::new();
    // The half-hips wholly in their overhangs that are carried past an end.
    let mut carried_past: Vec<usize> = Vec::new();
    // Whether one is not, and the planes over it should be as over a gable.
    let mut as_a_gable = false;
    for i in 0..m {
        let g = &groups[i];
        if g.overhang <= POINT_EPS {
            continue;
        }
        let (h, k) = ((i + m - 1) % m, (i + 1) % m);
        let mut over = Vec::new();
        if !passed[i] {
            over.push(i);
            over.extend(convex(&groups[h], g).then_some(h));
            over.extend((convex(g, &groups[k]) && k != h).then_some(k));
            over.extend(&caught[i]);
        }
        // Over the band of a half-hip whose plane comes to its wall line nowhere
        // are the faces on that line too, which go on in front of it.
        let in_overhang =
            !g.eave_wall && planed(g) && !passed[i] && !on_its_line(&frames[i], &bs[i], &below);
        let mut all = over.clone();
        if in_overhang {
            let chains = chains_on(groups, &frames, w, i)?;
            for c in chains.iter().filter(|c| c.hi - c.lo > DRAWN_EPS) {
                if !all.contains(&c.o) {
                    all.push(c.o);
                }
            }
        }
        for at_end in [false, true] {
            if (at_end && convex(g, &groups[k])) || (!at_end && convex(&groups[h], g)) {
                continue;
            }
            let end_of = |tip: bool| End {
                i,
                at_end,
                f: &frames[i],
                groups,
                frames: &frames,
                bs: &bs,
                over: if tip { all.clone() } else { over.clone() },
                passed: passed[i],
                tip,
            };
            let (mut end, mut behind) = (end_of(in_overhang), Vec::new());
            let sides = sides_on_line(&end, &below);
            if in_overhang {
                // Only with its own plane at the end. Where the planes beside come
                // between, the end is a gable's: where the eave round its outside
                // corner is above the wall beside they go on over that wall's roof,
                // which is not built here.
                behind = stretches(&end, w, &below, &sides);
                let on = surfaces(&end, &behind);
                let eave = |o: usize| groups[o].profile.first_knot().unwrap_or(f64::NAN);
                let (beside, round) = if at_end { (k, h) } else { (h, k) };
                let mut own = on.iter().filter(|x| x.0 == i).flat_map(|x| &x.2);
                if own.any(|x| end.along(x) > DRAWN_EPS) {
                    carried_past.push(i);
                } else {
                    as_a_gable |= over.contains(&round) && lower(eave(beside), eave(round));
                    end = end_of(false);
                }
            }
            if !end.tip {
                behind = stretches(&end, w, &below, &sides);
            }
            if behind.is_empty() {
                continue;
            }
            let (near, own) = under_band(&end, &behind, &below, outside);
            if near.is_empty() {
                continue;
            }
            for (o, band, base) in surfaces(&end, &behind) {
                // Past the end it is carried over the lower roof. In front of
                // the wall itself the wall's own planes have their pieces, a
                // plane beside them is its own; in front of a wall whose own
                // plane is no roof all have theirs.
                let mut before: Vec<Poly> = Vec::new();
                if !end.passed && !end.over.contains(&o) {
                    before.extend(base.iter().map(|x| end.before(x)));
                    // A run of planes that goes on past both ends is there
                    // once in front of the wall.
                    for (_, _, there) in
                        (in_front.iter()).filter(|x| x.0 == i && one_as_drawn(&x.1, &band.plane))
                    {
                        for t in there {
                            crate::work::tick(before.len());
                            before = before.iter().flat_map(|x| cut_out(x, t)).collect();
                        }
                    }
                    before.retain(|x| area(x) > POINT_EPS_SQ);
                } else if end.tip {
                    // Of the planes a half-hip has in front of it there is more
                    // only where the faces on its wall line leave it open.
                    before.extend(base.iter().map(|x| end.before(x)));
                    let there =
                        |c: &&Cell| c.kind == Kind::Gable || c.kind == Kind::Front && c.g == i;
                    for x in outside.iter().filter(there).flat_map(|c| &c.pieces) {
                        crate::work::tick(before.len());
                        before = before.iter().flat_map(|y| cut_out(y, x)).collect();
                    }
                    before.retain(|x| area(x) > POINT_EPS_SQ);
                }
                let mut base: Vec<Poly> = base.iter().map(|x| end.beyond(x)).collect();
                base.retain(|x| area(x) > POINT_EPS_SQ);
                // Where the band is the lower roof's own plane it is no band
                // carried over it.
                for (pl, t) in near.iter().map(|x| (x.0, x.1)).chain(own.iter().copied()) {
                    if one_as_drawn(pl, &band.plane) {
                        crate::work::tick(base.len());
                        base = base.iter().flat_map(|x| cut_out(x, t)).collect();
                    }
                }
                let mut pieces = over_lower_roof(base, &band.plane, &near)?;
                if !before.is_empty() && !end.over.contains(&o) {
                    in_front.push((i, band.plane, before.clone()));
                }
                pieces.extend(before);
                if pieces.is_empty() {
                    continue;
                }
                if behind.iter().any(|b| b.valley) {
                    doubt.known(Some(Refusal::NotCarried))?;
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
                    joined_to: sides_behind(&end, &behind, &below, &sides, &band.plane),
                    into: None,
                });
            }
        }
    }
    let bare = |i: usize| {
        let before = |c: &&Cell| c.kind == Kind::Gable || c.kind == Kind::Front && c.g == i;
        let all = outside.iter().filter(before).chain(&out);
        let roofed: Vec<Poly> = all.flat_map(|c| c.pieces.iter().cloned()).collect();
        wide(&front_left(groups, i, &roofed))
    };
    let undecided = |&i: &usize| as_a_gable || !carried_past.contains(&i) || bare(i);
    doubt.known((open.iter().any(undecided)).then_some(Refusal::GableUndecided))?;
    for c in outside.iter_mut() {
        // What is in front of such a half-hip lies in the overhang of a wall with
        // the half-hip's height for its eave: what has a lower one runs under it.
        if let Some(i) = c
            .into
            .filter(|i| c.kind == Kind::Gable && carried_past.contains(i))
        {
            c.over_e = groups[i].profile.first_knot().unwrap_or(f64::NAN);
        }
    }
    // In front of the wall the lower of the two planes is the roof, as round
    // an outside corner (`cells`): the pieces there of the wall and of its
    // neighbours end where the plane beside goes on.
    for (i, plane, pieces) in &in_front {
        for c in outside.iter_mut() {
            if !(c.kind == Kind::Front && c.g == *i || c.into == Some(*i)) {
                continue;
            }
            for x in pieces {
                c.pieces = less_where_above(std::mem::take(&mut c.pieces), x, &c.plane, plane);
            }
        }
    }
    Ok(out)
}

/// Whether one of the planes `own` of the wall of frame `f` has a side on its wall
/// line longer than `DRAWN_EPS`.
fn on_its_line(f: &Frame, own: &[Band], below: &[(Plane, Poly, f64, usize)]) -> bool {
    crate::work::tick(below.len());
    below.iter().any(|(pl, t, _, _)| {
        own.iter().any(|b| one_as_drawn(pl, &b.plane))
            && side_on_line(f, t).is_some_and(|(p, q)| {
                let (a, b) = (f.s(p), f.s(q));
                a.max(b).min(f.len) - a.min(b).max(0.0) > DRAWN_EPS
            })
    })
}

/// The roof under the band past `end`: the faces of the walls' roof `below`
/// and the pieces `outside` that stand in the band, as far as they lie along
/// it without a gap and in front of `behind`; and the pieces of the band's
/// own planes in front of other walls (all others where the wall's own plane
/// is no roof).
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
        if !(under || end.passed || end.of_band(&c.plane)) {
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
/// lowest of the planes there. Beyond the eave of a plane that goes on from the
/// band's behind the wall line nothing higher than that plane goes on.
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
                        // Below the eave of a plane beside, too: it is no roof there,
                        // and a higher one beyond it would hang in the air.
                        let mut other = *other;
                        if b.beside.contains(&q) && other.seg == 1 {
                            other.lo = f64::NEG_INFINITY;
                        }
                        let within = in_band(&end.frames[q], &other, &past);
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

/// The `sides` on the band's wall line past `end`, in `behind`, of the pieces
/// of the walls' roof `below` of the plane `band`.
fn sides_behind(
    end: &End<'_>,
    behind: &[Stretch],
    below: &[(Plane, Poly, f64, usize)],
    sides: &[OnLine],
    band: &Plane,
) -> Vec<Poly> {
    sides
        .iter()
        .filter(|s| one_as_drawn(&below[s.piece].0, band))
        .filter(|s| behind.iter().any(|x| s.lo.max(x.lo) < s.hi.min(x.hi)))
        .map(|s| vec![(end.at(s.lo), Tag::Inner), (end.at(s.hi), Tag::Inner)])
        .collect()
}

/// A part of the band's wall line, from `lo` to `hi` past the wall's end, just
/// inside which the piece `piece` of the walls' roof stands.
struct OnLine {
    piece: usize,
    lo: f64,
    hi: f64,
}

/// Where the pieces `below` of the walls' roof stand just inside the band's
/// wall line, from the wall's far end to the next wall on that line, whose
/// overhang is its own: all of the line that a piece reaches from inside, but
/// where its plane goes on across the line. There it is the roof on both sides
/// and nothing is carried out from it. (Whether a side of a piece lies on the
/// line depends only on how the face is cut into pieces.)
fn sides_on_line(end: &End<'_>, below: &[(Plane, Poly, f64, usize)]) -> Vec<OnLine> {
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
    let on_line = |inside: bool| -> Vec<OnLine> {
        let part = |(piece, x): (usize, &(Plane, Poly, f64, usize))| {
            let x = match inside {
                true => f.d_at_least(&x.1, 0.0),
                false => f.d_at_most(&x.1, 0.0),
            };
            // A piece that only touches the line from the other side is none.
            if x.len() < 3 || f.d(mean(&x)).abs() <= POINT_EPS {
                return None;
            }
            let (p, q) = side_on_line(f, &x)?;
            let (a, b) = (end.past(p), end.past(q));
            let (lo, hi) = (a.min(b).max(-f.len), a.max(b).min(next));
            (hi > lo).then_some(OnLine { piece, lo, hi })
        };
        below.iter().enumerate().filter_map(part).collect()
    };
    let (behind, before) = (on_line(true), on_line(false));
    crate::work::tick(behind.len() * before.len());
    let mut out = Vec::new();
    for x in behind {
        let mut rest = vec![(x.lo, x.hi)];
        let across = |o: &&OnLine| one_as_drawn(&below[o.piece].0, &below[x.piece].0);
        for o in before.iter().filter(across) {
            rest = rest
                .into_iter()
                .flat_map(|(a, b)| [(a, b.min(o.lo)), (a.max(o.hi), b)])
                .filter(|(a, b)| b - a > POINT_EPS)
                .collect();
        }
        out.extend(rest.into_iter().map(|(lo, hi)| OnLine { lo, hi, ..x }));
    }
    out
}

/// The side of the convex `t` on the wall line of the frame `f`.
fn side_on_line(f: &Frame, t: &Poly) -> Option<(V2, V2)> {
    let n = t.len();
    (0..n)
        .map(|j| (t[j].0, t[(j + 1) % n].0))
        .find(|&(p, q)| f.d(p).abs() <= POINT_EPS_X16 && f.d(q).abs() <= POINT_EPS_X16)
}

/// The stretches of the wall line that reach past `end` just inside which the
/// walls' roof `below` has one of the planes over the band, however short, with
/// those adjoining them there whose plane goes on from the band's in a hip:
/// what stands behind the band carried there, and so how wide it is
/// (`MODEL-017`). Of the `sides` on that line.
fn stretches(
    end: &End<'_>,
    w: &Roof,
    below: &[(Plane, Poly, f64, usize)],
    sides: &[OnLine],
) -> Vec<Stretch> {
    let f = end.f;
    let mut sides: Vec<Side> = sides
        .iter()
        .map(|x| {
            let (plane, _, _, label) = &below[x.piece];
            Side {
                planes: [(*plane, *label); 2],
                own: x.hi - x.lo > POINT_EPS_X16
                    && end.bs[end.i].iter().any(|b| one_as_drawn(plane, &b.plane)),
                lo: x.lo,
                hi: x.hi,
            }
        })
        .collect();
    sides.sort_by(|x, y| x.lo.total_cmp(&y.lo));
    // The sides of one plane that go on from each other are one.
    let mut faces: Vec<Side> = Vec::new();
    for x in sides {
        match faces.last_mut() {
            Some(last)
                if x.lo <= last.hi + POINT_EPS_X16
                    && (one_as_drawn(&last.planes[1].0, &x.planes[0].0)
                        || (end.of_band(&last.planes[1].0) && end.of_band(&x.planes[0].0))) =>
            {
                last.planes[1] = x.planes[1];
                last.own |= x.own;
                last.hi = last.hi.max(x.hi);
            }
            _ => faces.push(x),
        }
    }
    faces.retain(|x| x.hi - x.lo > POINT_EPS_X16);
    let mut out: Vec<Stretch> = Vec::new();
    // Along the wall itself only from the wall's own plane, or where that is
    // no roof from a plane that passes along the wall behind it.
    let starts = |x: &Side| match end.passed {
        true => passes(f, &x.planes[0].0) && x.hi.min(0.0) - x.lo > DRAWN_EPS,
        false => {
            end.of_band(&x.planes[0].0)
                && (x.own
                    || x.hi - x.lo.max(0.0) > POINT_EPS_X16
                    || end.tip && x.hi.min(0.0) - x.lo > DRAWN_EPS)
        }
    };
    for k in (0..faces.len()).filter(|&k| starts(&faces[k])) {
        // A stretch the one before it goes on to is part of it.
        if out.last().is_some_and(|x| x.hi > faces[k].lo + POINT_EPS) {
            continue;
        }
        let mut run = Stretch {
            lo: faces[k].lo,
            hi: faces[k].hi,
            beside: match end.passed {
                true => wall_of(end, w, faces[k].planes[0]).into_iter().collect(),
                false => Vec::new(),
            },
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
        // One that ends before the wall does is the wall's Front's. Of what
        // reaches past the end by less than the lines' and the pieces' own
        // probes beside a line (`BESIDE_EPS_X4`) a part would be kept, another
        // on the mirrored plan (h/2026/4905: 0.22 mm of an eave of 4.60 that
        // comes to 5.05 there, 2.5e-8 m²).
        if run.hi > BESIDE_EPS_X4 || run.valley {
            out.push(run);
        }
    }
    out
}

/// The wall whose `plane` a face of the walls' roof with the label `label` is.
fn wall_of(end: &End<'_>, w: &Roof, (plane, label): (Plane, usize)) -> Option<usize> {
    (0..end.groups.len()).find(|&o| {
        let lead = end.groups[o].lead;
        w.lead.get(lead).copied().unwrap_or(lead) == label
            && end.bs[o].iter().any(|b| one_as_drawn(&b.plane, &plane))
    })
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
    // The planes where the two meet.
    let ((xp, xl), (yp, yl)) = match b > a {
        true => (x.planes[1], y.planes[0]),
        false => (x.planes[0], y.planes[1]),
    };
    let at = if b > a { x.hi } else { x.lo };
    let from = if b > a { y.lo } else { y.hi };
    let point = |s: f64| end.at(s);
    let c = point(at);
    if (from - at).abs() > POINT_EPS_X16 || (xp.at(c) - yp.at(c)).abs() > SURFACE_EPS {
        return false;
    }
    // One that rises to a wall whose own plane is no roof ends on it.
    if end.passed && !passes(end.f, &yp) {
        return false;
    }
    let side = if at == x.hi { 1.0 } else { -1.0 } * BESIDE_EPS_X4;
    let front = point(at + side) + end.f.n * BESIDE_EPS_X4;
    crate::work::tick(below.len());
    if below.iter().any(|(pl, t, _, _)| {
        pl.at(c) > xp.at(c) - SEAM_EPS && matches!(locate_poly(t, front), Where::Inside)
    }) {
        return false;
    }
    let (Some(ox), Some(oy)) = (wall_of(end, w, (xp, xl)), wall_of(end, w, (yp, yl))) else {
        return false;
    };
    let mid = point(0.5 * (y.lo + y.hi));
    if ox != oy && xp.at(mid) < yp.at(mid) {
        run.valley |= y.hi > DRAWN_EPS;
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
        (Kind::Wrap(_) | Kind::Pass, Some(t)) => stands(t),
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
