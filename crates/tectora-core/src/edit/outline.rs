//! A building's outline given anew (MCP `set_outline`): which of its old
//! walls each new wall is (`INP-007`).

use std::collections::HashMap;
use std::f64::consts::TAU;

use crate::geom::{Point2, signed_area};
use crate::model::{EdgeDef, MARKER_LEN, MAX_PART_WALLS, RoofPart, taken_outline};

/// Corners this near are one, m: a corner written to millimetres.
const SAME_CORNER: f64 = 1e-3;
/// A corner of a building that was moved lands on one this near, m: each of the
/// two is written to millimetres.
const LANDS: f64 = 2.0 * SAME_CORNER;
/// A corner this near to an old one is that corner for a wall that starts or
/// ends there, and walls this far apart lie along one line, m: corners written
/// to centimetres.
const SAME_LINE: f64 = 0.01;
/// What the arithmetic may add to a distance of just [`SAME_LINE`], m.
const NOISE: f64 = 1e-9;
/// Cosine of the turn up to which two walls run one way (2.5 degrees).
const PARALLEL: f64 = 0.999;
/// Cosine of the turn a wall may take when one of its corners is moved.
const ONE_WAY: f64 = 0.5;
/// How far a corner may lie off by rounding, m: written to centimetres.
const AS_IT_WAS: f64 = 0.02;
/// Corners this near to the old ones (root mean square) are the same building
/// in another place, m: written to tenths of a metre.
const EXACT: f64 = 0.1;
/// A building turned by less was corrected, not turned (1 and 5 degrees).
const NO_TURN: f64 = 0.0175;
const SMALL_TURN: f64 = 0.0873;
/// How far the end of a short wall may be corrected sideways, m.
const STEP: f64 = 0.1;

/// A wall from its start to its end.
pub(crate) type Wall = (Point2, Point2);

/// How a new wall may be an old one, the surest first.
#[derive(Clone, Copy)]
enum Same {
    /// Between the same two corners, the same way.
    Corners,
    /// Along the same line the same way.
    Line,
    /// From the same first corner, or to the same last one, one way.
    Start,
    End,
}

const PLACES: [Same; 4] = [Same::Corners, Same::Line, Same::Start, Same::End];

/// The usual eave of `part`, for a wall that is none of its walls: the eave
/// definition most of its walls have, of two as common the one with more
/// length. Never a gable; `None` where all walls are.
pub fn default_wall(part: &RoofPart) -> Option<EdgeDef> {
    let n = part.edges.len();
    let mut seen: Vec<(EdgeDef, usize, f64)> = Vec::new();
    crate::work::tick(n);
    for (i, e) in part.edges.iter().enumerate() {
        if e.is_gable() || e.direction_rad.is_some() {
            continue;
        }
        let plain = EdgeDef {
            start: Point2::new(0.0, 0.0),
            half_hip: None,
            source: None,
            ..e.clone()
        };
        let long = e.start.distance(part.edges[(i + 1) % n].start);
        match seen.iter_mut().find(|s| s.0 == plain) {
            Some(s) => {
                s.1 += 1;
                s.2 += long;
            }
            None => seen.push((plain, 1, long)),
        }
    }
    // The first of equals: `max_by` would take the last.
    (seen.into_iter().rev())
        .max_by(|a, b| a.1.cmp(&b.1).then(a.2.total_cmp(&b.2)))
        .map(|s| s.0)
}

/// Which wall of the old outline each wall of the new one is
/// ([`match_walls`]).
///
/// The walls are those of the building after the call, `new.edges`. Their order
/// is not always that of the points given: these are put counter-clockwise, and
/// for the same corners the building keeps its stored order, so that `from` is
/// then the identity. The old numbers are those of the building as it was
/// stored. Where several walls name one old wall, the one that is not in
/// `new_walls` is that wall and the others are pieces cut off it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WallMatch {
    /// For each wall of the new outline the number of the old wall whose
    /// definition it has, counted as the old building has them stored; `None`
    /// for a wall that got none and is new.
    pub from: Vec<Option<usize>>,
    /// The walls that are no old one, by their numbers in the building
    /// after the call: those without one, and the pieces cut off an old one.
    pub new_walls: Vec<usize>,
}

/// [`match_walls`], of which only the walls that are new are wanted.
pub fn keep_walls(old: &RoofPart, new: &mut RoofPart, fresh: &EdgeDef) -> Vec<usize> {
    match_walls(old, new, fresh).new_walls
}

/// Gives each wall of `new` (its corners; it runs counter-clockwise) the
/// definition of the wall of `old` it is, and returns which one that was; the
/// walls that are no old one take `fresh`.
///
/// The same corners are the same building, from whichever one they are listed:
/// its walls stay as they are stored, in their order. A building that was
/// moved is matched where it stands now ([`moved_onto`]), so an outline moved
/// and changed in one call is the one changed in place and then moved.
///
/// An outline that is the old one moved, turned, scaled, mirrored or corrected
/// (`whole`) keeps its walls in their order, direction changes too. Else each
/// wall is the one between the same two corners, else the one it lies along by
/// the longest piece, else the one with one of its corners, else the one that
/// stood in its position between walls that are found, if that can be told
/// ([`by_position`]). An old wall is one new wall, so of a wall cut in two the
/// longer piece keeps the roof. Neither the first corner nor the way round the
/// outline is given changes any of this.
///
/// The roof goes on past a new wall (`PROD-013`) only where it is made of old
/// walls that all continued: one, a piece of one, which takes its definition
/// too, or several made one. Where it is unclear which it is, it does not.
pub fn match_walls(old: &RoofPart, new: &mut RoofPart, fresh: &EdgeDef) -> WallMatch {
    let stored = old;
    let mut old = old.clone();
    old.normalize_ccw();
    let corners = new.outline();
    let all = old.edges.len();
    // Turned round, the last wall is the first.
    let back = signed_area(&stored.outline()) < 0.0;
    let number = |i: usize| if back { all - 1 - i } else { i };
    let known = |edges: &[Placed]| WallMatch {
        from: edges.iter().map(|&(i, _)| Some(number(i))).collect(),
        new_walls: Vec::new(),
    };
    match same_corners(&old, &corners) {
        Some(Corners::Exactly) => {
            new.edges = stored.edges.clone();
            return WallMatch {
                from: (0..all).map(Some).collect(),
                new_walls: Vec::new(),
            };
        }
        Some(Corners::Nearly(edges)) => {
            let found = known(&edges);
            new.edges = unnumbered(edges);
            return found;
        }
        None => {}
    }
    let stays = stays(&old, new);
    if let Some(moved) = moved_onto(&old, new) {
        old = moved;
        // Moved and no more, its direction changes listed too.
        let edges = match same_corners(&old, &corners) {
            Some(Corners::Exactly) => Some(old.edges.iter().cloned().enumerate().collect()),
            Some(Corners::Nearly(edges)) => Some(edges),
            None => None,
        };
        if let Some(mut edges) = edges {
            let (n, at) = (edges.len(), |e: &Placed| e.1.start == corners[0]);
            let first = (0..n).find(|&i| at(&edges[i]) && !at(&edges[(i + n - 1) % n]));
            edges.rotate_left(first.unwrap_or(0));
            let found = known(&edges);
            new.edges = unnumbered(edges);
            return found;
        }
    }
    // The same shape in the same place, its corners elsewhere on it.
    let one = one_shape(&Walls::of(&old).corners, &corners);
    if let Some(edges) = whole(&old, &corners, one || stays) {
        let mut found = known(&edges);
        new.edges = unnumbered(edges);
        if one {
            for (k, i) in continue_in_place(&old, new) {
                take_piece(&mut found.from, &mut found.new_walls, k, number(i));
            }
        }
        return found;
    }
    let mut from = wall_by_wall(&old, new, fresh);
    let mut new_walls = (0..from.len()).filter(|&k| from[k].is_none()).collect();
    for (k, i) in continue_in_place(&old, new) {
        take_piece(&mut from, &mut new_walls, k, i);
    }
    for i in from.iter_mut().flatten() {
        *i = number(*i);
    }
    WallMatch { from, new_walls }
}

/// Wall `k` has the definition of the old wall `i` now, a piece of which it is:
/// it is new if another wall, one that is not new itself, is that one already.
fn take_piece(from: &mut [Option<usize>], new_walls: &mut Vec<usize>, k: usize, i: usize) {
    let mut others = (0..from.len()).filter(|&o| o != k && !new_walls.contains(&o));
    if others.any(|o| from[o] == Some(i)) && !new_walls.contains(&k) {
        new_walls.push(k);
        new_walls.sort_unstable();
    }
    from[k] = Some(i);
}

/// A wall on its new corner, with the number it had.
type Placed = (usize, EdgeDef);

fn unnumbered(edges: Vec<Placed>) -> Vec<EdgeDef> {
    edges.into_iter().map(|e| e.1).collect()
}

/// Whether `old` still stands in `new` ([`still_there`]).
fn stays(old: &RoofPart, new: &RoofPart) -> bool {
    let (was, to) = (Walls::of(old).corners, Walls::of(new).corners);
    to.len() <= MAX_PART_WALLS
        && was.iter().chain(&to).all(finite)
        && still_there(&Corner::of(&was), &Corner::of(&to))
}

/// `old` where `new` stands, if it was moved: by the shift that puts the most
/// of its corners on corners of `new` of the same kind. `None` where it is
/// [`still_there`], or where that is no shift or puts fewer than two there. A
/// corner that lands is the new one to the last digit. O(n m).
pub(crate) fn moved_onto(old: &RoofPart, new: &RoofPart) -> Option<RoofPart> {
    let (was, to) = (Walls::of(old).corners, Walls::of(new).corners);
    // More corners than a building may have are refused later on.
    if to.len() > MAX_PART_WALLS || !was.iter().chain(&to).all(finite) {
        return None;
    }
    let (corners, now) = (Corner::of(&was), Corner::of(&to));
    if still_there(&corners, &now) {
        return None;
    }
    let by = shift(&corners, &now)?;
    crate::work::tick(old.edges.len() * to.len());
    let mut out = old.clone();
    for e in &mut out.edges {
        let at = Point2::new(e.start.x + by.x, e.start.y + by.y);
        let nearest = to
            .iter()
            .min_by(|a, b| at.distance(**a).total_cmp(&at.distance(**b)));
        e.start = nearest
            .filter(|c| at.distance(**c) <= LANDS)
            .copied()
            .unwrap_or(at);
    }
    Some(out)
}

/// A corner of a building. Two are of the same kind where the wall that ends
/// there and the one that starts there run the same ways.
struct Corner {
    at: Point2,
    /// Which way the wall that ends there and the one that starts there run.
    ways: [[f64; 2]; 2],
}

impl Corner {
    /// The corners of the outline `p`, the building on the left of its walls
    /// whichever way round `p` goes.
    fn of(p: &[Point2]) -> Vec<Self> {
        let mut p = p.to_vec();
        if signed_area(&p) < 0.0 {
            p.reverse();
        }
        let n = p.len();
        // No number for a wall without length, which runs no way.
        let way = |a: Point2, b: Point2| {
            let long = a.distance(b);
            [(b.x - a.x) / long, (b.y - a.y) / long]
        };
        (0..n)
            .map(|i| Self {
                at: p[i],
                ways: [way(p[(i + n - 1) % n], p[i]), way(p[i], p[(i + 1) % n])],
            })
            .collect()
    }

    fn same_kind(&self, other: &Self) -> bool {
        (self.ways.iter().zip(&other.ways)).all(|(a, b)| a[0] * b[0] + a[1] * b[1] > PARALLEL)
    }
}

/// Whether two corners are one where each may be written to centimetres.
fn same_place(a: Point2, b: Point2) -> bool {
    a.distance(b) <= SAME_LINE + NOISE
}

/// Whether the building `was` still stands in `now`: a wall lies between the
/// same two corners, the building on the same side, or a corner of the same
/// kind is where it was. One moved by just its own width has old corners too,
/// but of another kind, as it lies on their other side.
fn still_there(was: &[Corner], now: &[Corner]) -> bool {
    crate::work::tick(was.len() * now.len());
    let (n, m) = (was.len(), now.len());
    let near = |i: usize, j: usize| same_place(was[i].at, now[j].at);
    (0..n).any(|i| {
        (0..m).any(|j| {
            let (next, end) = ((i + 1) % n, (j + 1) % m);
            let long = now[j].at.distance(now[end].at) > 2.0 * SAME_LINE;
            near(i, j) && (was[i].same_kind(&now[j]) || (long && near(next, end)))
        })
    })
}

/// The shift of [`moved_onto`] between the corners `was` and `now`: every pair
/// of an old and a new corner of the same kind votes for the shift between
/// them. Of several with as many votes, none among them, it is the shortest,
/// then the first by (x, y).
fn shift(was: &[Corner], now: &[Corner]) -> Option<Point2> {
    // Each vote is counted in its square and in those beside it.
    crate::work::tick(10 * was.len() * now.len());
    let square = |v: Point2| ((v.x / LANDS).floor() as i64, (v.y / LANDS).floor() as i64);
    let mut votes: HashMap<(i64, i64), Vec<(usize, Point2)>> = HashMap::new();
    for (i, a) in was.iter().enumerate() {
        for b in now.iter().filter(|b| a.same_kind(b)) {
            let by = Point2::new(b.at.x - a.at.x, b.at.y - a.at.y);
            votes.entry(square(by)).or_default().push((i, by));
        }
    }
    // The votes of one shift may lie on both sides of a border between
    // squares: they are gathered round the middle of one square's, and again
    // round theirs.
    let gathered = |at: Point2| -> Vec<(usize, Point2)> {
        let (x, y) = square(at);
        (-1..=1)
            .flat_map(|dx| (-1..=1).map(move |dy| (x.saturating_add(dx), y.saturating_add(dy))))
            .filter_map(|s| votes.get(&s))
            .flatten()
            .filter(|(_, by)| by.distance(at) <= LANDS)
            .copied()
            .collect()
    };
    let mean = |of: &[(usize, Point2)]| {
        let points: Vec<Point2> = of.iter().map(|v| v.1).collect();
        middle(&points)
    };
    let mut counted: Vec<(usize, Point2)> = Vec::new();
    for square in votes.values() {
        let first = gathered(mean(square));
        if first.len() < 2 {
            continue;
        }
        let at = mean(&first);
        // An old corner lands once, however many new ones lie there.
        let mut corners: Vec<usize> = gathered(at).iter().map(|v| v.0).collect();
        corners.sort_unstable();
        corners.dedup();
        counted.push((corners.len(), at));
    }
    let most = counted.iter().map(|c| c.0).max().filter(|&n| n >= 2)?;
    let mut best: Vec<Point2> = (counted.iter().filter(|c| c.0 == most))
        .map(|c| c.1)
        .collect();
    // Figures that differ by the rounding of the corners only are equal, and
    // the order of the votes in memory decides nothing.
    let long = |v: &Point2| v.x.hypot(v.y);
    let keys: [&dyn Fn(&Point2) -> f64; 3] = [&long, &|v| v.x, &|v| v.y];
    for key in keys {
        let least = best.iter().map(key).fold(f64::INFINITY, f64::min);
        best.retain(|v| key(v) <= least + SAME_CORNER);
    }
    let by = (best.into_iter()).min_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)))?;
    // So near to none it is no move.
    (long(&by) > 2.0 * LANDS).then_some(by)
}

/// Whether the outlines `a` and `b` are one line in the plan: the corners of
/// each lie on the walls of the other.
fn one_shape(a: &[Point2], b: &[Point2]) -> bool {
    crate::work::tick(2 * a.len() * b.len());
    let on = |p: Point2, (s, e): Wall| {
        let long = s.distance(e);
        let (ux, uy) = ((e.x - s.x) / long, (e.y - s.y) / long);
        let (x, y) = (p.x - s.x, p.y - s.y);
        let along = x * ux + y * uy;
        let off = (y * ux - x * uy).abs();
        off <= SAME_LINE + NOISE && along >= -SAME_LINE - NOISE && along <= long + SAME_LINE + NOISE
    };
    let lies = |of: &[Point2], walls: &[Wall]| of.iter().all(|&p| walls.iter().any(|&w| on(p, w)));
    lies(a, &walls(b)) && lies(b, &walls(a))
}

/// Judges the walls of `new` that lie wholly along walls of `old` by these:
/// such a wall continues only where all of them did. A piece of a continuing
/// wall that got another definition gets the one of that wall. Returns these
/// pieces, each with that wall's index; the other walls stay as they are.
fn continue_in_place(old: &RoofPart, new: &mut RoofPart) -> Vec<(usize, usize)> {
    let kept = Walls::of(old);
    let was = walls(&kept.corners);
    let now = walls(&new.outline());
    crate::work::tick(was.len() * now.len());
    let mut out = Vec::new();
    for (k, w) in now.iter().enumerate() {
        // The old walls it lies along, each with how much of it.
        let along: Vec<(usize, f64)> = (was.iter().zip(&kept.index))
            .filter_map(|(o, &i)| {
                let shared = -apart(Same::Line, o, w)?;
                // What is only a corner written to centimetres is no piece.
                (shared > AS_IT_WAS).then_some((i, shared))
            })
            .collect();
        let sum: f64 = along.iter().map(|a| a.1).sum();
        let e = &mut new.edges[k];
        if e.direction_rad.is_some() || along.is_empty() || sum < w.0.distance(w.1) - EXACT {
            continue;
        }
        let longest = along.iter().max_by(|a, b| a.1.total_cmp(&b.1));
        if !along.iter().all(|&(i, _)| old.edges[i].continues_roof()) {
            // A stored flag that means nothing stays as it was.
            e.roof_continues &= !e.is_gable();
        } else if let Some(&(from, _)) = longest.filter(|_| !e.continues_roof()) {
            *e = EdgeDef {
                start: e.start,
                direction_rad: None,
                source: None,
                ..old.edges[from].clone()
            };
            out.push((k, from));
        }
    }
    out
}

/// The walls of a building without its direction changes, each with its
/// index in `part.edges`, from corner to corner.
struct Walls {
    corners: Vec<Point2>,
    index: Vec<usize>,
}

impl Walls {
    fn of(part: &RoofPart) -> Self {
        let taken = taken_outline(part);
        let n = taken.len();
        let long = |i: usize| part.edges[i].start.distance(part.edges[(i + 1) % n].start);
        let index: Vec<usize> = (0..n)
            .filter(|&i| part.edges[i].direction_rad.is_none() || long(i) > MARKER_LEN)
            .collect();
        Self {
            corners: index.iter().map(|&i| taken[i]).collect(),
            index,
        }
    }

    /// The walls of `part` on `corners`, the first of them wall `shift`, each
    /// with the direction changes at its start, turned by `turn`.
    fn placed(&self, part: &RoofPart, corners: &[Point2], shift: usize, turn: f64) -> Vec<Placed> {
        let (n, all) = (self.index.len(), part.edges.len());
        let mut out = Vec::with_capacity(all);
        for (k, &start) in corners.iter().enumerate() {
            let j = (k + shift) % n;
            let to = self.index[j];
            let mut i = (self.index[(j + n - 1) % n] + 1) % all;
            loop {
                let e = &part.edges[i];
                let e = EdgeDef {
                    start,
                    direction_rad: e.direction_rad.map(|d| match turn {
                        0.0 => d,
                        _ => (d + turn).rem_euclid(TAU),
                    }),
                    ..e.clone()
                };
                out.push((i, e));
                if i == to {
                    break;
                }
                i = (i + 1) % all;
            }
        }
        if shift == 0 {
            // The stored order: a direction change after the last wall stays there.
            let last = self.index[n - 1] + 1;
            out.rotate_left((all - last) % all);
        }
        out
    }
}

/// What [`same_corners`] says of an outline of the same corners.
enum Corners {
    /// Each is where it was.
    Exactly,
    /// The walls on them, in the order they had.
    Nearly(Vec<Placed>),
}

/// `old` where `corners` are its own, from whichever one: with its direction
/// changes, listed once or twice, and its first wall the first.
fn same_corners(old: &RoofPart, corners: &[Point2]) -> Option<Corners> {
    let n = corners.len();
    let first = |was: &[Point2], near: fn(Point2, Point2) -> bool| {
        if was.len() != n {
            return None;
        }
        crate::work::tick(n);
        (0..n).find(|&s| (0..n).all(|k| near(corners[(k + s) % n], was[k])))
    };
    let (all, walls) = (old.outline(), Walls::of(old));
    let same = |a: Point2, b: Point2| a.x == b.x && a.y == b.y;
    if n > 0 && (first(&all, same).is_some() || first(&walls.corners, same).is_some()) {
        return Some(Corners::Exactly);
    }
    let near = |a: Point2, b: Point2| a.distance(b) <= SAME_CORNER;
    let from = |s: usize| {
        let mut corners = corners.to_vec();
        corners.rotate_left(s);
        corners
    };
    if let Some(s) = first(&all, near) {
        let edges =
            (old.edges.iter().zip(from(s))).map(|(e, start)| EdgeDef { start, ..e.clone() });
        return Some(Corners::Nearly(edges.enumerate().collect()));
    }
    let s = first(&walls.corners, near)?;
    Some(Corners::Nearly(walls.placed(old, &from(s), 0, 0.0)))
}

/// One way to read an outline as the old one: its first wall is the old wall
/// `shift`, the building turned by `turn` (radians) and moved.
#[derive(Clone, Copy)]
struct Reading {
    shift: usize,
    turn: f64,
    /// How far its corners lie off the old ones then, m (root mean square).
    off: f64,
    /// Larger or smaller along the axes of the building or the plan, and else
    /// the old one.
    scaled: bool,
}

/// The edges of `old` on `corners` where these are its outline moved, turned,
/// scaled, mirrored or corrected a little; `None` where they are not. One that
/// `stands` where the old one did was not turned or mirrored.
fn whole(old: &RoofPart, corners: &[Point2], stands: bool) -> Option<Vec<Placed>> {
    let walls = Walls::of(old);
    let n = corners.len();
    if walls.corners.len() != n || n < 3 || !corners.iter().all(finite) {
        return None;
    }
    let all = readings(&walls.corners, corners);
    let by_off = |a: &&Reading, b: &&Reading| a.off.total_cmp(&b.off);
    let place = |r: &Reading| {
        let mut edges = walls.placed(old, corners, r.shift, turn_of(r));
        if !still(r) && r.off > EXACT {
            // Turned and of another size it may as well be another wall.
            edges.iter_mut().for_each(|e| e.1.roof_continues = false);
        }
        Some(edges)
    };
    // Not turned: an outline runs all the way round once, so from one corner
    // at most each wall runs as it did.
    let unturned = all.iter().filter(|r| still(r)).min_by(by_off);
    let exact = |r: &Reading| r.off <= AS_IT_WAS;
    if stands || unturned.is_some_and(exact) {
        return unturned.and_then(place);
    }
    if let Some(r) = best(&all, exact) {
        return place(r);
    }
    // The mirror image of a building that is none itself.
    let image = super::transform::mirrored(old);
    let was = Walls::of(&image);
    let read: Vec<Reading> = (readings(&was.corners, corners).into_iter())
        .filter(exact)
        .collect();
    if let Some(r) = best(&read, |_| true) {
        let mut edges = was.placed(&image, corners, r.shift, turn_of(r));
        // The image has the walls the other way round.
        let last = old.edges.len() - 1;
        edges.iter_mut().for_each(|e| e.0 = last - e.0);
        return Some(edges);
    }
    // Nothing fits exactly: one that fits about as well not turned was
    // corrected, as a house that is nearly square may fit a little better
    // turned.
    let least = all.iter().min_by(by_off).map_or(f64::INFINITY, |r| r.off);
    let corrected = |r: &Reading| r.off <= least + EXACT + NOISE;
    if least <= EXACT && !unturned.is_some_and(corrected) {
        return best(&all, |_| true).and_then(place);
    }
    if let Some(r) = unturned {
        return place(r);
    }
    // Another size: where it stands says more than how it would fit turned.
    let between = || {
        crate::work::tick(n * n);
        let was = self::walls(&walls.corners);
        let now = self::walls(corners);
        (now.iter()).any(|w| was.iter().any(|o| apart(Same::Corners, o, w).is_some()))
    };
    let size = diagonal(corners).min(diagonal(&walls.corners));
    let stands = between();
    let may = |r: &Reading| r.scaled || (r.off <= 0.1 * size && !stands);
    let near = best(&all, may)?;
    // Turned and of another size: in the order of the list where that fits.
    let listed = all.iter().find(|r| r.shift == 0 && may(r));
    place(listed.unwrap_or(near))
}

/// Whether the building was not turned, or by no more than a correction.
fn still(r: &Reading) -> bool {
    r.turn.abs() <= SMALL_TURN
}

/// The reading of those that `may` be with the corners nearest to the old
/// ones. An outline that looks the same turned (a rectangle) has several: not
/// turned, else in the order of the list, else turned the least.
fn best(all: &[Reading], may: impl Fn(&Reading) -> bool) -> Option<&Reading> {
    let least = (all.iter().filter(|r| may(r))).fold(f64::INFINITY, |m, r| m.min(r.off));
    let rank = |r: &Reading| (!still(r), !still(r) && r.shift != 0);
    (all.iter().filter(|r| may(r) && r.off <= least + AS_IT_WAS))
        .min_by(|a, b| (rank(a).cmp(&rank(b))).then(a.turn.abs().total_cmp(&b.turn.abs())))
}

/// The turn a direction change takes with its building: none for a building
/// that only moved or was corrected.
fn turn_of(r: &Reading) -> f64 {
    if r.turn.abs() <= NO_TURN { 0.0 } else { r.turn }
}

/// Every way to read `new` as `old` in which each wall runs as it did, apart
/// from one turn of the whole building or a scale along its axes.
fn readings(old: &[Point2], new: &[Point2]) -> Vec<Reading> {
    let n = new.len();
    let vectors = |p: &[Point2]| -> Vec<[f64; 2]> {
        let to = |(a, b): Wall| [b.x - a.x, b.y - a.y];
        walls(p).into_iter().map(to).collect()
    };
    let (o, w) = (vectors(old), vectors(new));
    if o.iter()
        .chain(&w)
        .any(|v| v[0].hypot(v[1]) <= 2.0 * SAME_CORNER)
    {
        return Vec::new();
    }
    let (co, cw) = (middle(old), middle(new));
    // The longest old wall, along which the building is scaled.
    let main = (o.iter().copied()).fold([0.0; 2], |m: [f64; 2], v| {
        if v[0].hypot(v[1]) > m[0].hypot(m[1]) + SAME_CORNER {
            v
        } else {
            m
        }
    });
    crate::work::tick(3 * n * n);
    (0..n)
        .filter_map(|shift| {
            let pair = |k: usize| (o[(k + shift) % n], w[k]);
            let scaled = scale(&pair, n, main);
            let turn = match turn(&pair, n) {
                Some(t) => t,
                None => scaled?,
            };
            let (sin, cos) = turn.sin_cos();
            let sum: f64 = (0..n)
                .map(|k| {
                    let q = old[(k + shift) % n];
                    let (x, y) = (q.x - co.x, q.y - co.y);
                    let (dx, dy) = (new[k].x - cw.x, new[k].y - cw.y);
                    (x * cos - y * sin - dx).powi(2) + (x * sin + y * cos - dy).powi(2)
                })
                .sum();
            let off = (sum / n as f64).sqrt();
            off.is_finite().then_some(Reading {
                shift,
                turn,
                off,
                scaled: scaled.is_some(),
            })
        })
        .collect()
}

/// The turn (radians) that all walls of `pair` (the old and the new one) share.
fn turn(pair: &impl Fn(usize) -> ([f64; 2], [f64; 2]), n: usize) -> Option<f64> {
    let both = |k: usize| {
        let (o, w) = pair(k);
        (w[0] * o[0] + w[1] * o[1], w[1] * o[0] - w[0] * o[1])
    };
    let (x, y) = (0..n).map(both).fold((0.0, 0.0), |s, (c, d)| {
        let long = c.hypot(d);
        (s.0 + c / long, s.1 + d / long)
    });
    let (sin, cos) = y.atan2(x).sin_cos();
    let runs = |k: usize| {
        let (o, w) = pair(k);
        let (ox, oy) = (o[0] * cos - o[1] * sin, o[0] * sin + o[1] * cos);
        let (long, short) = (ox.hypot(oy), w[0].hypot(w[1]));
        let ahead = (ox * w[0] + oy * w[1]) / long;
        let aside = ((ox * w[1] - oy * w[0]) / long).abs();
        ahead > ONE_WAY * short && aside <= (SMALL_TURN.sin() * short).max(STEP)
    };
    (0..n).all(runs).then(|| y.atan2(x))
}

/// The turn (radians) of a building that is scaled along the axes of the plan
/// or along `main` and its normal, and turned, to the corner.
fn scale(pair: &impl Fn(usize) -> ([f64; 2], [f64; 2]), n: usize, main: [f64; 2]) -> Option<f64> {
    // new = a * old, by least squares over the walls.
    let (mut c, mut m) = ([0.0; 3], [[0.0; 2]; 2]);
    for (o, w) in (0..n).map(pair) {
        c = [c[0] + o[0] * o[0], c[1] + o[0] * o[1], c[2] + o[1] * o[1]];
        for (row, w) in m.iter_mut().zip(w) {
            row[0] += w * o[0];
            row[1] += w * o[1];
        }
    }
    let det = c[0] * c[2] - c[1] * c[1];
    if det.is_nan() || det <= 0.0 {
        return None;
    }
    let a = m.map(|r| {
        [
            (r[0] * c[2] - r[1] * c[1]) / det,
            (r[1] * c[0] - r[0] * c[1]) / det,
        ]
    });
    if a[0][0] * a[1][1] - a[0][1] * a[1][0] <= 0.0 {
        return None;
    }
    let fits = (0..n).map(pair).all(|(o, w)| {
        let off = |r: [f64; 2], w: f64| r[0] * o[0] + r[1] * o[1] - w;
        off(a[0], w[0]).hypot(off(a[1], w[1])) <= AS_IT_WAS
    });
    if !fits {
        return None;
    }
    // a = turn * s, s symmetric.
    let turn = (a[1][0] - a[0][1]).atan2(a[0][0] + a[1][1]);
    let (sin, cos) = turn.sin_cos();
    let xx = cos * a[0][0] + sin * a[1][0];
    let xy = cos * a[0][1] + sin * a[1][1];
    let yy = cos * a[1][1] - sin * a[0][1];
    let level = |v: [f64; 2]| {
        let l = v[0].hypot(v[1]);
        let (x, y) = (v[0] / l, v[1] / l);
        let slant = (yy - xx) * x * y + xy * (x * x - y * y);
        slant.abs() <= 0.01 * (xx + yy)
    };
    (level([1.0, 0.0]) || level(main)).then_some(turn)
}

fn middle(p: &[Point2]) -> Point2 {
    let (x, y) = p.iter().fold((0.0, 0.0), |s, q| (s.0 + q.x, s.1 + q.y));
    let n = p.len().max(1) as f64;
    Point2::new(x / n, y / n)
}

fn diagonal(p: &[Point2]) -> f64 {
    let side = |f: fn(&Point2) -> f64| {
        let (lo, hi) = (p.iter().map(f)).fold((f64::INFINITY, f64::NEG_INFINITY), |s, v| {
            (s.0.min(v), s.1.max(v))
        });
        hi - lo
    };
    side(|q| q.x).hypot(side(|q| q.y))
}

fn finite(p: &Point2) -> bool {
    p.x.is_finite() && p.y.is_finite()
}

/// [`match_walls`] for an outline that is not the old one as a whole: for each
/// wall of `new` the wall of `old` it is.
fn wall_by_wall(old: &RoofPart, new: &mut RoofPart, fresh: &EdgeDef) -> Vec<Option<usize>> {
    let kept = Walls::of(old);
    let was = walls(&kept.corners);
    let now = walls(&new.outline());
    let (n, m) = (now.len(), was.len());
    crate::work::tick(5 * n * m);
    let mut from: Vec<Option<usize>> = vec![None; n];
    let mut used = vec![false; m];
    for how in PLACES {
        // Every pair that is the same wall this way, the best first; of two
        // as good the one nearer the old wall's start.
        let mut pairs: Vec<(f64, f64, usize, usize)> = Vec::new();
        for (k, w) in now.iter().enumerate().filter(|(k, _)| from[*k].is_none()) {
            for (j, o) in was.iter().enumerate().filter(|(j, _)| !used[*j]) {
                if let Some(worse) = apart(how, o, w) {
                    pairs.push((worse, o.0.distance(w.0), k, j));
                }
            }
        }
        // Rounded: figures that are equal but for the last bit are.
        let mm = |v: f64| (v * 1000.0).round();
        pairs.sort_by(|a, b| {
            (mm(a.0).total_cmp(&mm(b.0)))
                .then(mm(a.1).total_cmp(&mm(b.1)))
                .then((a.3, a.2).cmp(&(b.3, b.2)))
        });
        for (_, _, k, j) in pairs {
            if from[k].is_none() && !used[j] {
                from[k] = Some(j);
                used[j] = true;
            }
        }
    }
    by_position(&was, &now, &mut from, &mut used);
    let mut sure: Vec<bool> = from.iter().map(Option::is_some).collect();
    // Of several walls that run the way of one that is gone any may be it.
    for (k, w) in now.iter().enumerate() {
        let moved =
            from[k].is_some_and(|j| !(PLACES.iter()).any(|&how| apart(how, &was[j], w).is_some()));
        let same_way = |l: &Wall| shared(w, l).is_some_and(|s| s.way > PARALLEL);
        let other = |i: usize| i != k && !sure[i] && same_way(&now[i]);
        crate::work::tick(n);
        if moved && (0..n).any(other) {
            sure[k] = false;
        }
    }
    for (k, one) in from.iter().enumerate() {
        let e = one.map_or(fresh, |j| &old.edges[kept.index[j]]);
        new.edges[k] = EdgeDef {
            start: new.edges[k].start,
            direction_rad: None,
            ..e.clone()
        };
        if let Some(j) = one.filter(|_| e.roof_continues) {
            // The flag of a wall that went into it counts where it meant something.
            let with = |i: usize| old.edges[kept.index[i]].continues_roof();
            new.edges[k].roof_continues = sure[k] && made_one(&was, &used, j, &now[k]).all(with);
        }
    }
    (from.iter())
        .map(|one| one.map(|j| kept.index[j]))
        .collect()
}

/// The old walls a new wall stands on, in the order of the outline: the first
/// and the last one. One that is an old wall, or a piece of it, has it twice.
type Stands = Option<(usize, usize)>;

/// Pairs the walls no place tells, by where they stand between walls that are
/// found: `from` and `used` of [`wall_by_wall`]. Only where the pairing can be
/// told (`INP-007`, 3); a wall that is gone takes its definition with it.
fn by_position(was: &[Wall], now: &[Wall], from: &mut [Option<usize>], used: &mut [bool]) {
    let (n, m) = (now.len(), was.len());
    crate::work::tick(2 * n * (n + m));
    let mut stands: Vec<Stands> = (0..n)
        .map(|k| stands_on(was, &now[k], from[k], used))
        .collect();
    // The next wall found, in line with it, tells a piece too: the old wall may
    // be a few centimetres askew.
    let found = stands.clone();
    for k in (0..n).filter(|&k| found[k].is_none()) {
        let next = |step: usize| {
            let at = (1..n)
                .map(|d| (k + d * step) % n)
                .find(|&i| found[i].is_some())?;
            let (first, last) = found[at]?;
            let j = if step == 1 { first } else { last };
            in_line(&now[at], &now[k]).then_some((j, j))
        };
        stands[k] = next(1).or_else(|| next(n - 1));
    }
    // Old walls that went into a new one.
    let mut gone = vec![false; m];
    for &(a, b) in stands.iter().flatten() {
        gone[a] |= !used[a];
        gone[b] |= !used[b];
    }
    let long = |w: &Wall| w.0.distance(w.1);
    // A pair found parts the walls left over anew. Each round finds the
    // longest at least, so few are needed; the bound is for odd outlines.
    for _ in 0..32 {
        let open = stands.iter().all(Option::is_none);
        let mut gaps = gaps(was, now, &stands, used);
        for (olds, _) in &mut gaps {
            olds.retain(|&j| !gone[j]);
        }
        let mut found: Vec<(usize, usize)> = Vec::new();
        for (i, (olds, news)) in gaps.iter().enumerate() {
            let mut pairs = pairs_in_gap(was, now, olds, news, open);
            // Several gaps may lie between the same old walls: the longest of
            // all their walls, if it can be told, is the old one.
            pairs.retain(|&(j, k)| {
                (gaps.iter().enumerate())
                    .filter(|(other, gap)| *other != i && gap.0.contains(&j))
                    .flat_map(|(_, gap)| &gap.1)
                    .filter(|&&r| shared(&was[j], &now[r]).is_some_and(|s| s.way > ONE_WAY))
                    .all(|&r| long(&now[r]) + SAME_LINE < long(&now[k]))
            });
            found.extend(pairs);
        }
        if found.is_empty() {
            return;
        }
        for (j, k) in found {
            (from[k], stands[k], used[j]) = (Some(j), Some((j, j)), true);
            // A wall that grew took the walls in line with it.
            if long(&now[k]) <= long(&was[j]) + SAME_LINE {
                continue;
            }
            for step in [1, m - 1] {
                (1..m)
                    .map(|i| (j + i * step) % m)
                    .take_while(|&i| !used[i] && in_line(&was[j], &was[i]))
                    .for_each(|i| gone[i] = true);
            }
        }
    }
}

/// The old walls the new wall `w` stands on: `is`, the one it is, and those it
/// lies along. One that is none is a piece of a wall that is found (`used`) if
/// it lies on its line, beside it too where a neighbour of that wall is gone:
/// what lies between two pieces stands in that wall and is new.
fn stands_on(was: &[Wall], w: &Wall, is: Option<usize>, used: &[bool]) -> Stands {
    let long = w.0.distance(w.1);
    // How far along `w` the old wall starts.
    let starts = |j: usize| {
        let o = was[j].0;
        ((o.x - w.0.x) * (w.1.x - w.0.x) + (o.y - w.0.y) * (w.1.y - w.0.y)) / long
    };
    let along: Vec<usize> = (0..was.len())
        .filter(|&j| is == Some(j) || apart(Same::Line, &was[j], w).is_some_and(|d| -d > AS_IT_WAS))
        .collect();
    let by = |a: &usize, b: &usize| starts(*a).total_cmp(&starts(*b));
    let ends = (along.iter().copied().min_by(by)).zip(along.iter().copied().max_by(by));
    let gap = |j: usize| shared(w, &was[j]).map_or(f64::INFINITY, |s| -s.length);
    ends.or_else(|| {
        (0..was.len())
            .filter(|&j| used[j] && in_line(&was[j], w))
            .min_by(|&a, &b| gap(a).total_cmp(&gap(b)))
            .map(|j| (j, j))
    })
}

/// The walls left over between each two walls found next to each other, the
/// old ones (none where the order of the walls does not tell which they are)
/// and the new ones; all of them where none is found.
fn gaps(
    was: &[Wall],
    now: &[Wall],
    stands: &[Stands],
    used: &[bool],
) -> Vec<(Vec<usize>, Vec<usize>)> {
    let (n, m) = (now.len(), was.len());
    let found: Vec<(usize, (usize, usize))> =
        (0..n).filter_map(|k| Some((k, stands[k]?))).collect();
    crate::work::tick(n * m);
    if found.is_empty() {
        return vec![((0..m).collect(), (0..n).collect())];
    }
    let mut out = Vec::new();
    for (i, &(k, (_, j))) in found.iter().enumerate() {
        let (k_next, (j_next, _)) = found[(i + 1) % found.len()];
        // How many walls from one to the next, all the way round for itself.
        let between = |a: usize, b: usize, all: usize| match (b + all - a) % all {
            0 => all,
            d => d,
        };
        let news: Vec<usize> = (1..between(k, k_next, n)).map(|d| (k + d) % n).collect();
        if news.is_empty() {
            continue;
        }
        // Two pieces of one wall, the second farther along it.
        let (a, b) = (now[k], now[k_next]);
        let on = (b.0.x - a.0.x) * (a.1.x - a.0.x) + (b.0.y - a.0.y) * (a.1.y - a.0.y);
        if k != k_next && j == j_next && on > 0.0 {
            continue;
        }
        let olds: Vec<usize> = (1..between(j, j_next, m)).map(|d| (j + d) % m).collect();
        if !olds.iter().any(|&o| used[o]) {
            out.push((olds, news));
        }
    }
    out
}

/// The pairs (old, new) of the walls left over in one place that can be told.
/// As many as there were, each turned by less than 60 degrees, are the same
/// walls. Else a wall is the longest of those that run its way, by more than a centimetre,
/// and of several old ones only one whose building lies on the same sides of
/// its ends. `open`: no wall is found yet, and the walls go all the way round.
fn pairs_in_gap(
    was: &[Wall],
    now: &[Wall],
    olds: &[usize],
    news: &[usize],
    open: bool,
) -> Vec<(usize, usize)> {
    crate::work::tick(3 * olds.len() * news.len());
    let long = |w: &Wall| w.0.distance(w.1);
    let way = |j: usize, k: usize| shared(&was[j], &now[k]).map_or(-1.0, |s| s.way);
    let off = |j: usize, k: usize| shared(&was[j], &now[k]).map_or(f64::INFINITY, |s| s.off);
    let bends = |j: usize, k: usize| {
        let (o, w) = (bends_at(was, j), bends_at(now, k));
        olds.len() == 1 || off(j, k) <= EXACT || (o.0 * w.0 >= 0 && o.1 * w.1 >= 0)
    };
    let pair = |(&j, &k): (&usize, &usize)| (j, k);
    let told = |&(j, k): &(usize, usize)| way(j, k) > PARALLEL && bends(j, k);
    let in_order: Vec<(usize, usize)> = olds.iter().zip(news).map(pair).collect();
    let as_it_ran = |&(j, k): &(usize, usize)| way(j, k) > ONE_WAY && bends(j, k);
    if !open && olds.len() == news.len() && in_order.iter().all(as_it_ran) {
        return in_order;
    }
    // The longest of `of`, if it is the only one or clearly so. Of those on
    // one line with it, pieces of one wall, it is the one that starts nearest
    // to the wall `to`.
    let longest = |of: &[usize], walls: &[Wall], to: &Wall| {
        let most =
            (of.iter().copied()).max_by(|&a, &b| long(&walls[a]).total_cmp(&long(&walls[b])))?;
        let (pieces, others): (Vec<usize>, Vec<usize>) =
            (of.iter().copied()).partition(|&i| i == most || in_line(&walls[most], &walls[i]));
        let far = |i: usize| walls[i].0.distance(to.0);
        (others.iter())
            .all(|&i| long(&walls[i]) + SAME_LINE < long(&walls[most]))
            .then(|| (pieces.into_iter()).min_by(|&a, &b| far(a).total_cmp(&far(b))))
            .flatten()
    };
    let new_of = |j: usize| {
        let of: Vec<usize> = (news.iter().copied())
            .filter(|&k| way(j, k) > ONE_WAY)
            .collect();
        longest(&of, now, &was[j])
    };
    let old_of = |k: usize| {
        let of: Vec<usize> = (olds.iter().copied())
            .filter(|&j| way(j, k) > ONE_WAY)
            .collect();
        // One that stood there, if only one did: about as long, as a short wall
        // that is gone may have stood beside a long new one.
        let stood = |j: usize| {
            let (a, b) = (long(&was[j]), long(&now[k]));
            let beside = |s: Shared| s.length >= 0.5 * a.min(b);
            off(j, k) <= EXACT
                && 3.0 * a.min(b) > 2.0 * a.max(b)
                && shared(&was[j], &now[k]).is_some_and(beside)
        };
        let mut there = of.iter().copied().filter(|&j| stood(j));
        if let (Some(j), None) = (there.next(), there.next()) {
            return Some(j);
        }
        // Which of several walls it is only where length and place agree.
        let most = longest(&of, was, &now[k])?;
        (of.iter().all(|&j| off(most, k) <= off(j, k) + SAME_LINE)).then_some(most)
    };
    let mut both: Vec<(usize, usize)> = (olds.iter().enumerate())
        .filter_map(|(a, &j)| {
            let k = new_of(j)?;
            let b = news.iter().position(|&i| i == k)?;
            (old_of(k) == Some(j) && told(&(j, k))).then_some((a, b))
        })
        .collect();
    both.sort_by(|a, b| long(&now[news[b.1]]).total_cmp(&long(&now[news[a.1]])));
    let mut out: Vec<(usize, usize)> = Vec::new();
    for (a, b) in both {
        // Walls keep their order; all the way round one is needed to tell it.
        let fits = |&(c, d): &(usize, usize)| (a < c) == (b < d);
        if (out.is_empty() || !open) && out.iter().all(fits) {
            out.push((a, b));
        }
    }
    out.into_iter().map(|(a, b)| (olds[a], news[b])).collect()
}

/// Whether the outline turns left (1), right (-1) or not (0) at the start and
/// at the end of wall `i`.
fn bends_at(walls: &[Wall], i: usize) -> (i32, i32) {
    let n = walls.len();
    let bend = |a: &Wall, b: &Wall| {
        let (u, v) = (
            [a.1.x - a.0.x, a.1.y - a.0.y],
            [b.1.x - b.0.x, b.1.y - b.0.y],
        );
        let sin = (u[0] * v[1] - u[1] * v[0]) / (u[0].hypot(u[1]) * v[0].hypot(v[1]));
        // As PARALLEL: 2.5 degrees are straight on.
        i32::from(sin > 0.0447) - i32::from(sin < -0.0447)
    };
    (
        bend(&walls[(i + n - 1) % n], &walls[i]),
        bend(&walls[i], &walls[(i + 1) % n]),
    )
}

/// Whether the walls `a` and `b` lie on one line, one way.
fn in_line(a: &Wall, b: &Wall) -> bool {
    shared(a, b).is_some_and(|s| s.way > PARALLEL && s.off <= SAME_LINE + NOISE)
}

/// The old walls that are gone into the new wall `w`, which is the old wall
/// `j`: of those left over next to `j` the ones that run its way, wherever the
/// building went. They are one wall with it, as after a corner between them is
/// deleted (`PROD-013`).
fn made_one<'a>(
    was: &'a [Wall],
    used: &'a [bool],
    j: usize,
    w: &'a Wall,
) -> impl Iterator<Item = usize> + 'a {
    let m = was.len();
    crate::work::tick(2 * m);
    [1, m - 1]
        .into_iter()
        .flat_map(move |step| {
            (1..m)
                .map(move |k| (j + k * step) % m)
                .take_while(|&i| !used[i])
        })
        .filter(move |&i| shared(w, &was[i]).is_some_and(|s| s.way > ONE_WAY))
}

/// What two walls have in common.
pub(crate) struct Shared {
    /// The cosine of the turn between them.
    pub way: f64,
    /// How long they run beside each other, m; below 0 the gap between them.
    pub length: f64,
    /// How far the middle of the second lies beside the first, m.
    pub off: f64,
}

/// What the wall `w` has in common with the wall `o`; `None` where one has no
/// length.
pub(crate) fn shared(w: &Wall, o: &Wall) -> Option<Shared> {
    let (long, other) = (w.0.distance(w.1), o.0.distance(o.1));
    if !(long > 2.0 * SAME_CORNER && other > 2.0 * SAME_CORNER) {
        return None;
    }
    let u = [(w.1.x - w.0.x) / long, (w.1.y - w.0.y) / long];
    let at = |p: Point2| {
        let (x, y) = (p.x - w.0.x, p.y - w.0.y);
        (x * u[0] + y * u[1], y * u[0] - x * u[1])
    };
    let ((s, off_s), (e, off_e)) = (at(o.0), at(o.1));
    Some(Shared {
        way: (e - s) / other,
        length: s.max(e).min(long) - s.min(e).max(0.0),
        off: ((off_s + off_e) / 2.0).abs(),
    })
}

/// How far the new wall `w` is from being the old wall `o` in the way `how`,
/// less being better; `None` where it is not.
fn apart(how: Same, o: &Wall, w: &Wall) -> Option<f64> {
    let near = |a: Point2, b: Point2| a.distance(b) <= SAME_CORNER;
    let corner = |a: Point2, b: Point2| same_place(a, b).then(|| a.distance(b));
    let (long, wide) = (o.0.distance(o.1), w.0.distance(w.1));
    if !(long > 2.0 * SAME_CORNER && wide > 2.0 * SAME_CORNER) {
        return None;
    }
    let u = [(o.1.x - o.0.x) / long, (o.1.y - o.0.y) / long];
    // Along the old wall from its start, and to its left.
    let at = |p: Point2| {
        let (x, y) = (p.x - o.0.x, p.y - o.0.y);
        (x * u[0] + y * u[1], y * u[0] - x * u[1])
    };
    let ((s, off_s), (e, off_e)) = (at(w.0), at(w.1));
    let way = (e - s) / wide;
    match how {
        Same::Corners => (near(o.0, w.0) && near(o.1, w.1)).then_some(0.0),
        Same::Line => {
            let shared = e.min(long) - s.max(0.0);
            let near = |off: f64| off.abs() <= SAME_LINE + NOISE;
            // Judged where both stand: the old wall may be askew by the
            // rounding of its corners, and its line drawn on is farther off.
            // A short stretch may only cross it and is judged by the whole.
            let off = |along: f64| off_s + (off_e - off_s) * (along - s) / (e - s);
            let beside = near(off(s.max(0.0))) && near(off(e.min(long)));
            let most = shared >= 0.5 * long.min(wide);
            let on = (near(off_s) && near(off_e)) || (most && beside);
            // What is only a corner written to centimetres is no piece.
            let piece = shared > 2.0 * SAME_CORNER && (most || shared > AS_IT_WAS);
            (on && way > PARALLEL && piece).then_some(-shared)
        }
        Same::Start => corner(o.0, w.0).filter(|_| way > ONE_WAY),
        Same::End => corner(o.1, w.1).filter(|_| way > ONE_WAY),
    }
}

fn walls(p: &[Point2]) -> Vec<Wall> {
    (0..p.len()).map(|i| (p[i], p[(i + 1) % p.len()])).collect()
}
