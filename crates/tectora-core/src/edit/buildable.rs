//! The edit rule of `INP-007`: no write introduces a wall value or an
//! outline that cannot be a roof. One check for every write path, beside
//! `wallrules` and `overlap`, asked by `edit::check_written`; the editor asks
//! before an edit (`commands::check_wall_rules`).
//!
//! Only what the write introduces is refused. A building, dormer or tower
//! that stands as it stood is not looked at; one the write changes may break
//! a rule no worse than the one it was. Pure: no roof is calculated.

use super::turned;
use crate::check::coincide::too_thin;
use crate::model::{
    DACAD_MATERIALS, Dormer, EdgeDef, MAX_HEIGHT, MAX_WALL_OVERHANG, Problem, ProblemItem, Project,
    RoofPart,
};
use crate::tower::Tower;

/// By how much the rounding of moved corners to millimetres may change a
/// width of `too_thin`, m.
const ROUNDING: f64 = 2e-3;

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

/// One broken rule of a building or tower, or of one wall.
#[derive(Clone)]
struct Broken {
    code: &'static str,
    edge: Option<usize>,
    /// How bad it is: more is worse.
    by: f64,
    /// The value itself, where it is one of a wall.
    value: f64,
}

/// Whether the job gives material `m` a meaning: one of the app's list, or a
/// number it names itself.
fn material_known(p: &Project, m: u8) -> bool {
    (1..=DACAD_MATERIALS).contains(&m)
        || (m > DACAD_MATERIALS
            && (p.material_names.get(usize::from(m) - 1)).is_some_and(|n| !n.trim().is_empty()))
}

/// Every value rule each of `walls` of `job` breaks.
fn broken_walls(job: &Project, walls: &[EdgeDef]) -> Vec<Broken> {
    let mut out: Vec<Broken> = Vec::new();
    for (i, e) in walls.iter().enumerate() {
        let mut add = |code, value: f64, by: f64| {
            out.push(Broken {
                code,
                edge: Some(i),
                by,
                value,
            })
        };
        for (code, _) in e.problems().filter(|(c, _)| PROBLEMS.contains(c)) {
            let (value, by) = match code {
                "pitch_range" => (e.pitch_deg, (-e.pitch_deg).max(e.pitch_deg - 180.0)),
                "eave_negative" => (e.eave_height, -e.eave_height),
                "overhang_negative" => (e.overhang, -e.overhang),
                _ => (0.0, 0.0),
            };
            // No number is as bad as any other.
            add(code, value, if by.is_nan() { 0.0 } else { by });
        }
        if e.eave_height > MAX_HEIGHT {
            add("eave_range", e.eave_height, e.eave_height);
        }
        if e.overhang > MAX_WALL_OVERHANG {
            add("overhang_range", e.overhang, e.overhang);
        }
        // No number is nearer to a known one than another: only the very same.
        if !material_known(job, e.material) {
            add("material_unknown", f64::from(e.material), f64::INFINITY);
        }
        if e.priority > 1 {
            add("priority_range", f64::from(e.priority), f64::INFINITY);
        }
    }
    out
}

/// The rules the building `part` breaks as a whole.
fn broken_part(part: &RoofPart) -> Vec<Broken> {
    let mut out = Vec::new();
    let mut add = |code, edge, by| {
        out.push(Broken {
            code,
            edge,
            by,
            value: by,
        })
    };
    if part.edges.len() < 3 {
        add("too_few_edges", None, (3 - part.edges.len()) as f64);
    }
    let crossing = crate::model::crossing_walls(part);
    if let Some(&i) = crossing.first() {
        add("walls_cross", Some(i), crossing.len() as f64);
    }
    if let Some((edge, width)) = too_thin(part) {
        add("outline_too_thin", edge, -width);
    }
    if let Some(by) = part.height.filter(|h| *h > MAX_HEIGHT) {
        add("height_range", None, by);
    }
    out
}

fn broken_tower(tower: &Tower, odd_tier: bool) -> Vec<Broken> {
    let mut out = Vec::new();
    let mut add = |code, by| {
        out.push(Broken {
            code,
            edge: None,
            by,
            value: by,
        })
    };
    if tower.base_height > MAX_HEIGHT {
        add("height_range", tower.base_height);
    }
    if odd_tier {
        add("material_unknown", f64::INFINITY);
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

/// The first wall value that breaks a rule and that `after` introduces.
/// Each wall counts for itself: a value is the job's own where a wall that
/// was changed had the very same or a worse one, one for one, and where walls
/// were added (a wall split, a building copied) as many may have one that a
/// wall of the job has.
fn first_wall<T: PartialEq>(
    owner: ProblemItem,
    own: &[&Project],
    after: &Project,
    of: impl Fn(&Project) -> &[T],
    walls: impl Fn(&T) -> &[EdgeDef],
) -> Option<BuildRefusal> {
    let stays = |t: &T| own.iter().any(|s| of(s).contains(t));
    let changed = || (of(after).iter().enumerate()).filter(|(_, t)| !stays(t));
    let mut news: Vec<(usize, Broken)> = changed()
        .flat_map(|(i, t)| {
            broken_walls(after, walls(t))
                .into_iter()
                .map(move |b| (i, b))
        })
        .collect();
    if news.is_empty() {
        return None;
    }
    let same = |a: &Broken, b: &Broken| {
        a.code == b.code && (a.value == b.value || (a.value.is_nan() && b.value.is_nan()))
    };
    // What the changed ones had: what two states share is one.
    let mut old: Vec<Broken> = Vec::new();
    let mut anywhere: Vec<Broken> = Vec::new();
    let mut gone = 0;
    for s in own {
        let mut left = old.clone();
        let mut count = 0;
        for t in of(s) {
            let broken = broken_walls(s, walls(t));
            if !of(after).contains(t) {
                count += walls(t).len();
                for b in &broken {
                    match left.iter().position(|o| same(o, b)) {
                        Some(i) => drop(left.remove(i)),
                        None => old.push(b.clone()),
                    }
                }
            }
            anywhere.extend(broken);
        }
        gone = gone.max(count);
    }
    news.retain(|(_, b)| match old.iter().position(|o| same(o, b)) {
        Some(i) => {
            old.remove(i);
            false
        }
        None => true,
    });
    news.sort_by(|a, b| b.1.by.total_cmp(&a.1.by));
    old.sort_by(|a, b| b.by.total_cmp(&a.by));
    let added = (changed().map(|(_, t)| walls(t).len()).sum::<usize>()).saturating_sub(gone);
    let mut copied: Vec<&'static str> = Vec::new();
    for (index, b) in news {
        let worse = (old.iter())
            .position(|o| o.code == b.code && b.by.is_finite() && b.by <= o.by + ROUNDING);
        if let Some(i) = worse {
            old.remove(i);
            continue;
        }
        let copies = copied.iter().filter(|c| **c == b.code).count();
        if copies < added && anywhere.iter().any(|o| same(o, &b)) {
            copied.push(b.code);
            continue;
        }
        return Some(BuildRefusal {
            owner,
            index,
            edge: b.edge,
            code: b.code,
        });
    }
    None
}

/// The first wall or tower whose material `after` no longer names, though
/// nothing of it changed: the job's list of names was cut.
fn unnamed(states: &[&Project], after: &Project) -> Option<BuildRefusal> {
    if states
        .iter()
        .all(|s| s.material_names == after.material_names)
    {
        return None;
    }
    let lost = |m: u8| !material_known(after, m) && states.iter().all(|s| material_known(s, m));
    let refusal = |owner, index, edge| BuildRefusal {
        owner,
        index,
        edge,
        code: "material_unknown",
    };
    let wall = |walls: &[EdgeDef]| walls.iter().position(|e| lost(e.material));
    let part = (after.parts.iter().enumerate())
        .find_map(|(i, p)| Some(refusal(ProblemItem::Part, i, Some(wall(&p.edges)?))));
    let dormer = || {
        (after.dormers.iter().enumerate())
            .find_map(|(i, d)| Some(refusal(ProblemItem::Dormer, i, Some(wall(&d.edges)?))))
    };
    let tower = || {
        (after.towers.iter())
            .position(|t| t.tiers.iter().any(|t| lost(t.material)))
            .map(|i| refusal(ProblemItem::Tower, i, None))
    };
    part.or_else(dormer).or_else(tower)
}

/// The first building of `after` that lies turned over against each of
/// `states` ([`turned::through`]).
fn turned_over(
    states: &[&Project],
    restored: Option<&Project>,
    after: &Project,
) -> Option<BuildRefusal> {
    if states.is_empty() {
        return None;
    }
    let own = |p: &RoofPart| {
        states
            .iter()
            .copied()
            .chain(restored)
            .any(|s| s.parts.contains(p))
    };
    (after.parts.iter().enumerate())
        .filter(|(_, part)| !own(part))
        .find_map(|(index, part)| {
            let mut edge = None;
            for s in states {
                let was = turned::before(s, after, index)?;
                edge = edge.or(Some(turned::through(was, part, false)?));
            }
            Some(past(index, edge?))
        })
}

fn past(index: usize, edge: Option<usize>) -> BuildRefusal {
    BuildRefusal {
        owner: ProblemItem::Part,
        index,
        edge,
        code: "wall_past_opposite",
    }
}

/// The building `index` as a shift of a wall or a list of wall operations
/// leaves it, against `stages`: what it was before each run of shifted walls. The end alone does not tell
/// a corner deleted and a wall pushed through what is left from a new
/// outline.
pub fn check_stages(stages: &[RoofPart], index: usize, part: &RoofPart) -> Result<(), String> {
    match stages.iter().find_map(|s| turned::through(s, part, true)) {
        Some(edge) => Err(past(index, edge).text()),
        None => Ok(()),
    }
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
    let parts = all(&own, |s| &s.parts);
    let towers = all::<Tower>(&own, |s| &s.towers);
    // A tier of a number no list has, but one the job had already.
    let had = |m: u8| {
        own.iter().any(|s| {
            !material_known(s, m)
                && (s.towers.iter().flat_map(|t| &t.tiers)).any(|t| t.material == m)
        })
    };
    // Undo gives back what it was, the names too.
    let undone = restored
        .is_some_and(|r| !(r.parts.is_empty() && r.dormers.is_empty() && r.towers.is_empty()));
    let odd = |t: &Tower| t.tiers.iter().any(|t| !material_known(after, t.material));
    let odd_new = |t: &Tower| {
        (t.tiers.iter()).any(|t| !material_known(after, t.material) && !had(t.material))
    };
    first_of(
        ProblemItem::Part,
        &parts,
        &after.parts,
        broken_part,
        broken_part,
    )
    .or_else(|| first_wall(ProblemItem::Part, &own, after, |s| &s.parts, |p| &p.edges))
    .or_else(|| {
        first_wall::<Dormer>(
            ProblemItem::Dormer,
            &own,
            after,
            |s| &s.dormers,
            |d| &d.edges,
        )
    })
    .or_else(|| {
        first_of(
            ProblemItem::Tower,
            &towers,
            &after.towers,
            |t| broken_tower(t, odd(t)),
            |t| broken_tower(t, odd_new(t)),
        )
    })
    .or_else(|| unnamed(states, after).filter(|_| !states.is_empty() && !undone))
    .or_else(|| turned_over(states, restored, after))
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
pub(super) fn new_problems(known: &[&Project], after: &Project) -> Vec<Problem> {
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
                ProblemItem::ManualLine => same(&after.manual_lines, i, &k.manual_lines, j),
                ProblemItem::ManualFace => same(&after.manual_faces, i, &k.manual_faces, j),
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
