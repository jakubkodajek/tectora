//! The edit rule of `INP-007` for dormers and roof objects: no write gives
//! one a value that no roof has, a chimney 1 km high, a dormer that looks up
//! the slope or an opening of a millimetre.
//!
//! One check for every write (`super::check_object_from`): the app's saves
//! and MCP. Only what the write adds is refused. An object that stands as it
//! stood is not judged, whatever a wall edit did to the roof under it, and
//! one that broke a rule already may be edited as long as it does not break
//! it further, so a job that holds such an object can be put right.

use serde::Serialize;

use super::buildable;
use super::dormers::{DormerKind, DormerParams, Fault, excused, faults, faults_on, parse_dormer};
use super::facts::above_plan;
use super::onroof::kind_name;
use super::openings::opening_box;
use super::position::bare_roof;
use super::transform::{ItemKind, ItemRef};
use crate::model::{
    Chimney, Dormer, MAX_CHIMNEY_ABOVE_ROOF, MIN_OBJECT_SIDE, ManualLine, Problem, ProblemItem,
    Project,
};
use crate::result::RoofGeometry;

/// By how much two sizes may differ and still be one that was turned: its
/// corners are rounded to millimetres, m.
const SAME_SIZE: f64 = 2e-3;

/// An object a write gives a value no roof has.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BadValue {
    #[serde(flatten)]
    pub item: ItemRef,
    /// `dormer_pitch`, `dormer_segments`, `dormer_width`, `dormer_overhang`,
    /// `dormer_half_hip`, `dormer_below_roof`, `dormer_direction`, `dormer_too_high`,
    /// `object_too_small` or `chimney_height`, or the code of a
    /// [`crate::model::Problem`].
    pub code: &'static str,
    /// The English reason.
    pub why: String,
}

impl BadValue {
    /// The refusal as the MCP tools and the save say it.
    pub fn message(&self) -> String {
        let what = match self.item.kind {
            ItemKind::ManualLine => "hand-drawn line",
            ItemKind::ManualFace => "hand-drawn face",
            kind => kind_name(kind),
        };
        format!("{}: {what} {}: {}", self.code, self.item.index, self.why)
    }
}

/// A state of the job with its roof, calculated when it is first asked for.
struct State<'a> {
    p: &'a Project,
    bare: std::cell::OnceCell<Vec<RoofGeometry>>,
}

impl<'a> State<'a> {
    fn new(p: &'a Project) -> Self {
        State {
            p,
            bare: std::cell::OnceCell::new(),
        }
    }

    fn bare(&self) -> &[RoofGeometry] {
        self.bare.get_or_init(|| bare_roof(self.p))
    }
}

/// The first object the edit to `after` gives a value no roof has or an input
/// the calculation leaves out: what the editor asks before it stores one
/// (`commands::object_bad_value`); a write is judged on the same in
/// `super::check_written`.
/// `states`: the job before the write and the states Undo or Redo went back
/// to (none for a new job, of which everything is judged).
pub fn bad_value(states: &[&Project], after: &Project) -> Option<BadValue> {
    impossible_value(states, after)
        .or_else(|| broken_dormer(states, after))
        .or_else(|| broken_object(states, after))
}

fn impossible_value(states: &[&Project], after: &Project) -> Option<BadValue> {
    let states: Vec<State> = states.iter().map(|p| State::new(p)).collect();
    let after = State::new(after);
    (bad_dormer(&states, &after))
        .or_else(|| bad_box(&states, &after, ItemKind::Chimney))
        .or_else(|| bad_box(&states, &after, ItemKind::RoofOpening))
        .or_else(|| bad_top(&states, &after))
}

/// The values no roof has ([`BadValue`]) as a refusal, for
/// `super::check_written`, which judges the inputs the calculation leaves out
/// itself.
pub fn check_values_from(states: &[&Project], after: &Project) -> Result<(), String> {
    match impossible_value(states, after) {
        Some(b) => Err(b.message()),
        None => Ok(()),
    }
}

/// Whether two outlines are one that was moved, turned or mirrored: the same
/// sides, in any order.
fn same_outline(a: &Chimney, b: &Chimney) -> bool {
    let sides = |c: &Chimney| {
        let n = c.corners.len();
        let mut s: Vec<f64> = (0..n)
            .map(|i| c.corners[i].distance(c.corners[(i + 1) % n]))
            .collect();
        s.sort_by(f64::total_cmp);
        s
    };
    let (a, b) = (sides(a), sides(b));
    a.len() == b.len() && a.iter().zip(&b).all(|(x, y)| (x - y).abs() <= SAME_SIZE)
}

/// The first object (window, chimney, opening, a dormer's end, a hand-drawn
/// line or face) of `after`
/// with an input problem ([`Project::problems`]) that none of `known` had
/// ([`buildable::new_problems`]) and that it was not moved or copied with.
/// The walls of a dormer are [`buildable::first_unbuildable`]'s; a tower the
/// core does not calculate is taken and told after (`INP-007`), its own
/// tools refuse it. Needs no roof.
pub(super) fn broken_object(known: &[&Project], after: &Project) -> Option<BadValue> {
    let found: Vec<(Problem, ItemKind)> = (buildable::new_problems(known, after).into_iter())
        .filter(|p| p.edge.is_none())
        .filter_map(|p| kind_of(p.item).map(|kind| (p, kind)))
        .collect();
    if found.is_empty() {
        return None;
    }
    let had: Vec<(&Project, Vec<Problem>)> = known.iter().map(|k| (*k, k.problems())).collect();
    // Whether object `i` of `s` is object `k` of `after`, elsewhere.
    let one = |s: &Project, i: usize, item: ProblemItem, k: usize| match item {
        ProblemItem::Dormer => same_dormer(
            &parse_dormer(&s.dormers[i]),
            &parse_dormer(&after.dormers[k]),
        ),
        ProblemItem::Chimney => same_outline(&s.chimneys[i], &after.chimneys[k]),
        ProblemItem::Opening => same_outline(&s.roof_openings[i], &after.roof_openings[k]),
        ProblemItem::Window => {
            let (a, b) = (&s.windows[i], &after.windows[k]);
            a.width == b.width && a.height == b.height
        }
        ProblemItem::ManualLine => {
            // A length that is no number is the same one again.
            let bits = |l: &ManualLine| l.length.map(f64::to_bits);
            bits(&s.manual_lines[i]) == bits(&after.manual_lines[k])
        }
        ProblemItem::ManualFace => {
            let pitch = |p: &Project, i: usize| p.manual_faces[i].pitch_deg.to_bits();
            pitch(s, i) == pitch(after, k)
        }
        ProblemItem::Part | ProblemItem::Tower => false,
    };
    let (new, kind) = found.into_iter().find(|(p, _)| {
        !had.iter().any(|(s, was)| {
            crate::work::tick(was.len());
            (was.iter())
                .any(|w| (w.item, w.code) == (p.item, p.code) && one(s, w.index, p.item, p.index))
        })
    })?;
    Some(BadValue {
        item: ItemRef {
            kind,
            index: new.index,
        },
        code: new.code,
        why: after.describe(&new),
    })
}

/// The wall of a dormer that cannot be one ([`buildable::first_unbuildable`]).
fn broken_dormer(states: &[&Project], after: &Project) -> Option<BadValue> {
    let r = buildable::first_unbuildable(states, None, after)
        .filter(|r| r.owner == ProblemItem::Dormer)?;
    let text = r.text();
    let why = text.rsplit_once(": ").map_or(text.as_str(), |(_, w)| w);
    Some(BadValue {
        item: ItemRef {
            kind: ItemKind::Dormer,
            index: r.index,
        },
        code: r.code,
        why: why.to_string(),
    })
}

/// The object a problem is about; `None` for a building or a tower, which
/// have rules of their own.
fn kind_of(item: ProblemItem) -> Option<ItemKind> {
    match item {
        ProblemItem::Dormer => Some(ItemKind::Dormer),
        ProblemItem::Chimney => Some(ItemKind::Chimney),
        ProblemItem::Opening => Some(ItemKind::RoofOpening),
        ProblemItem::Window => Some(ItemKind::Window),
        ProblemItem::ManualLine => Some(ItemKind::ManualLine),
        ProblemItem::ManualFace => Some(ItemKind::ManualFace),
        ProblemItem::Part | ProblemItem::Tower => None,
    }
}

/// Whether two dormers are one that was moved, turned, mirrored or lifted
/// with its building: a copy of a stored dormer keeps what it broke.
pub(super) fn same_dormer(a: &DormerParams, b: &DormerParams) -> bool {
    let same = |x: f64, y: f64| (x - y).abs() <= SAME_SIZE;
    a.kind == b.kind
        && same(a.width, b.width)
        && same(a.pitch_deg, b.pitch_deg)
        && same(a.front_pitch_deg, b.front_pitch_deg)
        && same(a.overhang, b.overhang)
        && same(a.side_overhang, b.side_overhang)
}

fn bad_dormer(states: &[State], after: &State) -> Option<BadValue> {
    for (index, d) in after.p.dormers.iter().enumerate() {
        crate::work::tick(states.iter().map(|s| s.p.dormers.len()).sum());
        if states.iter().any(|s| s.p.dormers.contains(d)) {
            continue;
        }
        let p = parse_dormer(d);
        // A flat roof has no dormers, and a front of several walls is not
        // measured at the middle of one.
        let own_only = after.p.flat_roof || p.kind == DormerKind::General;
        let of = |s: &State, p: &DormerParams| {
            if own_only {
                faults(p, None, None)
            } else {
                crate::work::tick(s.bare().iter().map(|g| g.faces.len()).sum());
                faults_on(s.bare(), p)
            }
        };
        let found = of(after, &p);
        if found.is_empty() {
            continue;
        }
        // What the dormer it was broke, where it stood and where it would
        // stand on the walls as they are now: what a wall edit did to it is
        // not this edit's.
        let mut had: Vec<Fault> = Vec::new();
        let mut stood = false;
        for s in states {
            for (k, old) in s.p.dormers.iter().enumerate() {
                let old: &Dormer = old;
                let was = parse_dormer(old);
                if k == index || same_dormer(&was, &p) {
                    stood = true;
                    had.extend(of(s, &was));
                    had.extend(of(after, &was));
                }
            }
        }
        // A new one under the roof is refused where it is made
        // (`super::dormers::check_edit`); in a job written whole it is told.
        let judged = |f: &Fault| stood || f.code != "dormer_below_roof";
        let new = |f: &Fault| judged(f) && !excused(f, &had);
        if let Some(f) = found.into_iter().find(new) {
            return Some(BadValue {
                item: ItemRef {
                    kind: ItemKind::Dormer,
                    index,
                },
                code: f.code,
                why: f.why,
            });
        }
    }
    None
}

fn boxes(p: &Project, kind: ItemKind) -> &[Chimney] {
    match kind {
        ItemKind::Chimney => &p.chimneys,
        _ => &p.roof_openings,
    }
}

/// The shorter side of the box of `c`; `None` for one without area, which
/// `Project::problems` names.
fn short_side(c: &Chimney) -> Option<f64> {
    let b = opening_box(&c.corners)?;
    Some(b.width.min(b.depth))
}

/// A chimney or opening with a side under [`MIN_OBJECT_SIDE`] (a window:
/// `super::check_window_sizes`).
fn bad_box(states: &[State], after: &State, kind: ItemKind) -> Option<BadValue> {
    for (index, c) in boxes(after.p, kind).iter().enumerate() {
        let Some(side) = short_side(c).filter(|s| *s < MIN_OBJECT_SIDE - SAME_SIZE) else {
            continue;
        };
        crate::work::tick(states.iter().map(|s| boxes(s.p, kind).len()).sum());
        let had = (states.iter().flat_map(|s| boxes(s.p, kind)))
            .any(|o| short_side(o).is_some_and(|was| (was - side).abs() <= SAME_SIZE));
        let was_worse = (states.iter())
            .filter_map(|s| boxes(s.p, kind).get(index))
            .any(|o| short_side(o).is_some_and(|was| was <= side));
        if !had && !was_worse {
            return Some(BadValue {
                item: ItemRef { kind, index },
                code: "object_too_small",
                why: format!(
                    "its shortest side is {side} m; width and depth must be at least {MIN_OBJECT_SIDE} m"
                ),
            });
        }
    }
    None
}

/// A chimney whose top is under the ground, or stands more than
/// [`MAX_CHIMNEY_ABOVE_ROOF`] above the roof. One under the roof, also with
/// the 0 of a height not given, is stored and told by `crate::notices::object_notices`.
fn bad_top(states: &[State], after: &State) -> Option<BadValue> {
    // The two ways are two faults, so one too high does not excuse one
    // in the ground.
    let fault = |s: &State, c: &Chimney| {
        if c.height < 0.0 {
            return Some(Fault {
                code: "in_ground",
                by: -c.height,
                why: format!(
                    "its top at {} m is under the ground; height is the top above ground, m",
                    c.height
                ),
            });
        }
        let above = above_plan(s.bare(), &c.corners, c.height)?;
        (above > MAX_CHIMNEY_ABOVE_ROOF).then(|| Fault {
            code: "too_high",
            by: above - MAX_CHIMNEY_ABOVE_ROOF,
            why: format!(
                "its top at {} m stands {above:.2} m above the roof under it (at most {MAX_CHIMNEY_ABOVE_ROOF} m); height is the top above ground, m",
                c.height
            ),
        })
    };
    for (index, c) in after.p.chimneys.iter().enumerate() {
        crate::work::tick(states.iter().map(|s| s.p.chimneys.len()).sum());
        if states.iter().any(|s| s.p.chimneys.contains(c)) {
            continue;
        }
        let Some(f) = fault(after, c) else {
            continue;
        };
        let size = |c: &Chimney| opening_box(&c.corners).map(|b| (b.width, b.depth));
        let one = |a: &Chimney| match (size(a), size(c)) {
            (Some(a), Some(b)) => (a.0 - b.0).abs() <= SAME_SIZE && (a.1 - b.1).abs() <= SAME_SIZE,
            _ => false,
        };
        let mut had = Vec::new();
        for s in states {
            for (k, old) in s.p.chimneys.iter().enumerate() {
                if k == index || one(old) {
                    had.extend(fault(s, old));
                    had.extend(fault(after, old));
                }
            }
        }
        if !excused(&f, &had) {
            return Some(BadValue {
                item: ItemRef {
                    kind: ItemKind::Chimney,
                    index,
                },
                code: "chimney_height",
                why: f.why,
            });
        }
    }
    None
}
