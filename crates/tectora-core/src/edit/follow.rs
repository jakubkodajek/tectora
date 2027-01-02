//! A reading from the drawing (the job's [`Evidence`](crate::model::Evidence))
//! names a building and a wall by their numbers. An edit that gives the walls
//! or buildings other numbers takes the readings along (`PAR-014`): each goes
//! to the wall that continues its old one, and one whose wall is gone, or was
//! cut so that no wall has the length that was read, is taken out. Every such
//! edit of `edit/` does it itself, so MCP and the app share it; [`told`] says
//! what became of the readings.

use std::collections::HashMap;

use serde::Serialize;

use super::outline::{WallMatch, moved_onto};
use crate::geom::Point2;
use crate::model::{Project, Reading, ReadingKind, RoofPart};
use crate::roofcheck::evidence::{LENGTH_TOL_M, unit_and_tolerance};

/// A corner this near to an old one is that corner, and walls this far apart
/// lie along one line, m: corners written to centimetres, as in
/// [`super::outline`].
const SAME_PLACE: f64 = 0.01 + 1e-9;
/// Cosine of the turn up to which two walls run one way (2.5 degrees).
const PARALLEL: f64 = 0.999;

/// Where each wall of a building went in an edit, by its stored number before.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WallMap {
    /// Its number after the edit; `None` for a wall that is gone.
    to: Vec<Option<usize>>,
    /// Whether it is only a piece of what it was.
    cut: Vec<bool>,
}

impl WallMap {
    /// `n` walls that stay as they are.
    pub fn same(n: usize) -> Self {
        Self::each(n, Some)
    }

    fn each(n: usize, to: impl Fn(usize) -> Option<usize>) -> Self {
        WallMap {
            to: (0..n).map(to).collect(),
            cut: vec![false; n],
        }
    }

    /// The mirror image of a building of `n` walls: they run the other way.
    pub fn mirrored(n: usize) -> Self {
        Self::each(n, |i| Some(n - 1 - i))
    }

    /// `count` new walls before wall `at` of `n`.
    pub fn added(n: usize, at: usize, count: usize) -> Self {
        Self::each(n, |i| Some(if i < at { i } else { i + count }))
    }

    /// Wall `i` of `n` cut into `pieces`, of which the first is the wall.
    pub fn cut(n: usize, i: usize, pieces: usize) -> Self {
        let mut map = Self::added(n, i + 1, pieces.saturating_sub(1));
        if let Some(cut) = map.cut.get_mut(i) {
            *cut = pieces > 1;
        }
        map
    }

    /// `n` walls without those of `gone`.
    pub fn without(n: usize, gone: &[usize]) -> Self {
        let mut left = 0..;
        let to = (0..n).map(|i| (!gone.contains(&i)).then(|| left.next()).flatten());
        WallMap {
            to: to.collect(),
            cut: vec![false; n],
        }
    }

    /// This edit and then `next`, whose walls are those this one left.
    pub fn then(&self, next: &WallMap) -> Self {
        let on = |i: &Option<usize>| i.filter(|i| *i < next.to.len());
        WallMap {
            to: self.to.iter().map(|i| next.to[on(i)?]).collect(),
            cut: (self.to.iter().zip(&self.cut))
                .map(|(i, cut)| *cut || on(i).is_some_and(|i| next.cut[i]))
                .collect(),
        }
    }

    /// The building `old` given the outline of `new`, whose walls are those
    /// `found` ([`super::outline::match_walls`]). Of two walls that name one
    /// old wall it is the one that is not new, else the longer one. O(n m).
    pub fn of_outline(old: &RoofPart, new: &RoofPart, found: &WallMatch) -> Self {
        let (n, m) = (old.edges.len(), new.edges.len());
        let long = |k: usize| length(new, k).unwrap_or(0.0);
        let mut fresh = vec![false; m];
        for &k in &found.new_walls {
            if let Some(f) = fresh.get_mut(k) {
                *f = true;
            }
        }
        let mut to: Vec<Option<usize>> = vec![None; n];
        for (k, i) in (found.from.iter().take(m).enumerate()).filter_map(|(k, i)| Some((k, (*i)?)))
        {
            let Some(slot) = to.get_mut(i) else { continue };
            let better = |was: usize| {
                (fresh[was] && !fresh[k]) || (fresh[was] == fresh[k] && long(k) > long(was))
            };
            if slot.is_none_or(better) {
                *slot = Some(k);
            }
        }
        let mut map = WallMap {
            to,
            cut: vec![false; n],
        };
        if !found.new_walls.is_empty() {
            map.find_cuts(old, new, &fresh);
        }
        map
    }

    /// Marks the walls of `old` of which other, `fresh` walls of `new` are
    /// pieces too: those between its two corners, those along it, and one
    /// beside it in line with it where the wall got shorter.
    fn find_cuts(&mut self, old: &RoofPart, new: &RoofPart, fresh: &[bool]) {
        let (n, m) = (old.edges.len(), new.edges.len());
        crate::work::tick(n * m);
        // The old building where the new one stands, counter-clockwise as the
        // new one is; turned round, the last wall is the first.
        let mut was = old.clone();
        was.normalize_ccw();
        let back = crate::geom::signed_area(&old.outline()) < 0.0;
        let was = moved_onto(&was, new).unwrap_or(was);
        let at = new.outline();
        for i in 0..n {
            let Some(k) = self.to[i] else { continue };
            let w = if back { n - 1 - i } else { i };
            let (a, b) = (was.edges[w].start, was.edges[(w + 1) % n].start);
            let near = |p: Point2, q: Point2| p.distance(q) <= SAME_PLACE;
            // The walls from its first corner to its last one.
            let between = || {
                let first = (0..m).find(|&j| near(at[j], a) && !near(at[(j + 1) % m], a))?;
                let count = (1..m).find(|c| near(at[(first + c) % m], b))?;
                let walls: Vec<usize> = (0..count).map(|c| (first + c) % m).collect();
                (walls.contains(&k) && walls.iter().all(|&j| j == k || fresh[j])).then_some(count)
            };
            let shorter = || {
                let now = at[k].distance(at[(k + 1) % m]);
                a.distance(b) - now > LENGTH_TOL_M
            };
            let piece = |j: usize| {
                let beside = (j + 1) % m == k || (k + 1) % m == j;
                let wall = (at[j], at[(j + 1) % m]);
                j != k
                    && fresh[j]
                    && (along((a, b), wall) || (beside && one_way((at[k], at[(k + 1) % m]), wall)))
            };
            self.cut[i] = between().is_some_and(|c| c > 1) || (shorter() && (0..m).any(piece));
        }
    }

    /// Why this edit took reading `r` of its building out ([`told`]).
    pub fn why(&self, r: &Reading) -> Why {
        match r.wall.and_then(|w| self.to.get(w)) {
            Some(Some(_)) => Why::WallCut,
            _ => Why::WallGone,
        }
    }
}

type Wall = (Point2, Point2);

/// The direction of a wall, none for one without length.
fn way((a, b): Wall) -> Option<Point2> {
    let long = a.distance(b);
    (long > SAME_PLACE).then(|| Point2::new((b.x - a.x) / long, (b.y - a.y) / long))
}

fn one_way(a: Wall, b: Wall) -> bool {
    matches!((way(a), way(b)), (Some(u), Some(v)) if u.x * v.x + u.y * v.y > PARALLEL)
}

/// Whether more than a corner of `piece` lies on the wall `of`.
fn along(of: Wall, piece: Wall) -> bool {
    let Some(u) = way(of) else { return false };
    let on = |p: Point2| {
        let (x, y) = (p.x - of.0.x, p.y - of.0.y);
        (x * u.x + y * u.y, (y * u.x - x * u.y).abs())
    };
    let ((s, off_s), (e, off_e)) = (on(piece.0), on(piece.1));
    off_s.max(off_e) <= SAME_PLACE
        && s.max(e).min(of.0.distance(of.1)) - s.min(e).max(0.0) > LENGTH_TOL_M
}

/// The length of wall `i` of `part`, m.
fn length(part: &RoofPart, i: usize) -> Option<f64> {
    let next = part.edges.get((i + 1) % part.edges.len().max(1))?;
    Some(part.edges.get(i)?.start.distance(next.start))
}

/// Keeps the readings `keep` says, which may change them.
fn retain(project: &mut Project, keep: impl FnMut(&mut Reading) -> bool) {
    if let Some(e) = &mut project.evidence {
        e.readings.retain_mut(keep);
    }
}

/// Takes the readings of building `part`, which was `old`, along to where
/// `map` says its walls went. The length of a wall that was cut stays only
/// where the piece has the wall's length or the one that was read. A reading
/// of a wall the building did not have stays as it is.
pub fn follow_walls(project: &mut Project, part: usize, old: &RoofPart, map: &WallMap) {
    let Some(now) = project.parts.get(part) else {
        return;
    };
    let now: Vec<Option<f64>> = (0..now.edges.len()).map(|k| length(now, k)).collect();
    retain(project, |r| {
        let known = r.part == Some(part);
        let Some((i, to)) = (r.wall.filter(|_| known)).and_then(|w| Some((w, *map.to.get(w)?)))
        else {
            return true;
        };
        let Some(k) = to else { return false };
        r.wall = Some(k);
        let same = |v: Option<f64>, tol: f64| match (v, now.get(k).copied().flatten()) {
            (Some(v), Some(now)) => (v - now).abs() <= tol,
            _ => false,
        };
        r.kind != ReadingKind::WallLength
            || !map.cut[i]
            || same(length(old, i), LENGTH_TOL_M)
            || same(Some(r.value), unit_and_tolerance(r).1)
    });
}

/// Takes the readings of the walls of building `part` out: it was replaced, and
/// all its walls are new. What was read for the building as a whole stays.
pub(crate) fn walls_replaced(project: &mut Project, part: usize) {
    retain(project, |r| r.part != Some(part) || r.wall.is_none());
}

/// Takes the readings of the buildings `parts` out, which are deleted of
/// `count`, and gives those of the others their building's new number.
pub(crate) fn parts_deleted(project: &mut Project, parts: &[usize], count: usize) {
    let map = WallMap::without(count, parts);
    retain(project, |r| match r.part.and_then(|p| map.to.get(p)) {
        Some(Some(p)) => {
            r.part = Some(*p);
            true
        }
        Some(None) => false,
        None => true,
    });
}

/// Why an edit took a reading out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Why {
    #[serde(rename = "its wall is gone")]
    WallGone,
    /// A wall length: no wall has it any more.
    #[serde(rename = "its wall was cut")]
    WallCut,
    #[serde(rename = "its building was deleted")]
    BuildingDeleted,
    #[serde(rename = "its building was replaced")]
    BuildingReplaced,
}

/// The building and wall a reading names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Place {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub part: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wall: Option<usize>,
}

/// A reading, by its id, that names another wall or building than before.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Moved {
    pub id: u32,
    pub from: Place,
    pub to: Place,
}

/// A reading, by the id it had, that was taken out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Dropped {
    pub id: u32,
    pub reason: Why,
}

/// What an edit did with the readings of a job.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Told {
    pub moved: Vec<Moved>,
    pub dropped: Vec<Dropped>,
}

/// What the edit from `before` to `after` did with the readings, in their
/// order; `why` says for what reason it took one out.
pub fn told(before: &Project, after: &Project, why: impl Fn(&Reading) -> Why) -> Told {
    let place = |r: &Reading| Place {
        part: r.part,
        wall: r.wall,
    };
    let readings = after.evidence.iter().flat_map(|e| &e.readings);
    let left: HashMap<u32, Place> = readings.map(|r| (r.id, place(r))).collect();
    let mut out = Told::default();
    for r in before.evidence.iter().flat_map(|e| &e.readings) {
        let from = place(r);
        match left.get(&r.id) {
            Some(&to) if to != from => out.moved.push(Moved { id: r.id, from, to }),
            Some(_) => {}
            None => out.dropped.push(Dropped {
                id: r.id,
                reason: why(r),
            }),
        }
    }
    out
}
