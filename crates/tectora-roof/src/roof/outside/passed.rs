//! The overhang of an eave wall whose own plane is no roof (MODEL-017): the
//! planes that pass along the wall go on over it, those that rise to the
//! wall end on it.

use super::*;

/// The walls whose own plane is no roof, and what roofs their overhangs.
pub(super) struct Passed {
    /// The pieces in front of them.
    pub(super) cells: Vec<Cell>,
    /// For every wall whether it is one of them.
    pub(super) walls: Vec<bool>,
    /// For every wall whether the Corner zone at its start and at its end is
    /// none: no plane goes on there over the overhang of a wall that is one
    /// of them.
    pub(super) no_corner: Vec<[bool; 2]>,
}

/// What becomes of the overhang of a wall whose own plane is no roof.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Strips {
    /// The planes that pass along the wall go on over it.
    GoneOn,
    /// It is left out whole: where the roof with those planes gone on is not
    /// one outline.
    LeftOut,
}

/// Whether the plane `p` passes along the wall of frame `f` or falls away
/// beyond it. One that rises towards the wall would end beyond it in a free
/// top edge.
pub(super) fn passes(f: &Frame, p: &Plane) -> bool {
    p.g.dot(f.n) <= PARALLEL_EPS
}

/// Adjoining stretches of planes that pass along a wall, each level with the
/// one before it where they meet.
struct Span<'a> {
    lo: f64,
    hi: f64,
    on: Vec<&'a Chain>,
}

/// The walls of `groups` whose own plane is nowhere the roof: an eave wall
/// with an overhang whose run the walls' roof `w` carries on no stretch of
/// their wall lines longer than `DRAWN_EPS`, so that the wall stands above
/// every plane behind it there, and whose plane is no face of that roof
/// elsewhere either. Where all of those planes pass along the wall, its own
/// is roof beside them as long as it is somewhere the lower one over the strip
/// ([`own_is_lower`]). Over its strip lie, unless `strips` leaves it out,
/// those of them that pass along the wall ([`passes`]), each in front of its
/// own stretch of the wall line, the lowest of them where they adjoin in a
/// hip. Where two adjoin in a valley, and where a plane other than the
/// neighbour's comes to an outside corner of the wall, the roof is left
/// undecided (`doubt`).
pub(super) fn passed_walls(
    groups: &[Group],
    w: &Roof,
    runs: &[usize],
    carries: &[Vec<(f64, f64)>],
    strips: Strips,
    doubt: Doubt,
) -> Result<Passed, RoofError> {
    let m = groups.len();
    let frames: Vec<Frame> = groups.iter().map(Frame::of).collect();
    let carried = |r: usize| {
        (0..m).any(|g| runs[g] == r && carries[g].iter().any(|&(a, b)| b - a > DRAWN_EPS))
    };
    let mut out = Passed {
        cells: Vec::new(),
        walls: vec![false; m],
        no_corner: vec![[false; 2]; m],
    };
    for (i, g) in groups.iter().enumerate() {
        crate::work::tick(m);
        if !g.eave_wall
            || g.overhang <= POINT_EPS
            || carried(runs[i])
            || has_face(groups, w, carries, i)
        {
            continue;
        }
        let f = &frames[i];
        let mut chains = chains_on(groups, &frames, w, i)?;
        chains.retain(|c| c.hi - c.lo > DRAWN_EPS);
        chains.sort_by(|a, b| a.lo.total_cmp(&b.lo));
        if !is_crossed(f, &chains) && own_is_lower(g, f, &chains) {
            continue;
        }
        out.walls[i] = true;
        let spans = match strips {
            Strips::GoneOn => spans(f, &chains, doubt)?,
            Strips::LeftOut => Vec::new(),
        };
        for (at_end, k) in [(false, (i + m - 1) % m), (true, (i + 1) % m)] {
            let (a, b) = if at_end { (i, k) } else { (k, i) };
            if !convex(&groups[a], &groups[b]) || groups[k].overhang <= POINT_EPS {
                continue;
            }
            let last = match at_end {
                true => spans.last().filter(|s| s.hi >= f.len - POINT_EPS_X16),
                false => spans.first().filter(|s| s.lo <= POINT_EPS_X16),
            };
            let Some(span) = last else {
                out.no_corner[i][usize::from(at_end)] = true;
                out.no_corner[k][usize::from(!at_end)] = true;
                continue;
            };
            let there = if at_end {
                span.on.last()
            } else {
                span.on.first()
            };
            // By plane: another wall of the neighbour's plane may name it.
            let of_k = bands(&groups[k], &frames[k]);
            let its = |c: &&Chain| of_k.iter().any(|b| one_as_drawn(&b.plane, &c.band.plane));
            if !there.is_some_and(its) {
                doubt.known(Some(Refusal::NotCarried))?;
            }
        }
        for s in &spans {
            in_front(groups, runs, &frames, i, s, &mut out.cells);
        }
    }
    Ok(out)
}

/// Whether one of the planes behind the wall of frame `f` rises to it: gone
/// on with it would cross the wall, which stands above it.
fn is_crossed(f: &Frame, chains: &[Chain]) -> bool {
    chains.iter().any(|c| !passes(f, &c.band.plane))
}

/// Whether the plane of the wall `g` lies below one of those behind it
/// somewhere over its strip.
fn own_is_lower(g: &Group, f: &Frame, chains: &[Chain]) -> bool {
    let own = bands(g, f);
    chains.iter().any(|c| {
        let strip = f.rect(c.lo, c.hi, -g.overhang, 0.0);
        own.iter().any(|b| {
            let within = in_band(f, b, &strip);
            !within.is_empty() && area(&above(&within, &c.band.plane, &b.plane)) > BARE_EPS
        })
    })
}

/// Whether the plane of the wall `i`, which its run carries on no wall line,
/// is a face of the walls' roof `w` all the same, away from the wall. A face
/// reported under a wall in its line may be that wall's where it carries the
/// plane.
fn has_face(groups: &[Group], w: &Roof, carries: &[Vec<(f64, f64)>], i: usize) -> bool {
    let label = |g: usize| w.lead.get(groups[g].lead).copied();
    let of_another =
        (0..groups.len()).any(|g| g != i && label(g) == label(i) && !carries[g].is_empty());
    crate::work::tick(groups.len() + w.faces.len());
    !of_another
        && w.faces
            .iter()
            .any(|f| Some(f.wall) == label(i) && f.area > BARE_EPS)
}

/// The `chains` that pass along the wall of frame `f`, joined where they
/// adjoin at one height; a stretch no longer than `DRAWN_EPS` between two of
/// them or at an end of the wall is not drawn and goes to them.
fn spans<'a>(f: &Frame, chains: &'a [Chain], doubt: Doubt) -> Result<Vec<Span<'a>>, RoofError> {
    let mut out: Vec<Span<'a>> = Vec::new();
    for c in chains.iter().filter(|c| passes(f, &c.band.plane)) {
        let lo = if c.lo <= DRAWN_EPS { 0.0 } else { c.lo };
        let hi = if c.hi >= f.len - DRAWN_EPS {
            f.len
        } else {
            c.hi
        };
        if let Some(s) = out.last_mut()
            && lo - s.hi <= DRAWN_EPS
            && let Some(b) = s.on.last()
        {
            let at = f.at(lo, 0.0);
            let mid = f.at(0.5 * (lo + hi), 0.0);
            let (p, q) = (&b.band.plane, &c.band.plane);
            if (p.at(at) - q.at(at)).abs() <= DRAWN_EPS {
                if p.at(mid) < q.at(mid) - SEAM_EPS && b.o != c.o {
                    doubt.known(Some(Refusal::NotCarried))?;
                }
                s.hi = hi;
                s.on.push(c);
                continue;
            }
        }
        out.push(Span {
            lo,
            hi,
            on: vec![c],
        });
    }
    Ok(out)
}

/// The pieces of the span `s` in front of the wall `i`, to `cells`: of its
/// planes the lowest over every point.
fn in_front(
    groups: &[Group],
    runs: &[usize],
    frames: &[Frame],
    i: usize,
    s: &Span<'_>,
    cells: &mut Vec<Cell>,
) {
    let f = &frames[i];
    let strip = f.rect(s.lo, s.hi, -groups[i].overhang, 0.0);
    let eave = |g: usize| groups[g].profile.first_knot().unwrap_or(f64::NAN);
    for (k, c) in s.on.iter().enumerate() {
        crate::work::tick(s.on.len());
        let same = |o: &Chain| o.o == c.o && o.band.seg == c.band.seg;
        if s.on[..k].iter().any(|o| same(o)) {
            continue;
        }
        let mut pieces = vec![in_band(&frames[c.o], &c.band, &strip)];
        if pieces[0].is_empty() {
            continue;
        }
        for o in s.on.iter().filter(|o| o.o != c.o) {
            let within = in_band(&frames[o.o], &o.band, &strip);
            if !within.is_empty() {
                pieces = less_where_above(pieces, &within, &c.band.plane, &o.band.plane);
            }
        }
        pieces.retain(|x| area(x) > POINT_EPS_SQ);
        if pieces.is_empty() {
            continue;
        }
        cells.push(Cell {
            g: c.o,
            seg: c.band.seg,
            slope: c.band.slope,
            plane: c.band.plane,
            e: eave(c.o),
            // It lies in the overhang of the wall it goes on over.
            over_e: eave(i),
            kind: Kind::Pass,
            bbox: poly_bounds(&pieces),
            pieces,
            run: runs[c.o],
            joined_to: s
                .on
                .iter()
                .filter(|o| same(o))
                .map(|o| vec![(o.side.0, Tag::Inner), (o.side.1, Tag::Inner)])
                .collect(),
            into: Some(i),
        });
    }
}
