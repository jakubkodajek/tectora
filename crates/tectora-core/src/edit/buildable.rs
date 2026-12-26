//! The edit rule of `INP-007`: no write introduces a wall value or an
//! outline that cannot be a roof. One check for every write path, beside
//! `wallrules` and `overlap`, asked by `edit::check_written`; the editor asks
//! before an edit (`commands::check_wall_rules`).
//!
//! Only what the write introduces is refused. A building, dormer or tower
//! that stands as it stood is not looked at; one the write changes may break
//! a rule no worse than the one it was. Pure: no roof is calculated.

use crate::check::coincide::too_thin;
use crate::geom::{Point2, signed_area};
use crate::model::{
    DACAD_MATERIALS, Dormer, EdgeDef, MAX_HEIGHT, MAX_WALL_OVERHANG, Problem, ProblemItem, Project,
    RoofPart,
};
use crate::tower::Tower;

/// By how much the rounding of moved corners to millimetres may change a
/// width of `too_thin`, m.
const ROUNDING: f64 = 2e-3;

/// Two walls within this sine of each other's direction lie along one line:
/// corners rounded to millimetres turn a wall of a metre by as much.
const PARALLEL: f64 = 5e-3;

/// The rule codes of this module with their English texts.
pub const BUILD_RULES: [(&str, &str); 7] = [
    (
        "outline_too_thin",
        "the building, or a piece or gap of it, would be narrower than 5 cm between two walls; move or delete a corner",
    ),
    (
        "wall_past_opposite",
        "the wall would go past the opposite one and turn the building over; shift it by less",
    ),
    (
        "eave_range",
        "an eave height is at most 1000 m; check m against cm or mm",
    ),
    (
        "overhang_range",
        "an overhang is at most 20 m; check m against cm or mm",
    ),
    (
        "height_range",
        "a building or tower height is at most 1000 m; check m against cm or mm",
    ),
    (
        "material_unknown",
        "no material of the job has this number: 1 tiles, 2 sheet metal, 3 stone, 4 slate, 5 solar panels, or a number the job names itself (material_names)",
    ),
    ("priority_range", "priority must be 0 or 1"),
];

/// Problems of a building ([`Project::problems`]) a write may not introduce.
/// The wall rules' own codes are `wallrules`'; a wall of no length and walls
/// on each other are still taken and told after (`INP-007`).
const PROBLEMS: [&str; 10] = [
    "too_few_edges",
    "walls_cross",
    "start_nan",
    "pitch_range",
    "eave_nan",
    "eave_negative",
    "overhang_negative",
    "overhang_nan",
    "direction_nan",
    "stacked_nan",
];

/// Whether `code` is one a [`BuildRefusal`] may carry.
pub fn is_build_code(code: &str) -> bool {
    BUILD_RULES.iter().any(|(c, _)| *c == code) || PROBLEMS.contains(&code)
}

/// What a write would introduce: the app names and translates it, MCP gives
/// [`BuildRefusal::text`].
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct BuildRefusal {
    /// `part`, `dormer` or `tower`.
    pub owner: ProblemItem,
    /// Index of it.
    pub index: usize,
    /// The wall's index within it, where one is to blame.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub edge: Option<usize>,
    pub code: &'static str,
}

impl BuildRefusal {
    /// `overhang_range: part 0, edge 2: an overhang is at most 20 m; …`.
    pub fn text(&self) -> String {
        let owner = match self.owner {
            ProblemItem::Dormer => "dormer",
            ProblemItem::Tower => "tower",
            _ => "part",
        };
        let edge = self.edge.map_or(String::new(), |e| format!(", edge {e}"));
        let what = (BUILD_RULES.iter())
            .chain(EdgeDef::PROBLEMS.iter())
            .find(|(c, _)| *c == self.code)
            .map_or_else(
                || match self.code {
                    "too_few_edges" => "needs at least 3 walls",
                    _ => "the outline would cross itself; move a corner",
                },
                |(_, t)| t,
            );
        format!("{}: {owner} {}{edge}: {what}", self.code, self.index)
    }
}

/// One broken rule of a building, dormer or tower.
#[derive(Clone)]
struct Broken {
    code: &'static str,
    edge: Option<usize>,
    /// How bad it is: more is worse.
    by: f64,
}

/// What the job before the write had: a value is no news where one of its
/// walls has the very same (a wall split, a building copied).
struct Known<'a> {
    states: &'a [&'a Project],
}

impl Known<'_> {
    fn has(&self, wall: impl Fn(&EdgeDef) -> bool) -> bool {
        self.states.iter().any(|s| {
            (s.parts.iter().flat_map(|p| &p.edges))
                .chain(s.dormers.iter().flat_map(|d| &d.edges))
                .any(&wall)
        })
    }
    fn has_tier(&self, material: u8) -> bool {
        (self.states.iter())
            .flat_map(|s| s.towers.iter().flat_map(|t| &t.tiers))
            .any(|t| t.material == material)
    }
}

/// Whether the job gives material `m` a meaning: one of the app's list, or a
/// number it names itself.
fn material_known(p: &Project, m: u8) -> bool {
    (1..=DACAD_MATERIALS).contains(&m)
        || (m > DACAD_MATERIALS
            && (p.material_names.get(usize::from(m) - 1)).is_some_and(|n| !n.trim().is_empty()))
}

/// The worst of `values` (each with its wall) over `max`.
fn over(
    code: &'static str,
    max: f64,
    values: impl Iterator<Item = (usize, f64)>,
) -> Option<Broken> {
    values
        .filter(|(_, v)| *v > max)
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, by)| Broken {
            code,
            edge: Some(i),
            by,
        })
}

/// The value rules `walls` break, one [`Broken`] for each code. `news` says
/// which walls to judge for a value: all, or without those the job had.
fn broken_walls(job: &Project, walls: &[EdgeDef], known: Option<&Known>) -> Vec<Broken> {
    let had = |f: &dyn Fn(&EdgeDef) -> bool| known.is_some_and(|k| k.has(f));
    let each = || walls.iter().enumerate();
    let mut out: Vec<Broken> = Vec::new();
    for (i, e) in each() {
        for (code, _) in e.problems() {
            if PROBLEMS.contains(&code) && !out.iter().any(|b| b.code == code) {
                out.push(Broken {
                    code,
                    edge: Some(i),
                    by: 1.0,
                });
            }
        }
    }
    let eaves = each()
        .filter(|(_, e)| !had(&|o| o.eave_height == e.eave_height))
        .map(|(i, e)| (i, e.eave_height));
    out.extend(over("eave_range", MAX_HEIGHT, eaves));
    let overhangs = each()
        .filter(|(_, e)| !had(&|o| o.overhang == e.overhang))
        .map(|(i, e)| (i, e.overhang));
    out.extend(over("overhang_range", MAX_WALL_OVERHANG, overhangs));
    // No number is nearer to a known one than another: only the very same.
    let odd = |code, i| Broken {
        code,
        edge: Some(i),
        by: f64::INFINITY,
    };
    let material = each()
        .find(|(_, e)| !material_known(job, e.material) && !had(&|o| o.material == e.material));
    out.extend(material.map(|(i, _)| odd("material_unknown", i)));
    let priority = each().find(|(_, e)| e.priority > 1 && !had(&|o| o.priority == e.priority));
    out.extend(priority.map(|(i, _)| odd("priority_range", i)));
    out
}

fn broken_part(job: &Project, part: &RoofPart, known: Option<&Known>) -> Vec<Broken> {
    let mut out = broken_walls(job, &part.edges, known);
    if part.edges.len() < 3 {
        out.push(Broken {
            code: "too_few_edges",
            edge: None,
            by: (3 - part.edges.len()) as f64,
        });
    }
    let crossing = crate::model::crossing_walls(part);
    if let Some(&i) = crossing.first() {
        out.push(Broken {
            code: "walls_cross",
            edge: Some(i),
            by: crossing.len() as f64,
        });
    }
    if let Some((edge, width)) = too_thin(part) {
        out.push(Broken {
            code: "outline_too_thin",
            edge,
            by: -width,
        });
    }
    if let Some(by) = part.height.filter(|h| *h > MAX_HEIGHT) {
        out.push(Broken {
            code: "height_range",
            edge: None,
            by,
        });
    }
    out
}

fn broken_tower(job: &Project, tower: &Tower, known: Option<&Known>) -> Vec<Broken> {
    let mut out = Vec::new();
    if tower.base_height > MAX_HEIGHT {
        out.push(Broken {
            code: "height_range",
            edge: None,
            by: tower.base_height,
        });
    }
    let odd = tower.tiers.iter().any(|t| {
        !material_known(job, t.material) && !known.is_some_and(|k| k.has_tier(t.material))
    });
    if odd {
        out.push(Broken {
            code: "material_unknown",
            edge: None,
            by: f64::INFINITY,
        });
    }
    out
}

/// Which of `after` stand as one of `had` stood, one for one, and which of
/// `had` are left.
fn unchanged<T: PartialEq>(had: &[&T], after: &[T]) -> (Vec<bool>, Vec<bool>) {
    let mut left = vec![true; had.len()];
    let same = (after.iter())
        .map(|a| {
            let at = (0..had.len()).find(|&i| left[i] && had[i] == a);
            if let Some(i) = at {
                left[i] = false;
            }
            at.is_some()
        })
        .collect();
    (same, left)
}

/// The first of `new` that none of `old` covers, one for one, the worst
/// first: `slack` is what rounding adds.
fn uncovered<K: Copy>(
    mut new: Vec<(K, Broken)>,
    mut old: Vec<Broken>,
    slack: f64,
) -> Option<(K, Broken)> {
    new.sort_by(|a, b| b.1.by.total_cmp(&a.1.by));
    old.sort_by(|a, b| b.by.total_cmp(&a.by));
    for (k, b) in new {
        match old.iter().position(|o| o.code == b.code) {
            Some(i) if b.by.is_finite() && b.by <= old[i].by + slack => {
                old.remove(i);
            }
            _ => return Some((k, b)),
        }
    }
    None
}

/// The first rule one of `after` newly breaks, by `broken`.
fn first_of<T: PartialEq>(
    owner: ProblemItem,
    had: &[&T],
    after: &[T],
    old: impl Fn(&T) -> Vec<Broken>,
    new: impl Fn(&T) -> Vec<Broken>,
) -> Option<BuildRefusal> {
    let (same, left) = unchanged(had, after);
    let news: Vec<(usize, Broken)> = (after.iter().enumerate())
        .filter(|(i, _)| !same[*i])
        .flat_map(|(i, a)| new(a).into_iter().map(move |b| (i, b)))
        .collect();
    if news.is_empty() {
        return None;
    }
    let olds = (had.iter().zip(left))
        .filter(|(_, left)| *left)
        .flat_map(|(h, _)| old(h))
        .collect();
    uncovered(news, olds, ROUNDING).map(|(index, b)| BuildRefusal {
        owner,
        index,
        edge: b.edge,
        code: b.code,
    })
}

/// The first building of `after` that lies turned over against each of
/// `states`: its corners ran counter-clockwise, as every tool stores them,
/// and run clockwise with every wall along its old line. That is a wall
/// pushed past the opposite one, not an outline drawn anew.
fn turned_over(states: &[&Project], after: &Project) -> Option<BuildRefusal> {
    if states.is_empty() {
        return None;
    }
    let along = |p: &RoofPart| -> Vec<Point2> {
        let o = p.outline();
        (0..o.len())
            .map(|i| (o[i], o[(i + 1) % o.len()]))
            .map(|(a, b)| {
                let len = a.distance(b).max(f64::MIN_POSITIVE);
                Point2::new((b.x - a.x) / len, (b.y - a.y) / len)
            })
            .collect()
    };
    (after.parts.iter().enumerate()).find_map(|(index, part)| {
        if signed_area(&part.outline()) >= 0.0 {
            return None;
        }
        let now = along(part);
        let turned = |s: &&Project| {
            let was = s.parts.get(index).filter(|p| p.edges.len() == now.len())?;
            if signed_area(&was.outline()) <= 0.0 {
                return None;
            }
            // The walls that run the other way lie past each other.
            let was = along(was);
            let mut back = None;
            for (i, (a, b)) in was.iter().zip(&now).enumerate() {
                if (a.x * b.y - a.y * b.x).abs() > PARALLEL {
                    return None;
                }
                if a.x * b.x + a.y * b.y < 0.0 {
                    back = back.or(Some(i));
                }
            }
            back
        };
        let edges: Option<Vec<usize>> = states.iter().map(turned).collect();
        Some(BuildRefusal {
            owner: ProblemItem::Part,
            index,
            edge: edges?.first().copied(),
            code: "wall_past_opposite",
        })
    })
}

/// The first rule of this module `after` breaks and none of `states` did:
/// the job before the write and, for a revert, the version it goes back to;
/// none for a new job, where every rule counts. `restored` holds the
/// buildings, dormers and towers Undo or Redo put back: they are the job's
/// own too.
pub fn first_unbuildable(
    states: &[&Project],
    restored: Option<&Project>,
    after: &Project,
) -> Option<BuildRefusal> {
    fn all<'a, T: PartialEq>(
        states: &[&'a Project],
        of: impl Fn(&'a Project) -> &'a [T],
    ) -> Vec<&'a T> {
        let mut out: Vec<&T> = Vec::new();
        for s in states {
            // What two states share is one.
            let new: Vec<&T> = of(s).iter().filter(|t| !out.contains(t)).collect();
            out.extend(new);
        }
        out
    }
    let own: Vec<&Project> = states.iter().copied().chain(restored).collect();
    let known = Known { states: &own };
    let parts = all(&own, |s| &s.parts);
    let dormers = all::<Dormer>(&own, |s| &s.dormers);
    let towers = all::<Tower>(&own, |s| &s.towers);
    first_of(
        ProblemItem::Part,
        &parts,
        &after.parts,
        |p| broken_part(after, p, None),
        |p| broken_part(after, p, Some(&known)),
    )
    .or_else(|| {
        first_of(
            ProblemItem::Dormer,
            &dormers,
            &after.dormers,
            |d| broken_walls(after, &d.edges, None),
            |d| broken_walls(after, &d.edges, Some(&known)),
        )
    })
    .or_else(|| {
        first_of(
            ProblemItem::Tower,
            &towers,
            &after.towers,
            |t| broken_tower(after, t, None),
            |t| broken_tower(after, t, Some(&known)),
        )
    })
    .or_else(|| turned_over(states, after))
}

/// [`first_unbuildable`] as the refusal text of a write.
pub fn check_buildable(before: Option<&Project>, after: &Project) -> Result<(), String> {
    match first_unbuildable(before.as_slice(), None, after) {
        Some(r) => Err(r.text()),
        None => Ok(()),
    }
}

/// The input problems ([`Project::problems`]) of `after` that none of
/// `known` had. A problem already there does not block edits of other items
/// (HUNTC-005): it stays with its item, at its place in the list or, moved
/// there by another one's deletion, the very same.
fn new_problems(known: &[&Project], after: &Project) -> Vec<Problem> {
    fn same<T: PartialEq>(a: &[T], i: usize, b: &[T], j: usize) -> bool {
        a.get(i).is_some_and(|x| b.get(j) == Some(x))
    }
    let is = |k: &Project, p: &Problem, q: &Problem| {
        if (p.item, p.code) != (q.item, q.code) {
            return false;
        }
        let (i, j) = (p.index, q.index);
        (i, p.edge) == (j, q.edge)
            || match p.item {
                ProblemItem::Part => same(&after.parts, i, &k.parts, j),
                ProblemItem::Dormer => same(&after.dormers, i, &k.dormers, j),
                ProblemItem::Chimney => same(&after.chimneys, i, &k.chimneys, j),
                ProblemItem::Opening => same(&after.roof_openings, i, &k.roof_openings, j),
                ProblemItem::Window => same(&after.windows, i, &k.windows, j),
                ProblemItem::Tower => same(&after.towers, i, &k.towers, j),
            }
    };
    let mut now = after.problems();
    if !now.is_empty() {
        let was: Vec<(&Project, Vec<Problem>)> = known.iter().map(|k| (*k, k.problems())).collect();
        now.retain(|p| !was.iter().any(|(k, qs)| qs.iter().any(|q| is(k, p, q))));
    }
    now
}

/// Refuses a write that adds any input problem, as the tools that make or
/// place one thing do, before the check of every write: also a wall of no
/// length and walls on each other, which that one does not refuse
/// (`INP-007`). Indices in the message are from 0.
pub fn check_new_problems(before: &Project, after: &Project) -> Result<(), String> {
    let new = new_problems(&[before], after);
    if new.is_empty() {
        return Ok(());
    }
    Err(new
        .iter()
        .map(|p| after.describe(p))
        .collect::<Vec<_>>()
        .join("; "))
}

/// The first object (window, chimney, opening, a dormer's end) the write
/// gives an input problem, for `edit::check_written`. Its walls are
/// [`first_unbuildable`]'s; a tower the core does not calculate is still
/// taken and told after (`INP-007`), its own tools refuse it.
pub(super) fn first_broken_object(known: &[&Project], after: &Project) -> Option<String> {
    let object = |p: &&Problem| match p.item {
        ProblemItem::Part | ProblemItem::Tower => false,
        ProblemItem::Dormer => p.edge.is_none(),
        _ => true,
    };
    let new = new_problems(known, after);
    new.iter().find(object).map(|p| after.describe(p))
}
