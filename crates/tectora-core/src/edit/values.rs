//! The edit rule of `INP-007` for dormers and roof objects: no write gives
//! one a value that no roof has, a chimney 1 km high, a dormer that looks up
//! the slope or an opening of a millimetre.
//!
//! One check for every write (`super::check_object_from`): the app's saves
//! and MCP. Only what the write adds is refused. An object that stands as it
//! stood is not judged, whatever a wall edit did to the roof under it, and
//! one that broke a rule already may be edited as long as it does not break
//! it further, so a job that holds such an object can be put right. It excuses
//! itself and its copies, no other object ([`State::excuses`]).

use serde::Serialize;

use super::buildable;
use super::dormers::{
    DormerKind, DormerParams, FAULT_ROUNDING, Fault, PLAN_ROUNDING, excused, faults, faults_on,
    judged_above, parse_dormer, past, too_high,
};
use super::facts::above_roof;
use super::motion::moved_with_building;
use super::onroof::kind_name;
use super::openings::opening_box;
use super::overlap::Was;
use super::position::{bare_roof, inside, roof_with_dormers};
use super::probe::{host_height_at, host_plane_at};
use super::transform::{ItemKind, ItemRef, item_centre};
use crate::geom::Point2;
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
    /// It is what the job was: measured on steps of its own
    /// ([`crate::work::of_before`]).
    was: bool,
    bare: std::cell::OnceCell<Vec<RoofGeometry>>,
    built: std::cell::OnceCell<Vec<RoofGeometry>>,
    above: std::cell::OnceCell<Vec<Option<f64>>>,
    /// Which of its objects each object of the job after was.
    was_of: std::cell::OnceCell<Was>,
    /// Its objects that excused one they were not matched to, and that one's
    /// number ([`by_gone`]).
    spent: std::cell::RefCell<std::collections::HashMap<ItemRef, usize>>,
}

impl<'a> State<'a> {
    fn new(p: &'a Project, was: bool) -> Self {
        State {
            p,
            was,
            bare: std::cell::OnceCell::new(),
            built: std::cell::OnceCell::new(),
            above: std::cell::OnceCell::new(),
            was_of: std::cell::OnceCell::new(),
            spent: std::cell::RefCell::default(),
        }
    }

    /// Runs `f` on the steps of its job.
    fn measured<T>(&self, f: impl FnOnce() -> T) -> T {
        crate::work::of_side(self.was, f)
    }

    fn bare(&self) -> &[RoofGeometry] {
        self.bare
            .get_or_init(|| self.measured(|| bare_roof(self.p)))
    }

    /// Its roof with the dormers: what a chimney's height is measured from.
    fn built(&self) -> &[RoofGeometry] {
        if self.p.dormers.is_empty() || self.p.flat_roof {
            return self.bare();
        }
        self.built
            .get_or_init(|| self.measured(|| roof_with_dormers(self.p)))
    }

    /// Whether what its object `k` broke is no fault of this write in `now` of
    /// `after`: `k` is the object `now` was, or, where `now` was none of its
    /// objects, one `now` is a copy of (`alike`). Another object of the same
    /// size that is edited is judged by itself.
    fn excuses(&self, k: usize, after: &State, now: ItemRef, alike: impl Fn() -> bool) -> bool {
        self.was_of(after)
            .of(now)
            .map_or_else(alike, |it| it.index == k)
    }

    fn was_of(&self, after: &State) -> &Was {
        (self.was_of).get_or_init(|| Was::new(self.p, after.p))
    }

    /// How many objects of `kind` it has.
    fn count(&self, kind: ItemKind) -> usize {
        match kind {
            ItemKind::Dormer => self.p.dormers.len(),
            _ => boxes(self.p, kind).len(),
        }
    }

    /// How far the top of its dormer `k` stands above the building.
    fn above(&self, k: usize) -> Option<f64> {
        *(self
            .above
            .get_or_init(|| self.measured(|| judged_above(self.p, &self.p.dormers))))
        .get(k)?
    }

    /// The buildings the object `it` stands on or within.
    fn under(&self, it: ItemRef) -> Vec<usize> {
        // A dormer's middle lies on its front; a hair behind it is its roof.
        let Some(mid) = item_centre(self.p, it) else {
            return Vec::new();
        };
        let at = match self.p.dormers.get(it.index) {
            Some(d) if it.kind == ItemKind::Dormer => {
                let (sin, cos) = parse_dormer(d).angle.sin_cos();
                Point2::new(mid.x - sin * 0.01, mid.y + cos * 0.01)
            }
            _ => mid,
        };
        buildings_at(self.p, self.bare(), at)
    }

    /// Whether its object `it` is `now` of `after`, moved with its building.
    fn took(&self, it: ItemRef, after: &State, now: ItemRef) -> bool {
        moved_with_building((self.p, it, &self.under(it)), (after.p, now))
    }
}

/// The buildings of `p`, whose roof is `bare`, that `at` lies on or within.
pub(super) fn buildings_at(p: &Project, bare: &[RoofGeometry], at: Point2) -> Vec<usize> {
    crate::work::tick(p.parts.iter().map(|p| p.edges.len()).sum());
    (0..p.parts.len())
        .filter(|&i| {
            let of = |g: &RoofGeometry| host_height_at(std::slice::from_ref(g), at).is_some();
            inside(&p.parts[i].outline(), at) || bare.get(i).is_some_and(of)
        })
        .collect()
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
    let states: Vec<State> = states.iter().map(|p| State::new(p, true)).collect();
    let after = State::new(after, false);
    (bad_dormer(&states, &after))
        .or_else(|| bad_box(&states, &after, ItemKind::Chimney))
        .or_else(|| bad_box(&states, &after, ItemKind::RoofOpening))
        .or_else(|| bad_top(&states, &after))
}

/// Whether the object `now` of `after`, not excused by the object it was
/// matched to, is excused by another one of a state that the write deleted
/// (`excuses`: of state `i`, its object `k`). In a shorter list which one is
/// gone is a guess ([`Was`]): a faulty object moved past the place of a deleted
/// sound one reads as the sound one made faulty. Each excuses one object only.
fn by_gone(
    states: &[State],
    after: &State,
    now: ItemRef,
    excuses: impl Fn(usize, usize) -> bool,
) -> bool {
    let kind = now.kind;
    let mut found = false;
    for (i, s) in states.iter().enumerate() {
        let n = s.count(kind);
        if n <= after.count(kind) {
            continue;
        }
        let it = |index| ItemRef { kind, index };
        // One that broke two rules excuses both, of the same object.
        let free = |k: &usize| {
            let by = s.spent.borrow().get(&it(*k)).copied();
            by.is_none_or(|by| by == now.index) && excuses(i, *k) && s.was_of(after).gone(it(*k))
        };
        // In every state, or the next one would excuse a second object.
        if let Some(k) = (0..n).find(free) {
            s.spent.borrow_mut().insert(it(k), now.index);
            found = true;
        }
    }
    found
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

/// Whether two dormers have the same heights, in any order of their walls (a
/// mirror image runs the other way round).
fn same_heights(a: &Dormer, b: &Dormer) -> bool {
    let of = |d: &Dormer| {
        let mut all: Vec<f64> = (d.edges.iter())
            .flat_map(|e| {
                let breaks = e.breaks.iter().flat_map(|b| [b.height, b.pitch_deg]);
                let hip = e.half_hip.iter().flat_map(|h| [h.height, h.pitch_deg]);
                breaks.chain(hip).chain([e.eave_height])
            })
            .collect();
        all.sort_by(f64::total_cmp);
        all
    };
    of(a) == of(b)
}

/// The rules about how a dormer and its roof stand to each other: a building
/// moved, turned, mirrored or copied with the dormer on it changes nothing
/// there, and one that comes under another building's roof is told.
const ON_ITS_ROOF: [&str; 3] = ["dormer_below_roof", "dormer_direction", "dormer_too_high"];

fn bad_dormer(states: &[State], after: &State) -> Option<BadValue> {
    // How high the dormers of each state would stand on the walls as they are
    // now, calculated once for all of them.
    let on_after: Vec<std::cell::OnceCell<Vec<Option<f64>>>> =
        states.iter().map(|_| std::cell::OnceCell::new()).collect();
    for (index, d) in after.p.dormers.iter().enumerate() {
        crate::work::tick(states.iter().map(|s| s.p.dormers.len()).sum());
        if states.iter().any(|s| s.p.dormers.contains(d)) {
            continue;
        }
        let p = parse_dormer(d);
        // A flat roof has no dormers, and a front of several walls is not
        // measured at the middle of one: how high it stands is calculated.
        let own_only = after.p.flat_roof || p.kind == DormerKind::General;
        let of = |s: &State, p: &DormerParams| {
            if own_only {
                faults(p, None, None)
            } else {
                crate::work::tick(s.bare().iter().map(|g| g.faces.len()).sum());
                faults_on((&s.p.parts, s.bare()), p)
            }
        };
        let mut found = of(after, &p);
        found.extend(too_high(after.above(index)));
        if found.is_empty() {
            continue;
        }
        let high = found.iter().any(|f| f.code == "dormer_too_high");
        let on_roof = found.iter().any(|f| ON_ITS_ROOF.contains(&f.code));
        let item = |index| ItemRef {
            kind: ItemKind::Dormer,
            index,
        };
        // What the dormer it was broke, where it stood and where it would
        // stand on the walls as they are now: what a wall edit did to it is
        // not this edit's.
        let faults_of = |i: usize, k: usize| -> (Vec<Fault>, bool) {
            let (s, old) = (&states[i], &states[i].p.dormers[k]);
            let was = parse_dormer(old);
            let mut had = of(s, &was);
            had.extend(of(after, &was));
            if high {
                had.extend(too_high(s.above(k)));
                let on = on_after[i].get_or_init(|| judged_above(after.p, &s.p.dormers));
                had.extend(too_high(on.get(k).copied().flatten()));
            }
            let along = on_roof && same_heights(old, d) && s.took(item(k), after, item(index));
            (had, along)
        };
        let alike = |i: usize, k: usize| same_dormer(&parse_dormer(&states[i].p.dormers[k]), &p);
        let mut had: Vec<Fault> = Vec::new();
        let (mut stood, mut with_building) = (false, false);
        for (i, s) in states.iter().enumerate() {
            for k in 0..s.p.dormers.len() {
                if s.excuses(k, after, item(index), || alike(i, k)) {
                    stood = true;
                    let (faults, along) = faults_of(i, k);
                    with_building |= along;
                    had.extend(faults);
                }
            }
        }
        // A new one under the roof is refused where it is made
        // (`super::dormers::check_edit`); in a job written whole it is told.
        let new = |f: &Fault, had: &[Fault], with_building: bool| {
            (stood || f.code != "dormer_below_roof")
                && !(with_building && ON_ITS_ROOF.contains(&f.code))
                && !excused(f, had)
        };
        let Some(k) = found.iter().position(|f| new(f, &had, with_building)) else {
            continue;
        };
        let by_another = |i: usize, k: usize| {
            alike(i, k) && {
                let (had, along) = faults_of(i, k);
                !found.iter().any(|f| new(f, &had, along))
            }
        };
        if by_gone(states, after, item(index), by_another) {
            continue;
        }
        let f = found.swap_remove(k);
        return Some(BadValue {
            item: item(index),
            code: f.code,
            why: f.why,
        });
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

/// Whether `held` has a chimney or opening under [`MIN_OBJECT_SIDE`] as
/// narrow as `side`, to the millimetre its corners are rounded to: an older
/// job's, which may be sent back (`INP-007`).
pub(super) fn holds_as_small(held: &[Chimney], side: f64) -> bool {
    held.iter()
        .any(|c| short_side(c).is_some_and(|s| too_small(c, s) && (s - side).abs() <= 1e-3 + 1e-9))
}

/// Whether the first side of `c` runs along an axis.
fn straight(c: &Chimney) -> bool {
    opening_box(&c.corners).is_some_and(|b| {
        let off = b.rotation_deg.rem_euclid(90.0);
        off.min(90.0 - off) < 1e-9
    })
}

/// Whether the shorter side `side` of `c` is under [`MIN_OBJECT_SIDE`]. The
/// corners of a turned box are rounded to millimetres, which takes up to 1 mm
/// off a side as [`opening_box`] rounds it. One along the axes keeps its size
/// wherever it stands (`super::probe::chimney_from_rect`), so 0.049 m is refused
/// as `update_opening` refuses it (CUT-06).
fn too_small(c: &Chimney, side: f64) -> bool {
    let rounding = if straight(c) { 0.0 } else { 1e-3 };
    side < MIN_OBJECT_SIDE - rounding - 1e-9
}

/// A chimney or opening with a side under [`MIN_OBJECT_SIDE`] (a window:
/// `super::check_window_sizes`).
fn bad_box(states: &[State], after: &State, kind: ItemKind) -> Option<BadValue> {
    for (index, c) in boxes(after.p, kind).iter().enumerate() {
        let Some(side) = short_side(c).filter(|s| too_small(c, *s)) else {
            continue;
        };
        crate::work::tick(states.iter().map(|s| boxes(s.p, kind).len()).sum());
        let item = ItemRef { kind, index };
        // No smaller than `old` was. Moved or turned it may measure less: along
        // the axes by the millimetre its corners round to, turned as
        // [`same_outline`] allows.
        let no_smaller = |old: &Chimney| {
            let was = short_side(old).unwrap_or(0.0);
            let rounded = || !(straight(old) && straight(c)) || was - side <= 1e-3 + 1e-9;
            was <= side || (same_outline(old, c) && rounded())
        };
        // A new one is a copy of one as small or turned: beside a stored one of
        // 5 cm it is judged by its own size.
        let copy = |old: &Chimney| {
            same_outline(old, c)
                && (!straight(old) || short_side(old).is_some_and(|was| too_small(old, was)))
        };
        let had = states.iter().any(|s| {
            (boxes(s.p, kind).iter().enumerate())
                .any(|(k, old)| s.excuses(k, after, item, || copy(old)) && no_smaller(old))
        });
        let by_another = |i: usize, k: usize| {
            let old = &boxes(states[i].p, kind)[k];
            same_outline(old, c) && no_smaller(old)
        };
        if !had && !by_gone(states, after, item, by_another) {
            return Some(BadValue {
                item,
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
/// the 0 of a height not given, is stored and told by
/// `crate::notices::object_notices`; following its roof down the slope that 0
/// becomes less, so one that lay under the roof is judged by how deep.
fn bad_top(states: &[State], after: &State) -> Option<BadValue> {
    let middle = |c: &Chimney| {
        let n = c.corners.len().max(1) as f64;
        Point2::new(
            c.corners.iter().map(|p| p.x).sum::<f64>() / n,
            c.corners.iter().map(|p| p.y).sum::<f64>() / n,
        )
    };
    // Above the roof under its middle, which `transform::follow_roof` keeps.
    let above_middle = |s: &State, c: &Chimney| {
        // Where no roof is calculated, above the lowest eave of its building.
        let eave = || {
            let on = s.p.parts.iter().find(|p| {
                crate::work::tick(p.edges.len());
                inside(&p.outline(), middle(c))
            })?;
            on.edges.iter().map(|e| e.eave_height).reduce(f64::min)
        };
        let roof = host_height_at(s.bare(), middle(c)).or_else(eave)?;
        Some(c.height - roof).filter(|v| v.is_finite())
    };
    let give = |s: &State, c: &Chimney| {
        let slope = host_plane_at(s.bare(), middle(c)).map_or(0.0, |(_, g)| g[0].hypot(g[1]));
        FAULT_ROUNDING + PLAN_ROUNDING * slope
    };
    // The two ways are two faults, so one too high does not excuse one
    // in the ground.
    let too_high = |s: &State, c: &Chimney| {
        let above = above_roof(s.built(), &c.corners, c.height)?.upper;
        let shown = past(above, MAX_CHIMNEY_ABOVE_ROOF, 2);
        (above > MAX_CHIMNEY_ABOVE_ROOF).then(|| Fault {
            code: "too_high",
            by: above_middle(s, c).unwrap_or(above),
            give: give(s, c),
            why: format!(
                "its top at {} m stands {shown} m above the roof under it (at most {MAX_CHIMNEY_ABOVE_ROOF} m); height is the top above ground, m",
                c.height
            ),
        })
    };
    let in_ground = |s: &State, c: &Chimney| {
        let why = format!(
            "its top at {} m is under the ground; height is the top above ground, m",
            c.height
        );
        let fault = |code, by| Fault {
            code,
            by,
            give: give(s, c),
            why: why.clone(),
        };
        // Under the roof, and by its height where there is none.
        [
            Some(fault("in_ground", -c.height)).filter(|f| f.by > 0.0),
            above_middle(s, c)
                .filter(|a| *a < 0.0)
                .map(|a| fault("under_roof", -a)),
        ]
    };
    for (index, c) in after.p.chimneys.iter().enumerate() {
        crate::work::tick(states.iter().map(|s| s.p.chimneys.len()).sum());
        if states.iter().any(|s| s.p.chimneys.contains(c)) {
            continue;
        }
        let high = too_high(after, c);
        let ground = (c.height < 0.0).then(|| in_ground(after, c));
        if high.is_none() && ground.is_none() {
            continue;
        }
        let item = |index| ItemRef {
            kind: ItemKind::Chimney,
            index,
        };
        // What is new of what it breaks, beside what its object `k` of state
        // `i` broke; nothing where it was moved with its building.
        let faults_of = |i: usize, k: usize| -> Option<Vec<Fault>> {
            let (s, old) = (&states[i], &states[i].p.chimneys[k]);
            if old.height == c.height && s.took(item(k), after, item(index)) {
                return None;
            }
            let at = |at: &State| {
                (too_high(at, old).into_iter())
                    .chain(in_ground(at, old).into_iter().flatten())
                    .collect::<Vec<_>>()
            };
            Some(at(s).into_iter().chain(at(after)).collect())
        };
        let left = |had: &[Fault]| -> Option<String> {
            let new = |f: &&Fault| !excused(f, had);
            // One that lies no deeper than it did, by its height or under its
            // roof, is not put into the ground by this write.
            let found = high.as_ref().filter(new).or_else(|| {
                let ground = ground.as_ref()?;
                let kept = ground.iter().flatten().any(|f| !new(&f));
                ground.iter().flatten().next().filter(|_| !kept)
            });
            found.map(|f| f.why.clone())
        };
        let alike = |i: usize, k: usize| same_outline(&states[i].p.chimneys[k], c);
        let mut had = Vec::new();
        let mut with_building = false;
        for (i, s) in states.iter().enumerate() {
            for k in 0..s.p.chimneys.len() {
                if s.excuses(k, after, item(index), || alike(i, k)) {
                    match faults_of(i, k) {
                        Some(faults) => had.extend(faults),
                        None => with_building = true,
                    }
                }
            }
        }
        if with_building {
            continue;
        }
        let Some(why) = left(&had) else {
            continue;
        };
        let by_another = |i: usize, k: usize| {
            alike(i, k) && faults_of(i, k).is_none_or(|had| left(&had).is_none())
        };
        if !by_gone(states, after, item(index), by_another) {
            return Some(BadValue {
                item: item(index),
                code: "chimney_height",
                why,
            });
        }
    }
    None
}
