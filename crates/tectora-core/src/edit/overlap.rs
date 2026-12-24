//! The edit rule of `INP-005`: no write puts a roof object in the place of
//! another one. What claims a place, and when two claim the same one, is
//! `crate::check::same_place`; the calculation warns by it.
//!
//! Only what the write adds is refused: a pair the job had already may stay,
//! move with its building or come apart, but not grow, so a job that holds
//! an overlap can be put right.

use std::collections::HashMap;

use super::onroof::{GROWTH_SLACK, kind_name};
use super::transform::{ItemKind, ItemRef};
use crate::check::same_place::{Places, SamePlace, Shared};
use crate::geom::Point2;
use crate::model::{Project, RoofPart};
use crate::own::DRAWN_EPS;

/// How far the sides of the common plan of two objects may move out before
/// it counts as bigger, m: a turned or moved building has its corners
/// rounded to millimetres, which moves each by up to 0.71 mm.
const ROUNDING: f64 = 1e-3;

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

/// The object of the job before each object of the job after was, and
/// whether it stands as it stood.
#[derive(Default)]
struct Was(HashMap<ItemRef, (ItemRef, bool)>);

impl Was {
    /// First the objects that stand unchanged, one for one, then the rest by
    /// their number in the list: a deletion shifts the list, an edit in place
    /// does not. A copy finds nobody: it is new.
    fn new(before: &Project, after: &Project) -> Was {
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
}

/// The first two objects the write from `before` to `after` puts in one
/// place, or deeper into each other than they were; the one the write
/// changed is `item`. `before` is `None` for a new job: every pair is new.
pub fn new_overlap(before: Option<&Project>, after: &Project) -> Option<SamePlace> {
    new_overlap_restoring(before, &[], after)
}

/// [`new_overlap`] where Undo or Redo put back the buildings `own`: two
/// objects of the job that stand as they stood had what they share on one of
/// these too.
pub fn new_overlap_restoring(
    before: Option<&Project>,
    own: &[RoofPart],
    after: &Project,
) -> Option<SamePlace> {
    let engine = crate::calc::current_engine();
    let was = before.map(|b| Was::new(b, after)).unwrap_or_default();
    // On the same walls two objects that stand as they stood share what they
    // shared.
    let same_walls =
        before.is_some_and(|b| b.parts == after.parts && b.flat_roof == after.flat_roof);
    let known = |a, b| same_walls && was.unchanged(a) && was.unchanged(b);
    let had = before.map(|b| Places::new(b, engine));
    // Each building alone: those of several states would stand in each other.
    let put_back: Vec<Project> = before
        .iter()
        .flat_map(|b| {
            own.iter().map(|part| Project {
                parts: vec![part.clone()],
                ..(*b).clone()
            })
        })
        .collect();
    let on_put_back: Vec<Places> = put_back.iter().map(|p| Places::new(p, engine)).collect();
    let places = Places::new(after, engine);
    let refused = |a: ItemRef, b: ItemRef, now: Shared| {
        let (Some(had), Some((a0, _)), Some((b0, _))) = (&had, was.0.get(&a), was.0.get(&b)) else {
            return true;
        };
        let grew = |h: Shared| {
            // A dormer's roof is a calculation: it moves by more.
            let slack = if a.kind == ItemKind::Dormer || b.kind == ItemKind::Dormer {
                GROWTH_SLACK
            } else {
                h.around * ROUNDING
            };
            now.area > h.area + slack
        };
        let still = |on: &Places| on.shared(*a0, *b0).is_some_and(|h| !grew(h));
        if still(had) || was.unchanged(a) && was.unchanged(b) && on_put_back.iter().any(still) {
            return false;
        }
        // Two that moved together (their building was turned) and shared no
        // place before may be as much deeper as the rounding of both makes.
        let moved = !was.unchanged(a) && !was.unchanged(b);
        let rounded = DRAWN_EPS + 2.0 * ROUNDING;
        !moved || had.shared(*a0, *b0).is_some() || places.shared_over(a, b, rounded).is_some()
    };
    let found =
        (places.first(false, &known, &refused)).or_else(|| places.first(true, &known, &refused))?;
    Some(if was.unchanged(found.item) && !was.unchanged(found.over) {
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
    format!(
        "objects_overlap: {} {} would lie on {} {} ({:.3} m²); delete or move one of them first",
        kind_name(s.item.kind),
        s.item.index,
        kind_name(s.over.kind),
        s.over.index,
        s.area
    )
}
