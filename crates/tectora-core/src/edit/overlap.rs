//! The edit rule of `INP-005`: no write puts a roof object in the place of
//! another one. What claims a place, and when two claim the same one, is
//! `crate::check::same_place`; the calculation warns by it.
//!
//! Only what the write adds is refused: a pair the job had already may stay,
//! move with its building or come apart, but not grow, so a job that holds
//! an overlap can be put right.

use std::collections::HashMap;

use super::motion::{moved_as_one, stand_alike};
use super::onroof::kind_name;
use super::transform::{ItemKind, ItemRef};
use crate::check::same_place::{Places, SamePlace, Shared};
use crate::geom::Point2;
use crate::model::Project;
use crate::own::DRAWN_EPS;
use crate::work::TooComplex;

/// How far the rounding of its corners to millimetres moves a side of an
/// object that is turned or moved, m: each corner by up to 0.71 mm.
const ROUNDING: f64 = 1e-3;

/// By how much the clipping, which rounds to a grid, tells two equal depths
/// apart, m.
const DEPTH_NOISE: f64 = 1e-8;

/// What an object is told by from the job before to the job after: its plan
/// (a dormer: all of it), not its height or label.
type Mark = Vec<u64>;

fn corners(pts: &[Point2]) -> Mark {
    pts.iter()
        .flat_map(|q| [q.x.to_bits(), q.y.to_bits()])
        .collect()
}

fn marks(p: &Project, kind: ItemKind) -> Vec<Mark> {
    match kind {
        ItemKind::Chimney => p.chimneys.iter().map(|c| corners(&c.corners)).collect(),
        ItemKind::RoofOpening => p
            .roof_openings
            .iter()
            .map(|c| corners(&c.corners))
            .collect(),
        ItemKind::Window => (p.windows.iter())
            .map(|w| [w.x, w.y, w.width, w.height].map(f64::to_bits).to_vec())
            .collect(),
        ItemKind::Tower => p.towers.iter().map(|t| corners(&t.footprint())).collect(),
        ItemKind::Dormer => (p.dormers.iter())
            .map(|d| {
                let wall = |e: &crate::model::EdgeDef| {
                    let own = [e.start.x, e.start.y, e.pitch_deg, e.eave_height, e.overhang];
                    let hip = e.half_hip.iter().flat_map(|h| [h.height, h.pitch_deg]);
                    let breaks = e.breaks.iter().flat_map(|b| [b.height, b.pitch_deg]);
                    let n = e.breaks.len() as f64;
                    (own.into_iter().chain(hip).chain([n]).chain(breaks)).collect::<Vec<f64>>()
                };
                let walls = d.edges.iter().flat_map(wall);
                walls.chain([d.end.x, d.end.y]).map(f64::to_bits).collect()
            })
            .collect(),
        ItemKind::ManualLine | ItemKind::ManualFace => Vec::new(),
    }
}

/// The plan box of each object of `kind`: its lower left and upper right
/// corner (a window's as if its eave ran along x).
fn boxes(p: &Project, kind: ItemKind) -> Vec<[Point2; 2]> {
    let of = |pts: &[Point2]| {
        let first = pts.first().copied().unwrap_or(Point2::new(0.0, 0.0));
        (pts.iter()).fold([first; 2], |[lo, hi], q| {
            [
                Point2::new(lo.x.min(q.x), lo.y.min(q.y)),
                Point2::new(hi.x.max(q.x), hi.y.max(q.y)),
            ]
        })
    };
    match kind {
        ItemKind::Chimney => p.chimneys.iter().map(|c| of(&c.corners)).collect(),
        ItemKind::RoofOpening => p.roof_openings.iter().map(|c| of(&c.corners)).collect(),
        ItemKind::Window => (p.windows.iter())
            .map(|w| {
                of(&[
                    Point2::new(w.x, w.y),
                    Point2::new(w.x + w.width, w.y + w.height),
                ])
            })
            .collect(),
        ItemKind::Tower => p.towers.iter().map(|t| of(&t.footprint())).collect(),
        ItemKind::Dormer => (p.dormers.iter())
            .map(|d| {
                let walls = d.edges.iter().map(|e| e.start);
                of(&walls.chain([d.end]).collect::<Vec<_>>())
            })
            .collect(),
        ItemKind::ManualLine | ItemKind::ManualFace => Vec::new(),
    }
}

/// Which of the objects `had` each of the fewer objects `has` was, in the
/// order of the list, one for one: a deletion leaves the others in their
/// order. Of all such readings the one that moves and reshapes them least,
/// where all of them moved by one shift that shift counted half.
fn left_of(had: &[[Point2; 2]], has: &[[Point2; 2]]) -> Vec<usize> {
    let (n, gone) = (has.len(), had.len().saturating_sub(has.len()));
    let Some(first) = has.first() else {
        return Vec::new();
    };
    let apart = |a: Point2, b: Point2| Point2::new(b.x - a.x, b.y - a.y);
    let shifts = (had.iter().take(gone + 1)).map(|h| apart(h[0], first[0]));
    let mut best: Option<(f64, Vec<usize>)> = None;
    for shift in std::iter::once(Point2::new(0.0, 0.0)).chain(shifts) {
        crate::work::tick(n * (gone + 1));
        let moved = |i: usize, skipped: usize| -> f64 {
            let (h, now) = (&had[i + skipped], &has[i]);
            (0..2)
                .map(|c| apart(h[c], now[c]).distance(shift))
                .sum::<f64>()
        };
        // The least cost up to object `i` with so many skipped before it, and
        // how many of them were skipped before the one ahead of it.
        let mut cost: Vec<f64> = (0..=gone).map(|s| moved(0, s)).collect();
        let mut from: Vec<Vec<usize>> = Vec::with_capacity(n);
        for i in 1..n {
            let mut least = 0;
            let mut row = Vec::with_capacity(gone + 1);
            let next = (0..=gone)
                .map(|s| {
                    if cost[s] < cost[least] {
                        least = s;
                    }
                    row.push(least);
                    cost[least] + moved(i, s)
                })
                .collect();
            cost = next;
            from.push(row);
        }
        let Some(mut s) = (0..=gone).min_by(|&a, &b| cost[a].total_cmp(&cost[b])) else {
            continue;
        };
        let total = cost[s] + shift.x.hypot(shift.y);
        if best.as_ref().is_some_and(|b| b.0 <= total) {
            continue;
        }
        let mut was = vec![0; n];
        for i in (0..n).rev() {
            was[i] = i + s;
            if i > 0 {
                s = from[i - 1][s];
            }
        }
        best = Some((total, was));
    }
    best.map(|b| b.1).unwrap_or_default()
}

/// The object of the job before each object of the job after was, and
/// whether it stands as it stood.
#[derive(Default)]
pub(super) struct Was(HashMap<ItemRef, (ItemRef, bool)>);

impl Was {
    /// First the objects that stand unchanged, one for one, then the rest by
    /// their number in the list, which an edit in place keeps, or where the
    /// list got shorter by where they stood ([`left_of`]), for a deletion
    /// shifts it. A copy finds nobody: it is new.
    pub(super) fn new(before: &Project, after: &Project) -> Was {
        let mut was = Was::default();
        for kind in [
            ItemKind::Chimney,
            ItemKind::Window,
            ItemKind::RoofOpening,
            ItemKind::Tower,
            ItemKind::Dormer,
        ] {
            let (had, has) = (marks(before, kind), marks(after, kind));
            let mut free: HashMap<&Mark, Vec<usize>> = HashMap::new();
            for (i, m) in had.iter().enumerate().rev() {
                free.entry(m).or_default().push(i);
            }
            let mut taken = vec![false; had.len()];
            let mut moved = Vec::new();
            for (index, m) in has.iter().enumerate() {
                match free.get_mut(m).and_then(Vec::pop) {
                    Some(i) => {
                        taken[i] = true;
                        let from = ItemRef { kind, index: i };
                        was.0.insert(ItemRef { kind, index }, (from, true));
                    }
                    None => moved.push(index),
                }
            }
            if had.len() > has.len() {
                let free: Vec<usize> = (0..had.len()).filter(|&i| !taken[i]).collect();
                let (old, new) = (boxes(before, kind), boxes(after, kind));
                let of = |all: &[[Point2; 2]], which: &[usize]| -> Vec<_> {
                    which.iter().map(|&i| all[i]).collect()
                };
                let was_at = left_of(&of(&old, &free), &of(&new, &moved));
                for (&index, k) in moved.iter().zip(was_at) {
                    let from = ItemRef {
                        kind,
                        index: free[k],
                    };
                    was.0.insert(ItemRef { kind, index }, (from, false));
                }
                continue;
            }
            for index in moved {
                if taken.get(index) == Some(&false) {
                    let it = ItemRef { kind, index };
                    was.0.insert(it, (it, false));
                }
            }
        }
        was
    }

    fn unchanged(&self, it: ItemRef) -> bool {
        self.0.get(&it).is_some_and(|w| w.1)
    }

    /// The object of the job before that `it` was.
    pub(super) fn of(&self, it: ItemRef) -> Option<ItemRef> {
        self.0.get(&it).map(|w| w.0)
    }

    /// Whether the object `it` of the job before is none of the job after.
    pub(super) fn gone(&self, it: ItemRef) -> bool {
        crate::work::tick(self.0.len());
        !self.0.values().any(|w| w.0 == it)
    }
}

/// A state of the job the write is judged against: what two objects shared
/// there they may go on sharing.
struct Known<'a> {
    was: Was,
    places: Places<'a>,
    /// On the same walls two objects that stand as they stood share what
    /// they shared.
    same_walls: bool,
}

impl<'a> Known<'a> {
    fn new(state: &'a Project, after: &Project) -> Self {
        Known {
            was: Was::new(state, after),
            places: Places::of_before(state),
            same_walls: state.parts == after.parts && state.flat_roof == after.flat_roof,
        }
    }

    fn unchanged(&self, a: ItemRef, b: ItemRef) -> bool {
        self.same_walls && self.was.unchanged(a) && self.was.unchanged(b)
    }

    /// Whether `a` and `b` were here and stood to each other as they stand in
    /// `places`: nothing about the two is new.
    fn alike(&self, a: ItemRef, b: ItemRef, places: &Places) -> bool {
        let was = |it| self.was.of(it);
        match (was(a), was(b)) {
            (Some(a0), Some(b0)) => stand_alike((&self.places, [a0, b0]), (places, [a, b])),
            _ => false,
        }
    }

    /// Whether `a` and `b`, which share a place in the job after (`places`),
    /// lie deeper in each other than they did here, or were not both here.
    /// [`TooComplex`] where that is too much work to tell.
    fn grew(&self, a: ItemRef, b: ItemRef, places: &Places) -> Result<bool, TooComplex> {
        let (Some((a0, _)), Some((b0, _))) = (self.was.0.get(&a), self.was.0.get(&b)) else {
            return Ok(true);
        };
        if self.alike(a, b, places) {
            return Ok(false);
        }
        let had = self.places.shared(*a0, *b0).is_some();
        // Two moved as one (their building was turned) may be as much deeper
        // as the rounding of both makes; no others by any measure, or many
        // small edits would add up.
        if moved_as_one((&self.places, [*a0, *b0]), (places, [a, b])) {
            // Plans that no roof makes grew by no more than that.
            let own = |it: ItemRef| !matches!(it.kind, ItemKind::Window | ItemKind::Dormer);
            if own(a) && own(b) {
                return Ok(false);
            }
            // A dormer the calculation left out before says nothing of what the
            // two shared.
            if !(self.places.stands(*a0) && self.places.stands(*b0)) {
                return Ok(false);
            }
            let was = if had {
                self.places.depth(*a0, *b0)?
            } else {
                0.0
            };
            let rounded = was.max(DRAWN_EPS) + 2.0 * ROUNDING;
            return crate::work::compare(|| places.shared_over(a, b, rounded).is_some());
        }
        Ok(!had || places.depth(a, b)? > self.places.depth(*a0, *b0)? + DEPTH_NOISE)
    }
}

/// The first two objects the write from `before` to `after` puts in one
/// place, or deeper into each other than they were; the one the write
/// changed is `item`. `before` is `None` for a new job: every pair is new.
pub fn new_overlap(before: Option<&Project>, after: &Project) -> Option<SamePlace> {
    new_overlap_from(before.as_slice(), after)
}

/// [`new_overlap`] of a write that puts back what the job was (Undo, a
/// revert): `states` are the job before the write, then the states it goes
/// back to. Two objects one of them had in one place are not refused.
pub fn new_overlap_from(states: &[&Project], after: &Project) -> Option<SamePlace> {
    let states: Vec<Known> = states.iter().map(|s| Known::new(s, after)).collect();
    let places = Places::new(after);
    // Where a window stands takes its roof: asked once the two share a place.
    let no_roof = |it: ItemRef| !matches!(it.kind, ItemKind::Window | ItemKind::Dormer);
    let known = |a, b| {
        (states.iter())
            .any(|s| s.unchanged(a, b) || (no_roof(a) && no_roof(b) && s.alike(a, b, &places)))
    };
    let too_complex = std::cell::Cell::new(false);
    let refused = |a: ItemRef, b: ItemRef, _: Shared| {
        let grew: Vec<_> = states.iter().map(|s| s.grew(a, b, &places)).collect();
        // One state that says no is enough, whatever another one cannot tell.
        let no = grew.contains(&Ok(false));
        too_complex.set(!no && grew.contains(&Err(TooComplex)));
        !no
    };
    let found = crate::work::one_comparison(|| {
        (places.first(false, &known, &refused)).or_else(|| places.first(true, &known, &refused))
    })?;
    if too_complex.get() {
        return Some(SamePlace {
            too_complex: true,
            ..found
        });
    }
    let stood = |it| states.first().is_some_and(|s| s.was.unchanged(it));
    Some(if stood(found.item) && !stood(found.over) {
        SamePlace {
            item: found.over,
            over: found.item,
            ..found
        }
    } else {
        found
    })
}

/// The refusal as the MCP tools and the save say it.
pub fn message(s: &SamePlace) -> String {
    if s.too_complex {
        return format!(
            "objects_too_complex: {} {} and {} {} have too many corners to compare; delete or move one of them first",
            kind_name(s.item.kind),
            s.item.index,
            kind_name(s.over.kind),
            s.over.index
        );
    }
    format!(
        "objects_overlap: {} {} would lie on {} {} ({:.3} m²); delete or move one of them first",
        kind_name(s.item.kind),
        s.item.index,
        kind_name(s.over.kind),
        s.over.index,
        s.area
    )
}
