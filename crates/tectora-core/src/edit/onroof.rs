//! Roof windows, chimneys, roof openings and dormers stay on the roof
//! (`INP-006`; Jakub, 2026-11-28: "a window and similar things must not go
//! outside the roof").
//!
//! [no source: Tectora's own editor rule; DACAD accepts such objects and
//! the core reports one wholly off the roof with `WindowOffRoof`,
//! `ChimneyOffRoof` or `OpeningOffRoof`.] The roof results are unchanged:
//! this only refuses an edit that would put an object (partly) beyond the
//! calculated roof, in the editor and in every MCP write alike.
//!
//! An object is on the roof when its plan outline lies within the plan of
//! the bare roof's faces (the calculated roof without dormers, chimneys,
//! openings and windows, overhangs included), up to [`SLACK`] for rounding
//! along the eave and verge lines, and up to hairline gaps: the facets of a
//! curved roof (apse, rounded corner, many-sided cone) do not share their
//! apex exactly (up to 0.8 mm), so the union of the faces has slivers
//! between them; a piece of the object off the roof thinner than
//! [`MIN_WIDTH`] (2 cm, `INP-006`) is such a gap, not an edge. A roof
//! window with a corner farther than that past the roof is off it, however
//! narrow the strip ([`Cover::beside`]). A tower's
//! shaft is not roof: an object within it is off the roof.
//! A dormer is judged by its calculated roof (`INP-006`): a new or moved
//! dormer that stands beside its building's roof (`DormerOffRoof`,
//! `DormerBesideBuilding`) further than the job had it, or whose roof runs
//! into a tower's shaft (Jakub, 2026-11-30, audit r22 UX-2102), is refused;
//! one the job already has keeps calculating with its warning. A building
//! whose roof failed judges nothing within its reach, the other buildings
//! judge their objects. The other way round, a new or moved
//! tower whose shaft would stand over a chimney, window, opening or dormer
//! is refused (`tower_over_object`, owner decision 1 of audit r23). For
//! the shafts only an overlap the job did not have, or a bigger one, is
//! refused (owner decision 2 of audit r23): a stored overlap stays
//! editable (moves, turns and copies of its building, heights, materials).
//! Only what a write introduces is judged:
//! an object that the job already had as it is stays, even when a later
//! change of the walls leaves it off the roof (the warning says so) or it is
//! moved, turned or copied as one with its building, and a job none of whose
//! roofs is calculated judges nothing. A stored fault may be healed step by
//! step: an object edited itself is refused only when it lies further off than
//! it did, or is made smaller so that a larger share of it does.

use geo::{Area, BooleanOps, Contains, MultiPolygon};
use serde::Serialize;

use super::motion::{moved_with_building, window_with_building};
use super::overlap::Was;
use super::position::{bare_roof, outline};
use super::transform::{ItemKind, ItemRef, window_alongs_on};
use super::values::buildings_at;
use crate::check::same_place::{Places, SamePlace};
use crate::check::to_geo;
use crate::geom::Point2;
use crate::model::Project;
use crate::planar::{corner_past, window_judged};

/// Plan area of an object that may lie beyond the roof's outline, m²
/// (1 cm²: the rounding of a corner placed on the eave or a verge).
pub const SLACK: f64 = 1e-4;

/// How much an overlap of an object and a shaft the job already had may
/// change before it counts as bigger, m²: a copied or turned building has
/// its corners rounded to the millimetre, which moves a dormer's roof
/// against its tower's shaft by a few cm² (audit r23 design 1).
pub const GROWTH_SLACK: f64 = 0.01;

/// By how much two equal measurements of what lies off the roof differ, m and
/// m²: the noise of the arithmetic. A stored fault may not grow by more, or
/// small edits would add up.
const NOISE: f64 = 1e-6;

/// How far out a dormer stored beside its building may come by the rounding of
/// its corners, m: each to the millimetre, so by up to 0.71 mm. More of its
/// front beside the building, by a whole millimetre, is a move out. A nudge of
/// a millimetre along an axis is one on an unturned house only: on a turned one
/// it goes out by less and is taken.
const ROUNDED: f64 = 1e-3 - NOISE;

/// Width below which a piece of an object off the roof is a gap between
/// faces, m (`INP-006`). An object past the eave or
/// verge by less than this is on the roof.
pub const MIN_WIDTH: f64 = 0.02;

/// A window, chimney or opening a write would put (partly) off the roof,
/// a dormer it would put into a tower's shaft, or an object a tower set by
/// the write would stand over.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct OffRoof {
    #[serde(flatten)]
    pub item: ItemRef,
    /// The part of its plan area off the roof, m².
    pub off_area: f64,
    /// The tower whose shaft the object stands in, when that is why it is
    /// off the roof.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tower: Option<usize>,
    /// The write sets tower `tower` over this object (a new or moved
    /// tower, refused `tower_over_object`), not the object into a shaft.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub by_tower: bool,
    /// A dormer the write would put (partly) beside its building's roof:
    /// how wide that part of its front is, m (INP-006).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub beside: Option<f64>,
}

/// What of a dormer's front stands beside its building
/// ([`Side::dormer_beside`]).
#[derive(Debug, Clone, Copy, Default)]
struct Beside {
    /// How wide that is, m.
    width: f64,
    /// Of the whole front, m.
    front: f64,
    /// The calculation leaves it out as off the roof (`DormerOffRoof`), or no
    /// part of its front lies on the roof.
    wholly: bool,
    /// The calculation leaves it out as off the roof (`DormerOffRoof`).
    left_out: bool,
    /// Where the whole front stands before the roof it looks down from.
    before: Option<Before>,
}

/// A front before the eave: the roof lies behind its middle.
#[derive(Debug, Clone, Copy)]
struct Before {
    /// How far before it the front stands, m.
    by: f64,
    /// How much of it lies outside the roof when it is carried back by that,
    /// past a verge, m.
    aside: f64,
}

impl Beside {
    /// Whether a dormer that stood as `had` goes further off its building by
    /// standing as `self`, both more than [`MIN_WIDTH`] beside it: wholly off,
    /// or with more of its front or a larger share of it beside. By the width
    /// alone one made narrower could be put anywhere. The rounding of its
    /// corners ([`ROUNDED`]) changes the share too. One that stood before the
    /// eave moves along it and nearer ([`Self::stays_before`]).
    fn further_than(&self, had: &Beside) -> bool {
        let share = |width: f64, front: f64| if front > 0.0 { width / front } else { 1.0 };
        self.wholly
            || self.width >= had.width + ROUNDED
            || share(self.width - ROUNDED, self.front) > share(had.width, had.front) + NOISE
    }

    /// Whether a dormer whose whole front stood before the eave (`had`) still
    /// does, no further before it, with no more of its front outside the roof
    /// and no more past a verge; the calculation does not leave it out where it
    /// did not.
    fn stays_before(&self, had: &Beside) -> bool {
        let (Some(now), Some(was)) = (self.before, had.before) else {
            return false;
        };
        let aside = |b: Before, front: f64| Beside {
            width: b.aside,
            front,
            ..Beside::default()
        };
        now.by < was.by + ROUNDED
            && self.width < had.width + ROUNDED
            && (now.aside <= MIN_WIDTH
                || !aside(now, self.front).further_than(&aside(was, had.front)))
            && (had.left_out || !self.left_out)
    }
}

/// The corners of a dormer's front, from the foot of its first cheek to that of
/// its last.
fn front_of(d: &crate::model::Dormer) -> Vec<crate::geom::Point2> {
    let starts = d.edges.iter().map(|e| e.start);
    if d.edges.len() < 3 {
        return starts.chain([d.end]).collect();
    }
    starts.skip(1).collect()
}

/// How far before `roof` the line `front` stands ([`Before`]): behind its
/// middle, to the left of its way, is the eave it stands before. `None` where
/// none is there.
///
/// Both its ends are measured from the line of that eave. Neither a line cast
/// back from an end would do, which from the line of a verge may meet the verge
/// metres up the roof, nor the way to the nearest point of the roof, which gets
/// shorter when an end past the verge comes back though the front goes out.
fn before_roof(front: &[crate::geom::Point2], roof: &MultiPolygon<f64>) -> Option<Before> {
    use crate::geom::Point2;
    let (a, b) = (*front.first()?, *front.last()?);
    let len = a.distance(b);
    if !(len > 0.0 && len.is_finite()) {
        return None;
    }
    let (mx, my) = (f64::midpoint(a.x, b.x), f64::midpoint(a.y, b.y));
    let (bx, by) = (-(b.y - a.y) / len, (b.x - a.x) / len);
    // The first side of the roof behind the middle.
    let (_, s, e) = (roof.0.iter())
        .flat_map(|p| std::iter::once(p.exterior()).chain(p.interiors().iter()))
        .flat_map(|r| r.0.windows(2))
        .filter_map(|side| {
            crate::work::tick(1);
            let (s, e) = (side[0], side[1]);
            let (ex, ey) = (e.x - s.x, e.y - s.y);
            let (ax, ay) = (s.x - mx, s.y - my);
            let den = bx * ey - by * ex;
            let (t, u) = ((ax * ey - ay * ex) / den, (ax * by - ay * bx) / den);
            // Without a number where they are parallel.
            (t >= 0.0 && (-NOISE..=1.0 + NOISE).contains(&u)).then_some((t, s, e))
        })
        .min_by(|x, y| x.0.total_cmp(&y.0))?;
    // Square to it, into the roof. A verge the middle grazes is no eave: that
    // lies across the way back, turned by 60 degrees at most.
    let side = (e.x - s.x).hypot(e.y - s.y);
    let (nx, ny) = (-(e.y - s.y) / side, (e.x - s.x) / side);
    let along = nx * bx + ny * by;
    if along.is_nan() || along.abs() < 0.5 {
        return None;
    }
    let (nx, ny) = (nx * along.signum(), ny * along.signum());
    let to_line = |p: &Point2| (s.x - p.x) * nx + (s.y - p.y) * ny;
    let before = front.iter().map(to_line).fold(0.0, f64::max);
    let carried: Vec<Point2> = (front.iter())
        .map(|p| Point2::new(p.x + nx * before, p.y + ny * before))
        .collect();
    Some(Before {
        by: before,
        aside: length_outside(&carried, roof),
    })
}

/// How much of the line `front` lies outside `roof`, m: what is off it also
/// [`MIN_WIDTH`] before and behind the line, for a front on the eave or the
/// verge is on the roof.
fn length_outside(front: &[crate::geom::Point2], roof: &MultiPolygon<f64>) -> f64 {
    use crate::geom::Point2;
    let rings =
        || (roof.0.iter()).flat_map(|p| std::iter::once(p.exterior()).chain(p.interiors().iter()));
    let count: usize = rings().map(|r| r.0.len()).sum();
    let mut outside = 0.0;
    for w in front.windows(2) {
        let (p, q) = (w[0], w[1]);
        let (dx, dy) = (q.x - p.x, q.y - p.y);
        let len = dx.hypot(dy);
        if !(len > 0.0 && len.is_finite()) {
            continue;
        }
        let at = |side: f64, t: f64| {
            let out = side * MIN_WIDTH / len;
            Point2::new(p.x + dx * t - dy * out, p.y + dy * t + dx * out)
        };
        let lines = [-1.0, 0.0, 1.0];
        // Where the three lines cross a side of the roof.
        let mut cuts = vec![0.0, 1.0];
        crate::work::tick(3 * count);
        for side in lines {
            let from = at(side, 0.0);
            for s in rings().flat_map(|r| r.0.windows(2)) {
                let (ex, ey) = (s[1].x - s[0].x, s[1].y - s[0].y);
                let (ax, ay) = (s[0].x - from.x, s[0].y - from.y);
                let den = dx * ey - dy * ex;
                let (t, u) = ((ax * ey - ay * ex) / den, (ax * dy - ay * dx) / den);
                // Without a number where they are parallel.
                if t > 0.0 && t < 1.0 && (-NOISE..=1.0 + NOISE).contains(&u) {
                    cuts.push(t);
                }
            }
        }
        cuts.sort_by(f64::total_cmp);
        crate::work::tick(3 * count * cuts.len());
        for c in cuts.windows(2).filter(|c| c[1] > c[0]) {
            let on = |side: f64| {
                let m = at(side, f64::midpoint(c[0], c[1]));
                roof.contains(&geo::Point::new(m.x, m.y))
            };
            if !lines.into_iter().any(on) {
                outside += (c[1] - c[0]) * len;
            }
        }
    }
    outside
}

/// Whether two dormers have their walls in the same place in plan.
fn same_walls(a: &crate::model::Dormer, b: &crate::model::Dormer) -> bool {
    let starts = |d: &crate::model::Dormer| d.edges.iter().map(|e| e.start).collect::<Vec<_>>();
    a.end == b.end && starts(a) == starts(b)
}

/// The area of the pieces of `m` that are wider than [`MIN_WIDTH`]: a
/// piece's mean width is twice its area over its perimeter.
fn solid_area(m: &MultiPolygon<f64>) -> f64 {
    let ring = |r: &geo::LineString<f64>| -> f64 {
        r.0.windows(2)
            .map(|w| (w[1].x - w[0].x).hypot(w[1].y - w[0].y))
            .sum()
    };
    m.0.iter()
        .map(|poly| {
            let area = poly.unsigned_area();
            let perimeter = ring(poly.exterior()) + poly.interiors().iter().map(ring).sum::<f64>();
            if perimeter > 0.0 && 2.0 * area / perimeter >= MIN_WIDTH {
                area
            } else {
                0.0
            }
        })
        .sum()
}

/// The objects of `after` that the job did not have where they are: new
/// ones and moved or reshaped ones (compared by their plan, so a deletion
/// that shifts the list does not count as a change of the ones after it,
/// and a chimney's new top height is no move). One for one: a copy of an
/// object of the job is new. The job is `before` and, where Undo or Redo went
/// back to them, `states`: `before` holds what those held once each, however
/// many alike there were.
fn introduced(before: Option<&Project>, states: &[&Project], after: &Project) -> Vec<ItemRef> {
    fn of<T>(
        kind: ItemKind,
        known: &[&Project],
        after: &Project,
        list: impl Fn(&Project) -> &[T],
        same: impl Fn(&T, &T) -> bool,
        out: &mut Vec<ItemRef>,
    ) {
        let has = list(after);
        for (index, it) in has.iter().enumerate() {
            let alike = |all: &[T]| all.iter().filter(|o| same(o, it)).count();
            let nth = alike(&has[..=index]);
            if !known.iter().any(|p| alike(list(p)) >= nth) {
                out.push(ItemRef { kind, index });
            }
        }
    }
    let known: Vec<&Project> = before.into_iter().chain(states.iter().copied()).collect();
    let corners = |a: &crate::model::Chimney, b: &crate::model::Chimney| a.corners == b.corners;
    let mut out = Vec::new();
    let window = ItemKind::Window;
    of(
        window,
        &known,
        after,
        |p| &p.windows,
        |a, b| a == b,
        &mut out,
    );
    let chimney = ItemKind::Chimney;
    of(chimney, &known, after, |p| &p.chimneys, corners, &mut out);
    let dormer = ItemKind::Dormer;
    of(
        dormer,
        &known,
        after,
        |p| &p.dormers,
        |a, b| a == b,
        &mut out,
    );
    let opening = ItemKind::RoofOpening;
    of(
        opening,
        &known,
        after,
        |p| &p.roof_openings,
        corners,
        &mut out,
    );
    out
}

/// The towers of `after` that `before` did not have where they stand: new
/// and moved, turned or widened ones, compared by their footprint (a tier,
/// a height or a material changes no shaft).
fn introduced_towers(before: Option<&Project>, after: &Project) -> Vec<usize> {
    let had: Vec<Vec<crate::geom::Point2>> = before
        .map(|b| {
            b.towers
                .iter()
                .map(crate::tower::Tower::footprint)
                .collect()
        })
        .unwrap_or_default();
    (0..after.towers.len())
        .filter(|&i| {
            let fp = after.towers[i].footprint();
            !had.contains(&fp)
        })
        .collect()
}

/// How much of an object's plan lies within the towers' shafts.
#[derive(Debug, Clone, Default)]
struct Overlap {
    /// Solid area within any shaft, m².
    total: f64,
    /// Solid area within each tower's shaft, m², by tower index.
    shares: Vec<(usize, f64)>,
}

impl Overlap {
    /// The tower holding the largest share.
    fn tower(&self) -> Option<usize> {
        (self.shares.iter())
            .filter(|s| s.1 > SLACK)
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|s| s.0)
    }

    fn share(&self, tower: usize) -> f64 {
        (self.shares.iter())
            .find(|s| s.0 == tower)
            .map_or(0.0, |s| s.1)
    }
}

/// One side of a write (the job before or after it): the bare roof, which
/// is calculated when first needed, the towers' shafts, and the overlaps
/// worked out so far (each a calculation for a dormer).
struct Side<'a> {
    p: &'a Project,
    /// It is the job before: measured on steps of its own
    /// ([`crate::work::of_before`]).
    was: bool,
    bare: std::cell::OnceCell<Vec<crate::roof::RoofGeometry>>,
    /// The roof with its dormers, calculated when first needed.
    full: std::cell::OnceCell<Vec<crate::roof::RoofGeometry>>,
    /// Where a dormer's front may stand: the plan of the bare roof and what is
    /// not judged ([`Cover`]), worked out when first needed.
    ground: std::cell::OnceCell<Option<MultiPolygon<f64>>>,
    /// Every tower's shaft (the objects are judged against these).
    shafts: Vec<(usize, MultiPolygon<f64>)>,
    /// The shafts of the towers without problems (the dormers'), as
    /// before audit r23.
    sound: Vec<usize>,
    seen: std::cell::RefCell<std::collections::HashMap<ItemRef, Overlap>>,
    /// The buildings each object stands on and the way each window's eave
    /// runs, for [`went_along`]: read once for a write.
    stands: std::cell::RefCell<std::collections::HashMap<ItemRef, Option<Vec<usize>>>>,
    alongs: std::cell::OnceCell<Vec<Option<crate::geom::Point2>>>,
}

impl<'a> Side<'a> {
    fn of_before(p: &'a Project) -> Self {
        Side {
            was: true,
            ..Side::new(p)
        }
    }

    /// Runs `f` on the steps of its side.
    fn measured<T>(&self, f: impl FnOnce() -> T) -> T {
        crate::work::of_side(self.was, f)
    }

    fn new(p: &'a Project) -> Self {
        let mut shafts = Vec::new();
        let mut sound = Vec::new();
        for (i, t) in p.towers.iter().enumerate() {
            let fp = t.footprint();
            if fp.len() >= 3 {
                shafts.push((i, MultiPolygon::new(vec![to_geo(&fp)])));
                if t.problems().is_empty() {
                    sound.push(i);
                }
            }
        }
        Side {
            p,
            was: false,
            bare: std::cell::OnceCell::new(),
            full: std::cell::OnceCell::new(),
            ground: std::cell::OnceCell::new(),
            shafts,
            sound,
            seen: std::cell::RefCell::new(std::collections::HashMap::new()),
            stands: std::cell::RefCell::new(std::collections::HashMap::new()),
            alongs: std::cell::OnceCell::new(),
        }
    }

    fn bare(&self) -> &[crate::roof::RoofGeometry] {
        self.bare
            .get_or_init(|| self.measured(|| bare_roof(self.p)))
    }

    /// How much of the front of dormer `index` stands beside its building's
    /// roof: all of it where it stands on no roof at all (`DormerOffRoof`),
    /// else the part that lies outside the roof in plan, or the part the
    /// calculation gives no roof (`DormerBesideBuilding`), whichever is wider.
    /// The calculation alone counts nothing of a front that is turned to look
    /// back over the building (`MODEL-020`).
    fn dormer_beside(&self, index: usize) -> Beside {
        use crate::check::WarningKind;
        let full =
            (self.full).get_or_init(|| self.measured(|| super::judging::roof_or_none(self.p)));
        let Some(d) = self.p.dormers.get(index) else {
            return Beside::default();
        };
        let line = front_of(d);
        let front = Some(line.windows(2).map(|w| w[0].distance(w[1])).sum())
            .filter(|w: &f64| w.is_finite())
            .unwrap_or(0.0);
        let mut beside = Beside {
            front,
            ..Beside::default()
        };
        // A flat roof has no dormers.
        if !self.p.flat_roof {
            self.measured(|| {
                let of = || Cover::of(self).map(|c| c.roof.union(&c.unjudged));
                let Some(ground) = self.ground.get_or_init(of) else {
                    return;
                };
                beside.width = length_outside(&line, ground);
                beside.wholly = beside.width > 0.0 && beside.width >= front - MIN_WIDTH;
            });
        }
        for w in full.iter().flat_map(|g| &g.warnings) {
            if w.dormer != Some(index) {
                continue;
            }
            match w.kind {
                WarningKind::DormerOffRoof => {
                    beside.width = beside.width.max(front);
                    beside.wholly = true;
                    beside.left_out = true;
                }
                WarningKind::DormerBesideBuilding if w.value.is_finite() => {
                    beside.width = beside.width.max(w.value);
                }
                _ => {}
            }
        }
        if beside.wholly && !self.p.flat_roof {
            let ground = self.ground.get().and_then(Option::as_ref);
            beside.before = self.measured(|| before_roof(&line, ground?));
        }
        beside
    }

    fn count(&self, kind: ItemKind) -> usize {
        match kind {
            ItemKind::Window => self.p.windows.len(),
            ItemKind::Chimney => self.p.chimneys.len(),
            ItemKind::RoofOpening => self.p.roof_openings.len(),
            ItemKind::Dormer => self.p.dormers.len(),
            _ => 0,
        }
    }

    /// The plan of `item`: a dormer's calculated roof, the outline of the
    /// others (a window's in its face); `None` when it has none.
    fn plan(&self, item: ItemRef) -> Option<MultiPolygon<f64>> {
        if item.kind == ItemKind::Dormer {
            // As it is calculated on the walls alone.
            let m = self.measured(|| Places::new(self.p).dormer_roof(item.index));
            return (!m.0.is_empty()).then_some(m);
        }
        let pts = outline(self.p, self.bare(), item)?;
        (pts.len() >= 3).then(|| MultiPolygon::new(vec![to_geo(&pts)]))
    }

    /// The buildings `item` stands on, all where it stands on none; `None`
    /// where it has no plan.
    fn stands_on(&self, item: ItemRef) -> Option<Vec<usize>> {
        if let Some(on) = self.stands.borrow().get(&item) {
            return on.clone();
        }
        let on = outline(self.p, self.bare(), item).map(|pts| {
            let n = pts.len() as f64;
            let mid = crate::geom::Point2::new(
                pts.iter().map(|p| p.x).sum::<f64>() / n,
                pts.iter().map(|p| p.y).sum::<f64>() / n,
            );
            let on = buildings_at(self.p, self.bare(), mid);
            if on.is_empty() {
                (0..self.p.parts.len()).collect()
            } else {
                on
            }
        });
        self.stands.borrow_mut().insert(item, on.clone());
        on
    }

    /// The way the eave of window `index` runs.
    fn along(&self, index: usize) -> Option<crate::geom::Point2> {
        let all = (self.alongs).get_or_init(|| window_alongs_on(self.p, self.bare()));
        all.get(index).copied().flatten()
    }

    /// How much of `item` lies within the shafts (none without towers).
    fn overlap(&self, item: ItemRef) -> Overlap {
        if let Some(o) = self.seen.borrow().get(&item) {
            return o.clone();
        }
        let shafts: Vec<&(usize, MultiPolygon<f64>)> = (self.shafts.iter())
            .filter(|(i, _)| item.kind != ItemKind::Dormer || self.sound.contains(i))
            .collect();
        let o = if shafts.is_empty() {
            Overlap::default()
        } else {
            self.plan(item).map_or_else(Overlap::default, |plan| {
                let mut all = MultiPolygon::<f64>::new(Vec::new());
                let mut shares = Vec::new();
                for (i, s) in shafts {
                    all = all.union(s);
                    shares.push((*i, solid_area(&plan.intersection(s))));
                }
                Overlap {
                    total: solid_area(&plan.intersection(&all)),
                    shares,
                }
            })
        };
        self.seen.borrow_mut().insert(item, o.clone());
        o
    }
}

/// Whether the write makes `item`'s overlap with the shafts (`now`, m²,
/// in `after`) one the job did not have, or a bigger one (audit r23 design
/// 1): against the same object when `before` has as many of its kind (a
/// move, a turn, an edit in place), else against the largest overlap of
/// that kind in `before` (a copied building, a deletion that shifted the
/// list). For a new job (`before` `None`) every overlap is new. The
/// `before` side is calculated only here, so an edit that makes no
/// overlap costs no more.
fn grew(before: Option<&Side>, after: &Side, item: ItemRef, now: f64) -> bool {
    if now <= SLACK {
        return false;
    }
    let Some(b) = before else {
        return true;
    };
    let n = b.count(item.kind);
    let had = if n == after.count(item.kind) {
        b.overlap(item).total
    } else {
        (0..n)
            .map(|index| {
                b.overlap(ItemRef {
                    kind: item.kind,
                    index,
                })
                .total
            })
            .fold(0.0, f64::max)
    };
    now > had + GROWTH_SLACK
}

/// Whether the plan boxes of `a` and `b` meet, `margin` m apart at most.
fn boxes_meet(a: &[crate::geom::Point2], b: &[crate::geom::Point2], margin: f64) -> bool {
    let bbox = |s: &[crate::geom::Point2]| {
        s.iter().fold(
            [
                f64::INFINITY,
                f64::INFINITY,
                f64::NEG_INFINITY,
                f64::NEG_INFINITY,
            ],
            |r, p| [r[0].min(p.x), r[1].min(p.y), r[2].max(p.x), r[3].max(p.y)],
        )
    };
    let (a, b) = (bbox(a), bbox(b));
    a[0] - margin <= b[2] && b[0] - margin <= a[2] && a[1] - margin <= b[3] && b[1] - margin <= a[3]
}

/// The box of each building's eave outline, as its two corners; `None` for
/// one without a finite corner. Worked out once for all dormers of a job.
pub(crate) fn eave_boxes(project: &Project) -> Vec<Option<[crate::geom::Point2; 2]>> {
    use crate::geom::Point2;
    let of = |part: &crate::model::RoofPart| {
        crate::check::eave_outline(part)
            .into_iter()
            .flatten()
            .filter(|p| p.x.is_finite() && p.y.is_finite())
            .fold(None, |b: Option<[Point2; 2]>, p| {
                let [lo, hi] = b.unwrap_or([p, p]);
                Some([
                    Point2::new(lo.x.min(p.x), lo.y.min(p.y)),
                    Point2::new(hi.x.max(p.x), hi.y.max(p.y)),
                ])
            })
    };
    project.parts.iter().map(of).collect()
}

/// The plan points whose box holds dormer `d` wherever its roof runs: its own
/// wall points and the eave outlines (`eaves`, [`eave_boxes`]) of every
/// building it may stand on. A dormer's roof runs from its front walls up the slope to the main roof, often
/// several metres, so its walls alone miss a tower over its back (audit
/// r24 HUNT-2301); a tower on another house far from it still calculates no
/// dormer.
///
/// Which building it stands on only the calculation knows. Here is every one
/// whose outline its walls meet, the one whose wall it names (`MODEL-020`) and
/// the nearest to its start: where two buildings meet, the other one's outline
/// may be nearer to a dormer up the slope than its own house's (hunt PAIR-01).
/// Too many cost a calculation, one too few lets an overlap pass.
pub(crate) fn host_box(
    project: &Project,
    eaves: &[Option<[crate::geom::Point2; 2]>],
    d: &crate::model::Dormer,
) -> Vec<crate::geom::Point2> {
    use crate::own::DRAWN_EPS;
    let mut pts: Vec<_> = d.edges.iter().map(|e| e.start).collect();
    pts.push(d.end);
    pts.retain(|p| p.x.is_finite() && p.y.is_finite());
    let at = d.edges.first().map_or(d.end, |e| e.start);
    let nearest = (0..project.parts.len()).min_by(|&a, &b| {
        crate::planar::outline_distance(&project.parts[a], at)
            .total_cmp(&crate::planar::outline_distance(&project.parts[b], at))
    });
    // It may name a wall of any building with one there.
    let named = |part: &crate::model::RoofPart| {
        d.host_wall.is_some_and(|[a, b]| {
            let near = |q| part.edges.iter().any(|e| e.start.distance(q) <= DRAWN_EPS);
            near(a) && near(b)
        })
    };
    let stands_on: Vec<_> = (project.parts.iter().zip(eaves).enumerate())
        .filter_map(|(k, (part, eave))| Some((k, part, (*eave)?)))
        .filter(|(k, part, eave)| {
            Some(*k) == nearest || boxes_meet(&pts, eave, DRAWN_EPS) || named(part)
        })
        .flat_map(|(_, _, eave)| eave)
        .collect();
    pts.extend(stands_on);
    pts
}

/// The tower whose shaft dormer `index` of `project` runs into (the one
/// holding most of it), with the plan area the dormer has within the
/// shafts (m²): `None` when the job has no tower or the dormer stays clear
/// of every shaft (up to [`SLACK`] and hairline pieces, as for the other
/// objects).
pub fn dormer_in_shaft(project: &Project, index: usize) -> Option<(usize, f64)> {
    dormer_into_shaft(None, project, index)
}

/// [`dormer_in_shaft`] for an edit from `before`: `None` also when the
/// dormer's overlap with the shafts is one `before` already had and the
/// edit does not make it bigger (audit r23 HUNT-2202: a stored overlap
/// stays editable; the dormer bar and dialog ask this).
pub fn dormer_into_shaft(
    before: Option<&Project>,
    after: &Project,
    index: usize,
) -> Option<(usize, f64)> {
    if after.towers.is_empty() {
        return None;
    }
    let item = ItemRef {
        kind: ItemKind::Dormer,
        index,
    };
    let a = Side::new(after);
    let o = a.overlap(item);
    let b = before.map(Side::of_before);
    if !grew(b.as_ref(), &a, item, o.total) {
        return None;
    }
    o.tower().map(|t| (t, o.total))
}

/// The first object that the write from `before` to `after` puts (partly)
/// off the calculated roof (see the module), the first dormer it puts
/// into a tower's shaft, or the first object a new or moved tower would
/// stand over (`by_tower`), or `None`. Only an overlap of an object and a
/// shaft that the job did not have, or a bigger one, is refused (audit r23
/// design 1): moving, turning or copying a building whose tower already
/// stands over a dormer, or narrowing that dormer, passes. `before` is
/// `None` for a new job: then everything is judged.
pub fn object_off_roof(before: Option<&Project>, after: &Project) -> Option<OffRoof> {
    object_off_roof_from(before, before.as_slice(), after)
}

/// [`object_off_roof`] where `before` holds what Undo or Redo put back too.
/// That excuses only itself, as it was: how far off the roof an edited object
/// already lay is measured in the first of `states`, the job itself.
fn object_off_roof_from(
    before: Option<&Project>,
    states: &[&Project],
    after: &Project,
) -> Option<OffRoof> {
    let judged = introduced(before, states, after);
    let towers = if after.towers.is_empty() {
        Vec::new()
    } else {
        introduced_towers(before, after)
    };
    if judged.is_empty() && towers.is_empty() {
        return None;
    }
    let a = Side::new(after);
    let b = before.map(Side::of_before);
    let own = (states.first())
        .filter(|s| before.is_none_or(|b| !std::ptr::eq(**s, b)))
        .map(|s| Side::of_before(s));
    // Which object of the job before each one was.
    let was = std::cell::OnceCell::new();
    let was_of = |item: ItemRef| {
        let b = own.as_ref().or(b.as_ref())?;
        Some((b, was.get_or_init(|| Was::new(b.p, after)).of(item)?))
    };
    // Dormers against the shafts only, before the roof is calculated for
    // the others (each a calculation of its own, only in a job with towers).
    if !after.towers.is_empty() {
        for &item in judged.iter().filter(|it| it.kind == ItemKind::Dormer) {
            let o = a.overlap(item);
            if grew(b.as_ref(), &a, item, o.total) {
                return Some(OffRoof {
                    item,
                    off_area: o.total,
                    tower: o.tower(),
                    by_tower: false,
                    beside: None,
                });
            }
        }
    }
    let objects: Vec<ItemRef> = (judged.iter().copied())
        .filter(|it| it.kind != ItemKind::Dormer)
        .collect();
    if !objects.is_empty()
        && let Some(off) = objects_off(&a, b.as_ref(), &objects, &was_of)
    {
        return Some(off);
    }
    // A dormer off its building's roof (INP-006), after what it carries:
    // only one the write puts further off than the job had it.
    for &item in judged.iter().filter(|it| it.kind == ItemKind::Dormer) {
        let now = a.dormer_beside(item.index);
        if now.width <= MIN_WIDTH {
            continue;
        }
        // Measured from the building, so that small edits do not take one off
        // it. One that stood further out may move along it or come back; one
        // wholly beside it stays in its place, whatever else of it is edited,
        // or before the eave.
        let further = was_of(item).is_none_or(|(b, was)| {
            let had = b.dormer_beside(was.index);
            let (old, new) = (b.p.dormers.get(was.index), after.dormers.get(item.index));
            let stays = had.wholly && old.zip(new).is_some_and(|(o, n)| same_walls(o, n));
            had.width <= MIN_WIDTH || (now.further_than(&had) && !stays && !now.stays_before(&had))
        });
        // Taken along by its building it stands as far beside it as it did.
        let taken = || b.as_ref().is_some_and(|b| went_along(b, &a, item));
        if further && !taken() {
            return Some(OffRoof {
                item,
                off_area: 0.0,
                tower: None,
                by_tower: false,
                beside: Some(now.width),
            });
        }
    }
    // A new or moved tower over an object of the job (owner decision 1 of
    // audit r23): every object it would cover, new or not, unless the job
    // had that overlap already (a tower moved with its building).
    let eaves = std::cell::OnceCell::new();
    for t in towers {
        let Some((_, shaft)) = a.shafts.iter().find(|(i, _)| *i == t) else {
            continue;
        };
        let fp: Vec<crate::geom::Point2> = (shaft.0.iter())
            .flat_map(|poly| poly.exterior().0.iter())
            .map(|c| crate::geom::Point2::new(c.x, c.y))
            .collect();
        for kind in [
            ItemKind::Chimney,
            ItemKind::Window,
            ItemKind::RoofOpening,
            ItemKind::Dormer,
        ] {
            for index in 0..a.count(kind) {
                let item = ItemRef { kind, index };
                if kind == ItemKind::Dormer {
                    // Each dormer test is a calculation: only those near.
                    let Some(d) = after.dormers.get(index) else {
                        continue;
                    };
                    let eaves = eaves.get_or_init(|| eave_boxes(after));
                    if !a.sound.contains(&t) || !boxes_meet(&host_box(after, eaves, d), &fp, 2.0) {
                        continue;
                    }
                }
                let o = a.overlap(item);
                let share = o.share(t);
                if share > SLACK && grew(b.as_ref(), &a, item, o.total) {
                    return Some(OffRoof {
                        item,
                        off_area: share,
                        tower: Some(t),
                        by_tower: true,
                        beside: None,
                    });
                }
            }
        }
    }
    None
}

/// Where the buildings of `p` whose roof failed in `bare` could have roof:
/// within their walls and up to their largest overhang (and
/// [`MIN_WIDTH`]) around each wall, its ends included. Empty when every roof was
/// calculated.
fn failing_reach(p: &Project, bare: &[crate::roof::RoofGeometry]) -> MultiPolygon<f64> {
    use crate::geom::Point2;
    let mut zone = MultiPolygon::<f64>::new(Vec::new());
    for (part, _) in (p.parts.iter().zip(bare)).filter(|(_, g)| g.error.is_some()) {
        let walls: Vec<Point2> = part.edges.iter().map(|e| e.start).collect();
        if walls.len() >= 3 && walls.iter().all(|q| q.x.is_finite() && q.y.is_finite()) {
            zone = zone.union(&MultiPolygon::new(vec![to_geo(&walls)]));
        }
        let reach = (part.edges.iter())
            .map(|e| e.overhang)
            .filter(|o| o.is_finite())
            .fold(0.0, f64::max)
            + MIN_WIDTH;
        let n = walls.len();
        for i in 0..n {
            let (s, e) = (walls[i], walls[(i + 1) % n]);
            let len = (e.x - s.x).hypot(e.y - s.y);
            if len <= 0.0 || !len.is_finite() {
                continue;
            }
            // Along the wall and past both its ends, so the overhang at an
            // outside corner is in the reach too.
            let (dx, dy) = ((e.x - s.x) / len * reach, (e.y - s.y) / len * reach);
            let (nx, ny) = (-dy, dx);
            let (s, e) = (
                Point2::new(s.x - dx, s.y - dy),
                Point2::new(e.x + dx, e.y + dy),
            );
            let band = [
                Point2::new(s.x - nx, s.y - ny),
                Point2::new(e.x - nx, e.y - ny),
                Point2::new(e.x + nx, e.y + ny),
                Point2::new(s.x + nx, s.y + ny),
            ];
            zone = zone.union(&MultiPolygon::new(vec![to_geo(&band)]));
        }
    }
    zone
}

/// The calculated roof the objects of a job are judged against.
struct Cover {
    /// The plan of its faces.
    roof: MultiPolygon<f64>,
    /// Where a building whose roof failed could have some: what stands there
    /// is not judged (its error says enough), the objects of the other
    /// buildings are (INP-006).
    unjudged: MultiPolygon<f64>,
}

impl Cover {
    /// `None` where no roof is calculated: then nothing is judged.
    fn of(side: &Side) -> Option<Cover> {
        let bare = side.bare();
        let mut roof = MultiPolygon::<f64>::new(Vec::new());
        for f in bare
            .iter()
            .filter(|g| g.error.is_none())
            .flat_map(|g| &g.faces)
        {
            if f.polygon.len() < 3 {
                continue;
            }
            let plan: Vec<_> = f
                .polygon
                .iter()
                .map(|q| crate::geom::Point2::new(q[0], q[1]))
                .collect();
            roof = roof.union(&MultiPolygon::new(vec![to_geo(&plan)]));
        }
        (roof.unsigned_area() > 0.0).then(|| Cover {
            roof,
            unjudged: failing_reach(side.p, bare),
        })
    }

    /// What of `item` lies beside `roof`, this one or this one with the shafts
    /// cut out; `None` for an object without a plan.
    fn beside(&self, side: &Side, item: ItemRef, roof: &MultiPolygon<f64>) -> Option<Off> {
        let bare = side.bare();
        let mut pts = outline(side.p, bare, item).filter(|pts| pts.len() >= 3)?;
        let mut past = false;
        if item.kind == ItemKind::Window {
            pts = window_judged(bare, side.p.windows.get(item.index)?);
            let judged = |q: Point2| !self.unjudged.contains(&geo::Point::new(q.x, q.y));
            past = pts.iter().any(|&q| corner_past(bare, q) && judged(q));
        }
        let plan = MultiPolygon::new(vec![to_geo(&pts)]);
        let mut off = plan.difference(roof);
        if !self.unjudged.0.is_empty() {
            off = off.difference(&self.unjudged);
        }
        let area = if past {
            off.unsigned_area()
        } else {
            solid_area(&off)
        };
        Some(Off {
            all: plan.unsigned_area(),
            off,
            area,
            past,
        })
    }
}

/// What of an object lies beside the roof ([`Cover::beside`]).
struct Off {
    /// The plan area of the whole object, m².
    all: f64,
    off: MultiPolygon<f64>,
    /// The area of `off` that counts, m²: without the gaps between faces
    /// ([`solid_area`]), of a window with a corner past the roof all of it.
    area: f64,
    /// It is a window with a corner more than [`MIN_WIDTH`] past the roof.
    past: bool,
}

impl Off {
    fn is_off(&self) -> bool {
        self.past || self.area > SLACK
    }

    /// What of it lies off the roof, m² and as a share of it: only of one that
    /// lies on it in part.
    fn in_part(&self) -> Option<(f64, f64)> {
        let on = self.all - self.off.unsigned_area();
        (on > SLACK).then_some((self.area, self.area / self.all))
    }
}

/// The first of `judged` (windows, chimneys, openings of `a`) further off the
/// calculated roof than the object it was in the job before (`was_of`):
/// against the roof with the shafts cut out when the write
/// makes the object's overlap with a shaft new or bigger, else against the
/// roof as it is (a stored overlap stays editable).
fn objects_off<'s>(
    a: &Side,
    b: Option<&Side>,
    judged: &[ItemRef],
    was_of: &dyn Fn(ItemRef) -> Option<(&'s Side<'s>, ItemRef)>,
) -> Option<OffRoof> {
    let cover = Cover::of(a)?;
    let mut cut = cover.roof.clone();
    for (_, s) in &a.shafts {
        cut = cut.difference(s);
    }
    let cover_before = std::cell::OnceCell::new();
    // What of the object it was in the job before lay off the roof, on the same
    // walls: how far off another roof it lay says nothing here.
    let had = |item: ItemRef| -> Option<(f64, f64)> {
        let (b, was) = was_of(item)?;
        if b.p.parts != a.p.parts || b.p.flat_roof != a.p.flat_roof {
            return None;
        }
        b.measured(|| {
            let cover = cover_before.get_or_init(|| Cover::of(b)).as_ref()?;
            cover.beside(b, was, &cover.roof)
        })
        .and_then(|was| was.in_part())
    };
    // Whether what lay partly on the roof still does, no larger area and no
    // larger share of it beside: by its area alone one made smaller could be put
    // anywhere.
    let no_further = |item: ItemRef, now: &Off| {
        now.in_part().is_some_and(|(area, share)| {
            had(item).is_some_and(|(a, s)| area <= a + NOISE && share <= s + NOISE)
        })
    };
    judged.iter().copied().find_map(|item| {
        let into_shaft = !a.shafts.is_empty() && {
            let o = a.overlap(item);
            grew(b, a, item, o.total)
        };
        let now = cover.beside(a, item, if into_shaft { &cut } else { &cover.roof })?;
        // A stored fault may stay as large as it is or be healed, and taken
        // along by its building the object lies as far off as it did.
        let stood =
            || !into_shaft && (no_further(item, &now) || b.is_some_and(|b| went_along(b, a, item)));
        (now.is_off() && !stood()).then(|| OffRoof {
            item,
            off_area: now.area,
            tower: into_shaft
                .then(|| {
                    (a.shafts.iter())
                        .find(|(_, s)| now.off.intersection(s).unsigned_area() > SLACK)
                        .map(|&(i, _)| i)
                })
                .flatten(),
            by_tower: false,
            beside: None,
        })
    })
}

/// Whether `item` of `a` is one of `b` moved as one with the building it
/// stands on ([`moved_with_building`]); one that stands on none goes with any.
fn went_along(b: &Side, a: &Side, item: ItemRef) -> bool {
    // Mostly it is the one of its own number.
    let n = b.count(item.kind);
    let own = (item.index < n).then_some(item.index);
    let others = (0..n).filter(|k| Some(*k) != own);
    own.into_iter().chain(others).any(|index| {
        let was = ItemRef { index, ..item };
        let Some(on) = b.stands_on(was) else {
            return false;
        };
        if item.kind == ItemKind::Window {
            window_with_building((b.p, index, &on), (a.p, item.index), b.along(index))
        } else {
            moved_with_building((b.p, was, &on), (a.p, item))
        }
    })
}

/// An object's kind as the MCP tools name it.
pub fn kind_name(kind: ItemKind) -> &'static str {
    match kind {
        ItemKind::Tower => "tower",
        ItemKind::Window => "roof window",
        ItemKind::Chimney => "chimney",
        ItemKind::Dormer => "dormer",
        _ => "roof opening",
    }
}

/// The refusal of `off` as the MCP tools and the save say it: starts with
/// `object_off_roof:` or, for a tower set over an object,
/// `tower_over_object:`.
pub fn off_roof_message(off: &OffRoof) -> String {
    if off.by_tower {
        return format!(
            "tower_over_object: tower {} would stand over {} {} ({:.2} m²); move the tower or the object",
            off.tower.unwrap_or(0),
            kind_name(off.item.kind),
            off.item.index,
            off.off_area
        );
    }
    if let Some(width) = off.beside {
        return format!(
            "object_off_roof: dormer {} would stand {width:.2} m beside its building's roof; place it on the roof",
            off.item.index
        );
    }
    if off.item.kind == ItemKind::Dormer {
        return format!(
            "object_off_roof: dormer {} would run {:.2} m² into the shaft of tower {}; a dormer must stay clear of a tower's shaft: move it or make it narrower",
            off.item.index,
            off.off_area,
            off.tower.unwrap_or(0)
        );
    }
    let within = off
        .tower
        .map(|t| format!(" (inside the shaft of tower {t})"))
        .unwrap_or_default();
    format!(
        "object_off_roof: {} {} would lie {:.2} m² off the roof{within}; place it within the roof's outline",
        kind_name(off.item.kind),
        off.item.index,
        off.off_area
    )
}

/// Why a write is refused for where its objects stand: the one answer the
/// editor, its save and the MCP tools ask for ([`misplaced`]).
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Misplaced {
    OffRoof(OffRoof),
    SamePlace(SamePlace),
}

impl Misplaced {
    /// The refusal in English, the code first.
    pub fn message(&self) -> String {
        match self {
            Misplaced::OffRoof(off) => off_roof_message(off),
            Misplaced::SamePlace(s) => super::overlap::message(s),
        }
    }
}

/// The first object the write from `before` to `after` puts where it cannot
/// stand: off the roof ([`object_off_roof`]) or in the place of another one
/// (`super::overlap`, `INP-005`).
pub fn misplaced(before: Option<&Project>, after: &Project) -> Option<Misplaced> {
    misplaced_from(before, before.as_slice(), after)
}

/// [`misplaced`] with the overlaps judged against `states`
/// (`super::overlap::new_overlap_from`).
fn misplaced_from(
    before: Option<&Project>,
    states: &[&Project],
    after: &Project,
) -> Option<Misplaced> {
    object_off_roof_from(before, states, after)
        .map(Misplaced::OffRoof)
        .or_else(|| super::overlap::new_overlap_from(states, after).map(Misplaced::SamePlace))
}

/// [`misplaced`] as a refusal for a write (MCP `commit`, the app's save),
/// with the objects named as the MCP tools name them.
pub fn check_objects_write(before: Option<&Project>, after: &Project) -> Result<(), String> {
    check_objects_from(before, before.as_slice(), after)
}

/// [`check_objects_write`] with the overlaps judged against `states`. A panic
/// is the caller's: a check that failed is no answer (`INP-007`).
pub fn check_objects_from(
    before: Option<&Project>,
    states: &[&Project],
    after: &Project,
) -> Result<(), String> {
    match misplaced_from(before, states, after) {
        Some(m) => Err(m.message()),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::Point2;
    use crate::model::{Chimney, RoofWindow};

    /// The 12 x 8 m gable example, 40°, 0.5 m overhang: the roof's plan runs
    /// from x = -0.5 to 12.5 and y = -0.5 to 8.5.
    fn gable() -> Project {
        crate::examples::find("gable")
            .expect("gable example")
            .project()
    }

    fn square(x: f64, y: f64, s: f64) -> Chimney {
        Chimney {
            corners: vec![
                Point2::new(x, y),
                Point2::new(x + s, y),
                Point2::new(x + s, y + s),
                Point2::new(x, y + s),
            ],
            height: 9.0,
        }
    }

    #[test]
    fn an_object_within_the_roof_passes_one_across_its_edge_is_refused() {
        let before = gable();
        let mut p = before.clone();
        p.chimneys.push(square(8.0, 5.5, 0.6));
        assert_eq!(object_off_roof(Some(&before), &p), None);
        // Across the verge at x = 12.5: 0.3 x 0.6 m off.
        p.chimneys[0] = square(12.2, 5.5, 0.6);
        let off = object_off_roof(Some(&before), &p).expect("refused");
        assert_eq!(
            off.item,
            ItemRef {
                kind: ItemKind::Chimney,
                index: 0
            }
        );
        assert!((off.off_area - 0.18).abs() < 1e-3, "{}", off.off_area);
        assert!(
            check_objects_write(Some(&before), &p)
                .unwrap_err()
                .starts_with("object_off_roof")
        );
    }

    #[test]
    fn windows_and_openings_are_judged_by_their_outline_in_the_face() {
        let before = gable();
        let mut p = before.clone();
        p.windows.push(RoofWindow {
            x: 3.0,
            y: 1.5,
            width: 0.78,
            height: 1.18,
        });
        assert_eq!(object_off_roof(Some(&before), &p), None);
        // Its right side beyond the verge.
        p.windows[0].x = 12.0;
        assert_eq!(
            object_off_roof(Some(&before), &p).map(|o| o.item.kind),
            Some(ItemKind::Window)
        );
        p.windows[0].x = 3.0;
        // Wholly outside the building.
        p.roof_openings.push(square(20.0, 20.0, 1.0));
        assert_eq!(
            object_off_roof(Some(&before), &p).map(|o| o.item),
            Some(ItemRef {
                kind: ItemKind::RoofOpening,
                index: 0
            })
        );
    }

    #[test]
    fn only_what_the_write_introduces_is_judged() {
        let mut had = gable();
        had.chimneys.push(square(20.0, 20.0, 1.0));
        // A job that already has an object off the roof stays editable,
        // also that object's top height.
        let mut p = had.clone();
        p.parts[0].edges[0].pitch_deg = 35.0;
        p.chimneys[0].height = 12.0;
        assert_eq!(object_off_roof(Some(&had), &p), None);
        // Moving it further is judged.
        p.chimneys[0] = square(21.0, 20.0, 1.0);
        assert!(object_off_roof(Some(&had), &p).is_some());
        // Deleting an object before it does not make it new.
        let mut two = gable();
        two.chimneys = vec![square(8.0, 5.5, 0.6), square(20.0, 20.0, 1.0)];
        let mut fewer = two.clone();
        fewer.chimneys.remove(0);
        assert_eq!(object_off_roof(Some(&two), &fewer), None);
        // A new job is judged whole.
        assert!(object_off_roof(None, &had).is_some());
    }

    #[test]
    fn a_job_without_a_calculated_roof_judges_nothing() {
        let mut p = gable();
        p.parts.clear();
        p.chimneys.push(square(8.0, 5.5, 0.6));
        assert_eq!(object_off_roof(None, &p), None);
    }

    #[test]
    fn a_corner_exactly_on_the_eave_is_on_the_roof() {
        let before = gable();
        let mut p = before.clone();
        p.chimneys.push(square(2.0, -0.5, 0.6));
        assert_eq!(object_off_roof(Some(&before), &p), None);
    }

    fn example(id: &str) -> Project {
        crate::examples::find(id).expect("example").project()
    }

    fn window(x: f64, y: f64) -> RoofWindow {
        RoofWindow {
            x,
            y,
            width: 0.78,
            height: 1.18,
        }
    }

    /// The 12 x 8 hip roof with its east wall bent into an apse of 4 m: the
    /// facets do not share their apex, the union of the faces has slivers
    /// (review 2026-11-28 MATH-001).
    fn apse() -> Project {
        let mut p = example("hip");
        crate::edit::arcs::bend_wall(&mut p.parts[0], 1, 4.0, None).expect("apse");
        p
    }

    #[test]
    fn objects_wholly_on_a_curved_roof_are_not_refused_for_a_hairline_gap() {
        let before = apse();
        let (mut chimneys, mut windows) = (0, 0);
        for i in 0..8 {
            for j in -7..8 {
                let (x, y) = (12.3 + f64::from(i) * 0.4, 4.0 + f64::from(j) * 0.4 - 0.3);
                let far = [(0.0, 0.0), (0.6, 0.0), (0.0, 0.6), (0.6, 0.6)]
                    .iter()
                    .map(|(dx, dy)| (x + dx - 12.0).hypot(y + dy - 4.0))
                    .fold(0.0, f64::max);
                if far >= 3.6 {
                    continue;
                }
                let mut p = before.clone();
                p.chimneys.push(square(x, y, 0.6));
                assert_eq!(object_off_roof(Some(&before), &p), None, "chimney {x} {y}");
                chimneys += 1;
                let mut p = before.clone();
                p.windows.push(window(x, y));
                assert_eq!(object_off_roof(Some(&before), &p), None, "window {x} {y}");
                windows += 1;
            }
        }
        assert!(chimneys > 40 && windows > 40);
    }

    #[test]
    fn a_rounded_corner_takes_objects_and_the_eave_still_refuses() {
        let mut before = example("hip");
        crate::edit::arcs::round_corner(&mut before.parts[0], 1, 2.0, None).expect("corner");
        for (x, y) in [(10.5, 0.9), (10.2, 0.6), (10.8, 1.2), (9.6, 1.5)] {
            let mut p = before.clone();
            p.chimneys.push(square(x, y, 0.6));
            assert_eq!(object_off_roof(Some(&before), &p), None, "{x} {y}");
        }
        // Past the eave of the straight south side (-0.5 m): 0.3 m off.
        let mut p = before.clone();
        p.chimneys.push(square(5.0, -0.8, 0.6));
        let off = object_off_roof(Some(&before), &p).expect("refused");
        assert!((off.off_area - 0.18).abs() < 1e-3, "{}", off.off_area);
        // And past the curved eave of the apse.
        let apse = apse();
        let mut p = apse.clone();
        p.chimneys.push(square(16.2, 3.7, 0.6));
        assert!(object_off_roof(Some(&apse), &p).is_some());
    }

    #[test]
    fn a_hip_and_an_l_judge_across_their_hips_and_valley() {
        let hip = example("hip");
        let mut p = hip.clone();
        // On the hip line from the corner and across the south-east hip.
        p.chimneys.push(square(0.3, 0.3, 0.6));
        p.chimneys.push(square(11.0, 0.6, 0.6));
        p.windows.push(window(6.0, 3.7));
        assert_eq!(object_off_roof(Some(&hip), &p), None);
        p.chimneys.push(square(12.3, -0.3, 0.6));
        let off = object_off_roof(Some(&hip), &p).expect("refused at the corner");
        assert_eq!(off.item.index, 2);
        assert!((off.off_area - 0.09 * 3.0).abs() < 0.2, "{}", off.off_area);

        let l = example("l-shape");
        let mut p = l.clone();
        // Across the valley at the inner corner (7, 7), and the far wing.
        p.chimneys.push(square(6.7, 6.7, 0.6));
        p.chimneys.push(square(3.0, 11.0, 0.6));
        assert_eq!(object_off_roof(Some(&l), &p), None);
        // The notch of the L (x > 7.5, y > 7.5) is no roof.
        p.chimneys.push(square(9.0, 9.0, 0.6));
        let off = object_off_roof(Some(&l), &p).expect("refused in the notch");
        assert_eq!(off.item.index, 2);
        assert!((off.off_area - 0.36).abs() < 1e-3, "{}", off.off_area);
    }

    #[test]
    fn a_roof_that_does_not_calculate_judges_nothing_even_with_an_object_far_off() {
        let mut p = gable();
        // Two walls: no closed loop, the core ends with an error.
        p.parts[0].edges.truncate(2);
        p.chimneys.push(square(50.0, 50.0, 1.0));
        assert_eq!(object_off_roof(None, &p), None);
        assert_eq!(check_objects_write(None, &p), Ok(()));
    }

    /// Audit r22 TEST-2103 (mutant N01): a chimney 5 cm past the eave of
    /// the gable example (eave line at y = -0.5) is off the roof; 1 cm past
    /// is the tolerated rounding.
    #[test]
    fn a_chimney_five_centimetres_over_the_eave_is_off_the_roof() {
        let before = gable();
        let sq = |y: f64| Chimney {
            corners: vec![
                Point2::new(3.0, y),
                Point2::new(4.0, y),
                Point2::new(4.0, y + 1.0),
                Point2::new(3.0, y + 1.0),
            ],
            height: 9.0,
        };
        let mut p = before.clone();
        p.chimneys.push(sq(-0.55));
        let off = object_off_roof(Some(&before), &p).expect("5 cm over the eave is refused");
        assert!((off.off_area - 0.05).abs() < 1e-3, "{}", off.off_area);
        p.chimneys[0] = sq(-0.51);
        assert_eq!(object_off_roof(Some(&before), &p), None);
    }

    /// The 10 x 8 m hip roof, 40°, eave 3 m, with a square tower 2 m at
    /// (5, 1.6) (shaft y 0.6 to 2.6) and a gable dormer 1.6 m wide whose
    /// front wall stands at y = 0.3 starting at `x`.
    fn tower_and_dormer(x: f64) -> (Project, Project) {
        use crate::edit::dormers::{DormerKind, build_dormer, default_params};
        let edge = |x: f64, y: f64| crate::edit::plain_edge(Point2::new(x, y), 40.0, 3.0, 0.0);
        let mut before = Project::new("Tower");
        before.parts.push(crate::model::RoofPart::new(
            "House",
            vec![
                edge(0.0, 0.0),
                edge(10.0, 0.0),
                edge(10.0, 8.0),
                edge(0.0, 8.0),
            ],
        ));
        before.towers.push(crate::tower::Tower::pyramid(
            Point2::new(5.0, 1.6),
            2.0,
            8.0,
            3.0,
        ));
        let mut after = before.clone();
        let mut d = default_params(DormerKind::Gable, Point2::new(x, 0.3), 0.0, 4.26);
        d.width = 1.6;
        after.dormers.push(build_dormer(&d));
        (before, after)
    }

    /// Audit r22 UX-2102 (Jakub, 2026-11-30: refused, not warned): a new
    /// dormer whose roof runs into a tower's shaft is refused with the
    /// tower named, though its front wall stands in front of the shaft; the
    /// same dormer beside the shaft is not, and one the job already has
    /// stays.
    #[test]
    fn a_dormer_running_into_a_towers_shaft_is_refused() {
        let (before, after) = tower_and_dormer(4.2);
        let off = object_off_roof(Some(&before), &after).expect("refused");
        assert_eq!(off.item.kind, ItemKind::Dormer);
        assert_eq!(off.tower, Some(0));
        assert!(off.off_area > 0.01, "{}", off.off_area);
        let e = check_objects_write(Some(&before), &after).unwrap_err();
        assert!(e.starts_with("object_off_roof: dormer 0"), "{e}");
        assert!(e.contains("tower 0"), "{e}");
        // Already in the job: other edits go on.
        let mut later = after.clone();
        later.parts[0].edges[0].pitch_deg = 42.0;
        assert_eq!(object_off_roof(Some(&after), &later), None);
        // Beside the shaft.
        let (before, after) = tower_and_dormer(0.8);
        assert_eq!(object_off_roof(Some(&before), &after), None);
        // Without the tower nothing is judged for a dormer.
        let mut bare = after.clone();
        bare.towers.clear();
        let mut none = before.clone();
        none.towers.clear();
        assert_eq!(object_off_roof(Some(&none), &bare), None);
    }

    #[test]
    fn an_object_in_a_towers_shaft_is_off_the_roof_and_the_message_names_the_tower() {
        let mut before = gable();
        before.towers.push(crate::tower::Tower::pyramid(
            Point2::new(6.0, 2.0),
            2.0,
            4.0,
            2.0,
        ));
        let mut p = before.clone();
        p.chimneys.push(square(5.8, 1.8, 0.4));
        let off = object_off_roof(Some(&before), &p).expect("in the shaft");
        assert_eq!(off.tower, Some(0));
        assert!((off.off_area - 0.16).abs() < 1e-3, "{}", off.off_area);
        let e = check_objects_write(Some(&before), &p).unwrap_err();
        assert!(e.starts_with("object_off_roof: chimney 0"), "{e}");
        assert!(e.contains("tower 0"), "{e}");
        // Half in, half out of the shaft.
        p.chimneys[0] = square(6.8, 1.6, 0.6);
        assert!(object_off_roof(Some(&before), &p).is_some());
        // Beside the shaft is roof.
        p.chimneys[0] = square(8.0, 1.6, 0.6);
        assert_eq!(object_off_roof(Some(&before), &p), None);
    }
    /// `tower_and_dormer(x)` with the tower added after the dormer (allowed
    /// before audit r23, and a job saved then holds it): the dormer at 4.2
    /// runs about 2.2 m² into the shaft.
    fn dormer_under_tower(x: f64) -> Project {
        let (_, after) = tower_and_dormer(x);
        after
    }

    fn moved(p: &Project, m: crate::edit::transform::PlanMap, copies: u32) -> Project {
        let mut q = p.clone();
        assert!(!crate::edit::transform::transform_part(&mut q, 0, m, copies).is_empty());
        q
    }

    /// Audit r23 HUNT-2202 / TEST-2202 (owner decision 2): a job whose
    /// tower already stands over a dormer stays editable: moving, turning
    /// or copying the building, its height, a material of the dormer and a
    /// narrower dormer pass; only a wider overlap is refused.
    #[test]
    fn a_stored_overlap_of_a_dormer_and_a_shaft_keeps_the_job_editable() {
        use crate::edit::transform::PlanMap;
        let job = dormer_under_tower(4.2);
        assert!(dormer_in_shaft(&job, 0).is_some_and(|(_, a)| a > 1.0));
        let moves = [
            PlanMap::Move { dx: 1.0, dy: 0.0 },
            PlanMap::Rotate {
                centre: Point2::new(5.0, 4.0),
                deg: 90.0,
            },
        ];
        for m in moves {
            let after = moved(&job, m, 0);
            assert_eq!(object_off_roof(Some(&job), &after), None, "{m:?}");
        }
        let copied = moved(&job, PlanMap::Move { dx: 20.0, dy: 0.0 }, 1);
        assert_eq!(copied.dormers.len(), 2);
        assert_eq!(object_off_roof(Some(&job), &copied), None, "copy");
        let mut higher = job.clone();
        crate::edit::height::set_part_height(&mut higher, 0, 9.0).expect("height");
        assert_eq!(object_off_roof(Some(&job), &higher), None, "height");
        let mut material = job.clone();
        for e in &mut material.dormers[0].edges {
            e.material = 2;
        }
        assert_ne!(material.dormers[0], job.dormers[0]);
        assert_eq!(object_off_roof(Some(&job), &material), None, "material");
        // Narrower (the advice of the refusal) passes, wider is refused.
        let narrow = {
            use crate::edit::dormers::{DormerKind, build_dormer, default_params};
            let mut d = default_params(DormerKind::Gable, Point2::new(4.2, 0.3), 0.0, 4.26);
            d.width = 1.0;
            let mut p = job.clone();
            p.dormers[0] = build_dormer(&d);
            p
        };
        assert_eq!(object_off_roof(Some(&job), &narrow), None, "narrower");
        let wide = {
            use crate::edit::dormers::{DormerKind, build_dormer, default_params};
            let mut d = default_params(DormerKind::Gable, Point2::new(4.2, 0.3), 0.0, 4.26);
            d.width = 2.4;
            let mut p = job.clone();
            p.dormers[0] = build_dormer(&d);
            p
        };
        let off = object_off_roof(Some(&job), &wide).expect("wider is refused");
        assert_eq!(off.item.kind, ItemKind::Dormer);
        assert!(!off.by_tower);
    }

    /// Audit r23 HUNT-2202: a chimney or a window a tower already stands
    /// over does not stop the building from moving; a new chimney into the
    /// shaft is still refused.
    #[test]
    fn a_stored_overlap_of_a_chimney_or_window_and_a_shaft_does_not_block_a_move() {
        use crate::edit::transform::PlanMap;
        let mut job = gable();
        job.chimneys.push(square(5.8, 1.8, 0.4));
        job.windows.push(window(8.0, 1.5));
        job.towers.push(crate::tower::Tower::pyramid(
            Point2::new(6.0, 2.0),
            2.0,
            4.0,
            2.0,
        ));
        job.towers.push(crate::tower::Tower::pyramid(
            Point2::new(8.4, 2.0),
            1.6,
            4.0,
            2.0,
        ));
        let after = moved(&job, PlanMap::Move { dx: 1.0, dy: 0.5 }, 0);
        assert_eq!(object_off_roof(Some(&job), &after), None);
        let mut more = job.clone();
        more.parts[0].edges[0].pitch_deg = 35.0;
        assert_eq!(object_off_roof(Some(&job), &more), None);
        // A second chimney into the shaft: the job had one chimney with
        // 0.16 m² in it, this one has 0.36 m².
        let mut new = job.clone();
        new.chimneys.push(square(5.7, 1.7, 0.6));
        let off = object_off_roof(Some(&job), &new).expect("new chimney in a shaft");
        assert_eq!(off.item.index, 1);
        assert_eq!(off.tower, Some(0));
    }

    /// Audit r23 UX-2201 (owner decision 1): a tower set or moved over a
    /// chimney, window, opening or dormer of the job is refused with the
    /// object named; beside them it is not, and a tower moved together
    /// with its building passes.
    #[test]
    fn a_tower_set_over_an_object_is_refused_and_names_it() {
        use crate::edit::transform::PlanMap;
        let mut job = gable();
        job.chimneys.push(square(2.0, 2.0, 0.6));
        job.windows.push(window(5.0, 1.5));
        job.roof_openings.push(square(8.0, 1.5, 0.8));
        let tower = |x: f64, y: f64| crate::tower::Tower::pyramid(Point2::new(x, y), 2.0, 4.0, 2.0);
        for (x, y, kind, index) in [
            (2.3, 2.3, ItemKind::Chimney, 0),
            (5.4, 2.0, ItemKind::Window, 0),
            (8.4, 1.9, ItemKind::RoofOpening, 0),
        ] {
            let mut p = job.clone();
            p.towers.push(tower(x, y));
            let off = object_off_roof(Some(&job), &p).expect("refused");
            assert!(off.by_tower, "{kind:?}");
            assert_eq!(off.item, ItemRef { kind, index });
            assert_eq!(off.tower, Some(0));
            let e = check_objects_write(Some(&job), &p).unwrap_err();
            assert!(
                e.starts_with("tower_over_object: tower 0 would stand over"),
                "{e}"
            );
        }
        // Beside every object.
        let mut clear = job.clone();
        clear.towers.push(tower(3.0, 6.5));
        assert_eq!(object_off_roof(Some(&job), &clear), None);
        // Moved onto the chimney later.
        let mut onto = clear.clone();
        onto.towers[0].center = Point2::new(2.3, 2.3);
        assert!(object_off_roof(Some(&clear), &onto).is_some_and(|o| o.by_tower));
        // A tier or material change of a tower standing over a chimney is no move.
        let mut over = job.clone();
        over.towers.push(tower(2.3, 2.3));
        let mut tier = over.clone();
        tier.towers[0].base_height = 5.0;
        assert_eq!(object_off_roof(Some(&over), &tier), None);
        // The building moved with its tower and objects.
        let after = moved(&over, PlanMap::Move { dx: 3.0, dy: 0.0 }, 0);
        assert_eq!(object_off_roof(Some(&over), &after), None);
        // Over a dormer.
        let (no_tower, _) = tower_and_dormer(4.2);
        let mut dormer_only = dormer_under_tower(4.2);
        dormer_only.towers.clear();
        let _ = no_tower;
        let with = dormer_under_tower(4.2);
        let off = object_off_roof(Some(&dormer_only), &with).expect("tower over a dormer");
        assert!(off.by_tower);
        assert_eq!(
            off.item,
            ItemRef {
                kind: ItemKind::Dormer,
                index: 0
            }
        );
        assert!(
            check_objects_write(Some(&dormer_only), &with)
                .unwrap_err()
                .contains("would stand over dormer 0")
        );
    }

    /// Audit r23 TEST-2202 (mutant D2): a dormer reaching 0.2 m² into a
    /// shaft is refused, one 0.1 m clear of it is not.
    #[test]
    fn a_dormer_just_reaching_into_a_shaft_is_refused() {
        let (before, into) = tower_and_dormer(2.6);
        let off = object_off_roof(Some(&before), &into).expect("refused");
        assert!((off.off_area - 0.204).abs() < 0.01, "{}", off.off_area);
        let (before, clear) = tower_and_dormer(2.4);
        assert_eq!(object_off_roof(Some(&before), &clear), None);
    }

    /// Audit r24 HUNT-2301 / TEST-2301: a tower over the back of a deep
    /// dormer, more than 2 m behind its front walls, is refused as one over
    /// its front is; a tower on another building is not.
    #[test]
    fn a_tower_over_the_back_of_a_deep_dormer_is_refused() {
        use crate::edit::dormers::{self, DormerKind};
        let e = |x: f64, y: f64| crate::edit::plain_edge(Point2::new(x, y), 40.0, 3.0, 0.0);
        let mut job = Project::new("Deep dormer");
        job.parts.push(crate::RoofPart::new(
            "House",
            vec![e(0.0, 0.0), e(10.0, 0.0), e(10.0, 8.0), e(0.0, 8.0)],
        ));
        let mut d = dormers::default_params(DormerKind::Gable, Point2::new(3.0, 0.3), 0.0, 4.26);
        d.width = 4.0;
        job.dormers.push(dormers::build_dormer(&d));
        let roof = Places::new(&job).dormer_roof(0);
        let back = (roof.0.iter().flat_map(|p| p.exterior().coords()))
            .map(|q| q.y)
            .fold(f64::NEG_INFINITY, f64::max);
        assert!(back > 0.3 + 2.0 + 0.8, "the dormer reaches y = {back}");
        let t = crate::tower::Tower::pyramid(Point2::new(5.0, back - 0.7), 0.6, 9.0, 2.0);
        let mut with = job.clone();
        with.towers.push(t.clone());
        let off = object_off_roof(Some(&job), &with).expect("the tower over the dormer's back");
        assert!(off.by_tower);
        assert_eq!(
            off.item,
            ItemRef {
                kind: ItemKind::Dormer,
                index: 0
            }
        );
        // The same tower on a second building far off is not judged.
        let mut far = job.clone();
        far.parts.push(crate::RoofPart::new(
            "Shed",
            vec![e(40.0, 0.0), e(50.0, 0.0), e(50.0, 8.0), e(40.0, 8.0)],
        ));
        let mut beside = far.clone();
        beside.towers.push(crate::tower::Tower::pyramid(
            Point2::new(45.0, 4.0),
            0.6,
            9.0,
            2.0,
        ));
        assert_eq!(object_off_roof(Some(&far), &beside), None);
    }

    /// Audit r24 TEST-2302 (mutant T4: the overlap compared with the
    /// largest of the kind instead of the same object): chimney 0 already
    /// stands 0.16 m² in a shaft; chimney 1, clear so far, moved 0.08 m²
    /// into it is refused, though that is below chimney 0's overlap.
    #[test]
    fn a_second_chimney_moved_a_little_into_a_shaft_is_refused() {
        let mut job = gable();
        job.chimneys.push(square(5.8, 1.8, 0.4));
        job.chimneys.push(square(2.0, 2.0, 0.4));
        job.towers.push(crate::tower::Tower::pyramid(
            Point2::new(6.0, 2.0),
            2.0,
            4.0,
            2.0,
        ));
        let mut moved = job.clone();
        moved.chimneys[1] = square(6.8, 2.0, 0.4);
        let off = object_off_roof(Some(&job), &moved).expect("chimney 1 moved into the shaft");
        assert_eq!(
            off.item,
            ItemRef {
                kind: ItemKind::Chimney,
                index: 1
            }
        );
    }

    /// PAIR-01: whichever building a dormer stands on, its calculated roof
    /// lies in the box it is looked for in: dormers all over a house with a
    /// wing and one with a building against its verge, some naming a wall.
    #[test]
    fn the_box_a_dormer_is_looked_for_in_holds_its_roof() {
        use crate::edit::dormers::{self, DormerKind};
        let part = |[x, y]: [f64; 2], [w, d]: [f64; 2], [a, b]: [f64; 2], eave: f64| {
            let e = |x, y, pitch| crate::edit::plain_edge(Point2::new(x, y), pitch, eave, 0.3);
            let walls = vec![
                e(x, y, a),
                e(x + w, y, b),
                e(x + w, y + d, a),
                e(x, y + d, b),
            ];
            crate::RoofPart::new("Part", walls)
        };
        let house = part([0.0, 0.0], [14.0, 9.0], [42.0, 90.0], 3.0);
        let mut seen = [0, 0];
        for second in [
            part([3.0, -5.0], [4.0, 6.0], [90.0, 35.0], 2.6),
            part([13.0, 2.0], [6.0, 5.0], [30.0, 90.0], 3.4),
            part([5.0, 8.0], [5.0, 6.0], [90.0, 50.0], 3.0),
        ] {
            let mut job = Project::new("Two buildings");
            job.parts = vec![house.clone(), second];
            let roofs = bare_roof(&job);
            for step in 0..120 {
                let at = Point2::new(
                    0.5 + 1.3 * f64::from(step % 13),
                    -4.0 + 1.7 * f64::from(step / 13),
                );
                let Some(z) = crate::edit::probe::roof_height_at(&roofs, at) else {
                    continue;
                };
                for deg in [0f64, 90.0, 180.0, 270.0] {
                    let mut d =
                        dormers::default_params(DormerKind::Gable, at, deg.to_radians(), z + 0.8);
                    d.width = 1.6;
                    let mut d = dormers::build_dormer(&d);
                    if step % 3 == 0 {
                        let e = &job.parts[step as usize % 2].edges;
                        d.host_wall = Some([e[0].start, e[1].start]);
                    }
                    job.dormers = vec![d];
                    let roof = Places::new(&job).dormer_roof(0);
                    let held = host_box(&job, &eave_boxes(&job), &job.dormers[0]);
                    let within =
                        |q: &geo::Coord<f64>| boxes_meet(&held, &[Point2::new(q.x, q.y)], 1e-6);
                    let corners = || roof.0.iter().flat_map(|p| p.exterior().coords());
                    assert!(corners().all(within), "{at:?} {deg}: {roof:?}");
                    seen[usize::from(corners().next().is_some())] += 1;
                }
            }
        }
        assert!(seen[1] > 300, "{seen:?}");
    }
}
