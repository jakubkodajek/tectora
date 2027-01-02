//! The edit rule of `INP-007`: no write introduces a wall value or an
//! outline that cannot be a roof. One check for every write path, beside
//! `wallrules` and `overlap`, asked by `edit::check_written`; the editor asks
//! before an edit (`commands::check_wall_rules`).
//!
//! Only what the write introduces is refused. A building, dormer or tower
//! that stands as it stood is not looked at; one the write changes may break
//! a rule no worse than the one it was. No roof is calculated.

use super::turned;
use crate::check::coincide::{WIDTH_NOISE, too_thin};
use crate::model::{
    DACAD_MATERIALS, Dormer, EdgeDef, MAX_HEIGHT, MAX_WALL_OVERHANG, Problem, ProblemItem, Project,
    RoofPart, zero_length_walls,
};
use crate::tower::Tower;
use std::cmp::Reverse;

/// By how much the rounding of moved corners to millimetres may change a
/// width of `too_thin`, m.
const ROUNDING: f64 = 2e-3;

/// The rule codes of this module with their English texts.
pub const BUILD_RULES: [(&str, &str); 12] = [
    (
        "outline_too_thin",
        "the building, or a piece or gap of it, would be narrower than 5 cm between two walls; move or delete a corner",
    ),
    (
        "walls_touch",
        "a corner lies on another wall of the building, or a courtyard touches the outline, and such an outline has no roof; move the corner off by at least 1 cm or join the shapes",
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
        "break_range",
        "a pitch break height is at most 1000 m; check m against cm or mm",
    ),
    (
        "half_hip_range",
        "a half-hip height is at most 1000 m; check m against cm or mm",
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
    (
        "direction_change",
        "a wall without length that says a direction can no longer be added to a building; draw the step as walls with a length",
    ),
    (
        "zero_length_wall",
        "the wall is shorter than 1 cm, two corners almost on one point; delete one of the two corners or move them apart",
    ),
];

/// Problems of a building ([`Project::problems`]) a write may not introduce.
/// The wall rules' own codes are `wallrules`'; a wall without length is
/// counted building by building ([`point_walls`]); walls on each other are
/// still taken and told after (`INP-007`).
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
    /// `part`, `dormer`, `tower`, `manual_line` or `manual_face`.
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
            ProblemItem::ManualLine => "hand-drawn line",
            ProblemItem::ManualFace => "hand-drawn face",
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
        for b in e.breaks.iter().filter(|b| b.height > MAX_HEIGHT) {
            add("break_range", b.height, b.height);
        }
        if let Some(h) = e.half_hip.as_ref().filter(|h| h.height > MAX_HEIGHT) {
            add("half_hip_range", h.height, h.height);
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
    if let Some((edge, width)) = too_thin(part, WIDTH_NOISE) {
        add("outline_too_thin", edge, -width);
    }
    if let Some(by) = part.height.filter(|h| *h > MAX_HEIGHT) {
        add("height_range", None, by);
    }
    out
}

/// Whether `part` is one of `own` moved, turned or mirrored whose corners were
/// rounded to millimetres there: too thin by no more than that, it is as
/// wide as it was.
fn turned_thin(part: &RoofPart, own: &[&RoofPart]) -> bool {
    too_thin(part, ROUNDING).is_none() && own.iter().any(|o| turned::congruent(o, part))
}

fn broken_tower(tower: &Tower) -> Vec<Broken> {
    let by = tower.base_height;
    let high = (by > MAX_HEIGHT).then_some(Broken {
        code: "height_range",
        edge: None,
        by,
        value: by,
    });
    high.into_iter().collect()
}

/// The first tower with a tier of a number that has no name, which none of
/// `states` held without one on that tower already: moved or copied with all
/// its tiers, or at its place in the list with as many tiers of the number.
/// The job's names may have been cut under a tower that stands as it stood.
fn unnamed_tier(states: &[&Project], restored: Option<&Project>, after: &Project) -> Option<usize> {
    let odd = |job: &Project, t: &Tower| -> Vec<u8> {
        let mut out: Vec<u8> = (t.tiers.iter().map(|t| t.material))
            .filter(|m| !material_known(job, *m))
            .collect();
        out.sort_unstable();
        out
    };
    after.towers.iter().enumerate().position(|(i, t)| {
        let now = odd(after, t);
        if now.is_empty() || restored.is_some_and(|r| r.towers.contains(t)) {
            return false;
        }
        let count = |of: &[u8], m: u8| of.iter().filter(|o| **o == m).count();
        !states.iter().any(|job| {
            let one = (job.towers.iter()).any(|b| b.tiers == t.tiers && odd(job, b) == now);
            let was = job.towers.get(i).map(|b| odd(job, b)).unwrap_or_default();
            one || now.iter().all(|&m| count(&now, m) <= count(&was, m))
        })
    })
}

/// The first hand-drawn line or face of a number that has no name
/// (`PROD-008`), unless one of `states` held it so already: that very item,
/// or as many items of the number.
fn unnamed_by_hand(
    states: &[&Project],
    restored: Option<&Project>,
    after: &Project,
) -> Option<BuildRefusal> {
    fn first<T: PartialEq>(
        states: &[&Project],
        restored: Option<&Project>,
        after: &Project,
        of: impl Fn(&Project) -> &[T],
        material: impl Fn(&T) -> u8,
    ) -> Option<usize> {
        let count = |job: &Project, m: u8| of(job).iter().filter(|x| material(x) == m).count();
        of(after).iter().position(|x| {
            let m = material(x);
            !material_known(after, m)
                && !restored.is_some_and(|r| of(r).contains(x))
                && !states.iter().any(|job| {
                    !material_known(job, m)
                        && (of(job).contains(x) || count(after, m) <= count(job, m))
                })
        })
    }
    let refusal = |owner| {
        move |index| BuildRefusal {
            owner,
            index,
            edge: None,
            code: "material_unknown",
        }
    };
    first(states, restored, after, |p| &p.manual_lines, |l| l.material)
        .map(refusal(ProblemItem::ManualLine))
        .or_else(|| {
            first(states, restored, after, |p| &p.manual_faces, |f| f.material)
                .map(refusal(ProblemItem::ManualFace))
        })
}

/// Which of `after` stand as one of `had` stood, one for one, and which of
/// `had` are left.
pub(super) fn unchanged<T: PartialEq>(had: &[&T], after: &[T]) -> (Vec<bool>, Vec<bool>) {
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

/// Whether `new` is `old` copied: moved, turned or mirrored, its height
/// changed or a corner of it dragged since. Wall by wall round the building,
/// from any corner and either way, every bad value is that of its wall in
/// `old`; a building typed anew with a value of the job is none.
fn copied(new: &[EdgeDef], bad: &[Broken], old: &[EdgeDef], was: &[Broken]) -> bool {
    let n = new.len();
    if n != old.len() {
        return false;
    }
    crate::work::tick(2 * n * n);
    let length = |walls: &[EdgeDef], i: usize| walls[i].start.distance(walls[(i + 1) % n].start);
    let alike = |i: usize, k: usize| {
        let (a, b) = (&new[i], &old[k]);
        (a.pitch_deg, a.overhang, a.material) == (b.pitch_deg, b.overhang, b.material)
            && (length(new, i) - length(old, k)).abs() <= ROUNDING
    };
    // A dragged corner changes two walls.
    let least = n.saturating_sub(2).max(n.div_ceil(2));
    (0..n).any(|first| {
        [false, true].into_iter().any(|back| {
            let of = |i: usize| {
                if back {
                    (first + n - i) % n
                } else {
                    (first + i) % n
                }
            };
            let own =
                |b: &Broken| (was.iter()).any(|o| same_value(o, b) && o.edge == b.edge.map(of));
            bad.iter().all(own) && (0..n).filter(|&i| alike(i, of(i))).count() >= least
        })
    })
}

fn same_value(a: &Broken, b: &Broken) -> bool {
    a.code == b.code && (a.value == b.value || (a.value.is_nan() && b.value.is_nan()))
}

/// The first wall value that breaks a rule and that `after` introduces, of
/// the rule `only` where one is given: with it a building stands as it stood
/// only where the values that break the rule broke it in that state too (a
/// number has its name from the job, not from its wall).
/// Each wall counts for itself: a value is the job's own where a wall that
/// was changed had the very same or a worse one, one for one: a wall of its
/// own building before one of another. It goes along
/// with its wall: to the pieces of one that was split, which follow each
/// other round the building, and with a building that was copied
/// ([`copied`]). A new building or wall has no value of the job for a reason.
fn first_wall<T: PartialEq>(
    owner: ProblemItem,
    own: &[&Project],
    after: &Project,
    only: Option<&str>,
    of: impl Fn(&Project) -> &[T],
    walls: impl Fn(&T) -> &[EdgeDef],
) -> Option<BuildRefusal> {
    let refusal = |index, b: &Broken| BuildRefusal {
        owner,
        index,
        edge: b.edge,
        code: b.code,
    };
    let broken = |job: &Project, t: &T| -> Vec<Broken> {
        let mut out = broken_walls(job, walls(t));
        out.retain(|b| only.is_none_or(|c| c == b.code));
        out
    };
    let as_bad = |s: &Project, t: &T| {
        let was = broken(s, t);
        (broken(after, t).iter()).all(|b| was.iter().any(|o| o.edge == b.edge && same_value(o, b)))
    };
    let stays = |t: &T| (own.iter()).any(|s| of(s).contains(t) && (only.is_none() || as_bad(s, t)));
    // Every tool adds at the end of the list.
    let had = own.iter().map(|s| of(s).len()).max().unwrap_or(0);
    let mut news: Vec<(usize, Broken)> = Vec::new();
    let mut count = 0;
    for (i, t) in (of(after).iter().enumerate()).filter(|(_, t)| !stays(t)) {
        let bad = broken(after, t);
        if i < had {
            count += walls(t).len();
            news.extend(bad.into_iter().map(|b| (i, b)));
        } else if let Some(b) = bad.first() {
            let source = |s: &Project, o: &T| copied(walls(t), &bad, walls(o), &broken(s, o));
            if !own.iter().any(|s| of(s).iter().any(|o| source(s, o))) {
                return Some(refusal(i, b));
            }
        }
    }
    if news.is_empty() {
        return None;
    }
    // What the changed ones had, each with its state and building: what two
    // states share is one.
    type Origin = (usize, usize);
    let mut old: Vec<(Origin, Broken)> = Vec::new();
    let mut gone = 0;
    let mut changed: Vec<(Origin, &T)> = Vec::new();
    for (k, s) in own.iter().enumerate() {
        let mut left = old.clone();
        let mut count = 0;
        let gone_of =
            (of(s).iter().enumerate()).filter(|(_, t)| !(of(after).contains(t) && stays(t)));
        for (i, t) in gone_of {
            count += walls(t).len();
            changed.push(((k, i), t));
            for b in broken(s, t) {
                match left.iter().position(|(_, o)| same_value(o, &b)) {
                    Some(i) => drop(left.remove(i)),
                    None => old.push(((k, i), b)),
                }
            }
        }
        gone = gone.max(count);
    }
    // The buildings each changed one was: of every state the one it shares
    // the most walls with, else the one at its place.
    let origins = |k: usize| -> Vec<Origin> {
        let now = walls(&of(after)[k]);
        (0..own.len())
            .filter_map(|s| {
                (changed.iter().filter(|((state, _), _)| *state == s))
                    .map(|(at, t)| {
                        crate::work::tick(now.len() * walls(t).len());
                        let shared = now.iter().filter(|e| walls(t).contains(e)).count();
                        (*at, shared)
                    })
                    .max_by_key(|((_, i), shared)| (*shared, *i == k))
                    .map(|(at, _)| at)
            })
            .collect()
    };
    let mut was: std::collections::BTreeMap<usize, Vec<Origin>> = Default::default();
    for (k, _) in &news {
        was.entry(*k).or_insert_with(|| origins(*k));
    }
    // The walls whose value is the job's own.
    let mut kept: Vec<(usize, Broken)> = Vec::new();
    for own_building in [true, false] {
        news.retain(|(k, b)| {
            let from = was.get(k).filter(|_| own_building);
            let same = |(at, o): &(Origin, Broken)| {
                from.is_none_or(|from| from.contains(at)) && same_value(o, b)
            };
            match old.iter().position(same) {
                Some(i) => {
                    old.remove(i);
                    kept.push((*k, b.clone()));
                    false
                }
                None => true,
            }
        });
    }
    news.sort_by(|a, b| b.1.by.total_cmp(&a.1.by));
    old.sort_by(|a, b| b.1.by.total_cmp(&a.1.by));
    news.retain(|(_, b)| {
        let worse = (old.iter())
            .position(|(_, o)| o.code == b.code && b.by.is_finite() && b.by <= o.by + ROUNDING);
        worse.map(|i| old.remove(i)).is_none()
    });
    // The pieces of a split wall: next to one that has the value, or next to
    // such a piece.
    let mut added = count.saturating_sub(gone);
    while added > 0 {
        let beside = |(k, b): &(usize, Broken)| {
            let n = walls(&of(after)[*k]).len();
            kept.iter().any(|(j, o)| {
                j == k
                    && same_value(o, b)
                    && (b.edge.zip(o.edge))
                        .is_some_and(|(x, y)| (x + 1) % n == y || (y + 1) % n == x)
            })
        };
        let Some(i) = news.iter().position(beside) else {
            break;
        };
        // One wall split takes all its bad values along.
        let (k, edge) = (news[i].0, news[i].1.edge);
        let (piece, rest): (Vec<_>, Vec<_>) =
            (news.into_iter()).partition(|n| n.0 == k && n.1.edge == edge && beside(n));
        news = rest;
        kept.extend(piece);
        added -= 1;
    }
    news.first().map(|(k, b)| refusal(*k, b))
}

/// The first wall whose material `after` no longer names, though its building
/// or dormer stands as in `before`: the job's list of names was cut.
fn unnamed(before: &Project, after: &Project) -> Option<BuildRefusal> {
    if before.material_names == after.material_names {
        return None;
    }
    let lost = |walls: &[EdgeDef]| {
        (walls.iter())
            .position(|e| !material_known(after, e.material) && material_known(before, e.material))
    };
    let refusal = |owner, index, edge| BuildRefusal {
        owner,
        index,
        edge: Some(edge),
        code: "material_unknown",
    };
    let part = (after.parts.iter().enumerate())
        .filter(|(_, p)| before.parts.contains(p))
        .find_map(|(i, p)| Some(refusal(ProblemItem::Part, i, lost(&p.edges)?)));
    part.or_else(|| {
        (after.dormers.iter().enumerate())
            .filter(|(_, d)| before.dormers.contains(d))
            .find_map(|(i, d)| Some(refusal(ProblemItem::Dormer, i, lost(&d.edges)?)))
    })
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

/// Whether `now` is `was` with corners deleted and none moved or added. The
/// wall that closes the gap may run through a corner that stays, as across
/// the notch of an L: a step on the way that the user goes on from, told by
/// the calculation.
fn corners_deleted(was: &RoofPart, now: &RoofPart) -> bool {
    let (a, b) = (&was.edges, &now.edges);
    let n = a.len();
    b.len() < n
        && (0..n).any(|from| {
            let mut old = (0..n).map(|i| a[(from + i) % n].start);
            b.iter().all(|e| old.any(|c| c == e.start))
        })
}

/// The first building of `after` whose walls touch where the calculation has
/// no roof for it, by its own test ([`crate::calc::touching`]), and that no
/// building of `own` which the write changed or deleted excuses, one for one:
/// one that had no roof itself, or one that only lost corners.
fn touching(own: &[&Project], after: &Project) -> Option<BuildRefusal> {
    let (same, _) = unchanged(&all(own, |s| &s.parts), &after.parts);
    if same.iter().all(|s| *s) {
        return None;
    }
    let news: Vec<(usize, usize)> = (crate::calc::touching(after).into_iter())
        .filter(|(k, _)| !same[*k])
        .collect();
    if news.is_empty() {
        return None;
    }
    // What `s` leaves refused. One that crossed itself had no roof either and
    // is on its way to one.
    let refused = |s: &&Project| {
        let touch = crate::calc::touching(s);
        let mut had: Vec<(bool, &RoofPart)> = (s.parts.iter().enumerate())
            .filter(|(_, p)| !after.parts.contains(p))
            .map(|(k, p)| {
                let bad = touch.iter().any(|t| t.0 == k);
                (bad || !crate::model::crossing_walls(p).is_empty(), p)
            })
            .collect();
        let mut left = news.clone();
        left.retain(|(k, _)| {
            let from = |(_, p): &(bool, &RoofPart)| corners_deleted(p, &after.parts[*k]);
            let at = had.iter().position(from);
            at.map(|i| had.remove(i)).is_none()
        });
        let excused = had.iter().filter(|(bad, _)| *bad).count();
        left.get(excused).copied()
    };
    // Two states of one building are one excuse: one state has to do.
    let left: Vec<(usize, usize)> = own.iter().map(refused).collect::<Option<_>>()?;
    let (index, edge) = left.first().copied().unwrap_or(news[0]);
    Some(BuildRefusal {
        owner: ProblemItem::Part,
        index,
        edge: Some(edge),
        code: "walls_touch",
    })
}

/// The walls of a building that a write may not bring in.
type Walls = fn(&RoofPart) -> Vec<usize>;

/// The walls of `part` that say a direction: a stored direction change, or a
/// wall with a length that says one.
fn directions(part: &RoofPart) -> Vec<usize> {
    (0..part.edges.len())
        .filter(|&i| part.edges[i].direction_rad.is_some())
        .collect()
}

/// How much building `b` looks like `a`, the best first in this order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Likeness {
    /// It has more than half of its corners from it.
    stands: bool,
    /// It is `a` moved, turned or mirrored.
    congruent: bool,
    /// The corners they share.
    shared: usize,
}

impl Likeness {
    fn of(a: &RoofPart, b: &RoofPart) -> Likeness {
        let (a_walls, b_walls) = (&a.edges, &b.edges);
        crate::work::tick((a_walls.len() + b_walls.len()) * b_walls.len());
        // Two walls that start at one point are one corner.
        let corners = (b_walls.iter().enumerate())
            .filter(|(i, e)| b_walls[..*i].iter().all(|o| o.start != e.start));
        let (mut all, mut shared) = (0, 0);
        for (_, e) in corners {
            all += 1;
            shared += usize::from(a_walls.iter().any(|o| o.start == e.start));
        }
        Likeness {
            stands: 2 * shared > all,
            congruent: turned::congruent(a, b),
            shared,
        }
    }

    fn any(self) -> bool {
        self.congruent || self.shared > 0
    }
}

/// The building of `state` each building of `after` was, one for one: the very
/// same, else the best by [`Likeness`], else one that is left, its own place
/// first. A deleted building moves those after it up and a tool adds at the
/// end, so one from further up the list is taken last: only Undo puts a
/// building in between. Buildings have no name of their own, so what looks alike goes to the
/// one it leaves with no more of `walls` than it had. None for a new
/// building.
fn origins<'a>(state: &'a Project, after: &Project, walls: Walls) -> Vec<Option<&'a RoofPart>> {
    let (old, new) = (&state.parts, &after.parts);
    let had: Vec<usize> = old.iter().map(|p| walls(p).len()).collect();
    let has: Vec<usize> = new.iter().map(|p| walls(p).len()).collect();
    let mut from: Vec<Option<usize>> = vec![None; new.len()];
    // The building of `after` that takes each of `state`.
    let mut taken: Vec<Option<usize>> = vec![None; old.len()];
    for (i, p) in new.iter().enumerate() {
        from[i] = (0..old.len()).find(|&k| taken[k].is_none() && old[k] == *p);
        from[i].inspect(|&k| taken[k] = Some(i));
    }
    let fits = |k: usize, i: usize| (had[k] >= has[i], Reverse(had[k].abs_diff(has[i])));
    let mut pairs = Vec::new();
    for i in (0..new.len()).filter(|&i| from[i].is_none()) {
        for k in (0..old.len()).filter(|&k| taken[k].is_none()) {
            let like = Likeness::of(&old[k], &new[i]);
            if like.any() {
                let rank = (like.stands, k >= i, like, fits(k, i), k == i);
                pairs.push((rank, k, i));
            }
        }
    }
    pairs.sort_by_key(|p| Reverse(p.0));
    let mut likes: Vec<Option<Likeness>> = vec![None; new.len()];
    for ((_, _, like, ..), k, i) in pairs {
        if from[i].is_none() && taken[k].is_none() {
            (from[i], taken[k], likes[i]) = (Some(k), Some(i), Some(like));
        }
    }
    for i in (0..new.len()).filter(|&i| likes[i].is_none()) {
        if from[i].is_none() {
            from[i] = (i..old.len())
                .filter(|&k| taken[k].is_none())
                .max_by_key(|&k| (fits(k, i).0, k == i, Reverse(k)));
            from[i].inspect(|&k| taken[k] = Some(i));
        }
    }
    // One with more than its origin may have been another: one that is left, or
    // that went to a building by its looks alone or to one further down the
    // list, which was added. One that stands where it stood was another only
    // if that is the same moved, its `walls` at the same corners: two houses
    // of one size may have changed places.
    for i in 0..new.len() {
        let back = from[i];
        let own = back.map_or(0, |k| had[k]);
        if has[i] <= own {
            continue;
        }
        let stands = likes[i].is_some_and(|l| l.stands);
        let moved = |k: usize, i: usize| {
            turned::congruent(&old[k], &new[i]) && walls(&old[k]) == walls(&new[i])
        };
        let other = (i..old.len()).filter(|&k| had[k] >= has[i]).find(|&k| {
            (!stands || moved(k, i))
                && taken[k].is_none_or(|j| {
                    has[j] <= own
                        && (k < j
                            || old[k] != new[j] && likes[j].is_none_or(|l| l.shared == 0)
                            || moved(k, i) && back.is_some_and(|b| moved(b, j)))
                })
        });
        let Some(k) = other else { continue };
        if let Some(j) = taken[k] {
            from[j] = back;
        }
        if let Some(b) = back {
            taken[b] = taken[k];
        }
        (from[i], taken[k]) = (Some(k), Some(i));
        likes[i] = None;
    }
    from.into_iter().map(|k| k.map(|k| &old[k])).collect()
}

/// Which of `over`, buildings of `after` with walls they did not have, are
/// not what Undo put back, as it was or edited since. The states of one
/// building the editor stepped through excuse one building together, so a
/// copy beside it stays refused. `had`: whether building `i` of `after` was the
/// given one before the write; it uses that state up, however it was edited.
fn not_restored(
    over: Vec<usize>,
    back: &Project,
    after: &Project,
    walls: Walls,
    had: impl Fn(usize, &RoofPart) -> bool,
) -> Vec<usize> {
    let mut buildings: Vec<Vec<&RoofPart>> = Vec::new();
    for p in &back.parts {
        let same = |states: &&mut Vec<&RoofPart>| {
            let half = |q: &&RoofPart| {
                2 * Likeness::of(q, p).shared >= p.edges.len().max(q.edges.len()).max(1)
            };
            states.iter().any(half)
        };
        match buildings.iter_mut().find(same) {
            Some(states) => states.push(p),
            None => buildings.push(vec![p]),
        }
    }
    // Every building with such walls, also one the job had: the state of a
    // building that is there is used up by it.
    let mut pairs = Vec::new();
    for i in (0..after.parts.len()).filter(|&i| !walls(&after.parts[i]).is_empty()) {
        let now = &after.parts[i];
        for (b, states) in buildings.iter().enumerate() {
            let best = (states.iter())
                .filter(|q| walls(q).len() >= walls(now).len())
                .map(|q| (**q == *now, had(i, q), Likeness::of(q, now)))
                .filter(|(_, own, like)| *own || like.any())
                .max();
            pairs.extend(best.map(|how| (how, b, i)));
        }
    }
    pairs.sort_by_key(|p| Reverse(p.0));
    let mut used = vec![false; buildings.len()];
    let mut found = vec![false; after.parts.len()];
    for (_, b, i) in pairs {
        if !used[b] && !found[i] {
            (used[b], found[i]) = (true, true);
        }
    }
    over.into_iter().filter(|&i| !found[i]).collect()
}

/// The first building of `after` with more `walls` than it had in any of
/// `states`; a new one may have none. One that Undo put back may keep its own.
fn more_of(
    states: &[&Project],
    restored: Option<&Project>,
    after: &Project,
    walls: Walls,
    code: &'static str,
) -> Option<BuildRefusal> {
    if after.parts.iter().all(|p| walls(p).is_empty()) {
        return None;
    }
    let was: Vec<Vec<Option<&RoofPart>>> =
        (states.iter().map(|s| origins(s, after, walls))).collect();
    let had = |i: usize| was.iter().filter_map(move |w| w[i]);
    let most = |i: usize| had(i).map(|p| walls(p).len()).max().unwrap_or(0);
    let mut over: Vec<usize> = (0..after.parts.len())
        .filter(|&i| walls(&after.parts[i]).len() > most(i))
        .collect();
    if let Some(back) = restored.filter(|_| !over.is_empty()) {
        let was = |i: usize, q: &RoofPart| had(i).any(|p| p == q);
        over = not_restored(over, back, after, walls, was);
    }
    let index = *over.first()?;
    let part = &after.parts[index];
    // The first that was not there, else the first.
    let known = |i: &usize| {
        let e = &part.edges[*i];
        had(index).any(|p| {
            (walls(p).iter().map(|&k| &p.edges[k]))
                .any(|o| (o.start, o.direction_rad) == (e.start, e.direction_rad))
        })
    };
    let all = walls(part);
    Some(BuildRefusal {
        owner: ProblemItem::Part,
        index,
        edge: (all.iter().find(|i| !known(i))).or(all.first()).copied(),
        code,
    })
}

/// The first building of `after` with one more wall that says a direction
/// (`MODEL-021`, owner decision 2026-12-29).
fn direction_added(
    states: &[&Project],
    restored: Option<&Project>,
    after: &Project,
) -> Option<BuildRefusal> {
    more_of(states, restored, after, directions, "direction_change")
}

/// The first building of `after` with one more wall without length, one that
/// says a direction or one the calculation leaves the building out for
/// ([`zero_length_walls`]).
fn point_walls(
    states: &[&Project],
    restored: Option<&Project>,
    after: &Project,
) -> Option<BuildRefusal> {
    direction_added(states, restored, after).or_else(|| {
        more_of(
            states,
            restored,
            after,
            zero_length_walls,
            "zero_length_wall",
        )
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

/// The items `of` of all `states`: what two states share is one.
pub(super) fn all<'a, T: PartialEq>(
    states: &[&'a Project],
    of: impl Fn(&'a Project) -> &'a [T],
) -> Vec<&'a T> {
    let mut out: Vec<&T> = Vec::new();
    for s in states {
        let new: Vec<&T> = of(s).iter().filter(|t| !out.contains(t)).collect();
        out.extend(new);
    }
    out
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
    first_unbuildable_since(states, restored, &[], after)
}

/// [`first_unbuildable`] with `steps`, the states `restored` is made of, each
/// with its names of materials: a number is excused where one of them held it
/// without a name (`PROD-008`). Without them `restored` says no names.
pub(super) fn first_unbuildable_since(
    states: &[&Project],
    restored: Option<&Project>,
    steps: &[Project],
    after: &Project,
) -> Option<BuildRefusal> {
    // The names are judged below, against the states that had them.
    let put_back = restored.map(|r| Project {
        material_names: after.material_names.clone(),
        ..r.clone()
    });
    let own: Vec<&Project> = states.iter().copied().chain(&put_back).collect();
    let parts = all(&own, |s| &s.parts);
    let towers = all::<Tower>(&own, |s| &s.towers);
    let holds_numbers = |r: &&Project| {
        !(r.parts.is_empty() && r.dormers.is_empty() && r.towers.is_empty())
            || !(r.manual_lines.is_empty() && r.manual_faces.is_empty())
    };
    let nameless = restored.filter(|r| steps.is_empty() && holds_numbers(r));
    let named: Vec<&Project> = (states.iter().copied().chain(nameless))
        .chain(steps)
        .collect();
    let wall = |own: &[&Project], only| {
        first_wall(
            ProblemItem::Part,
            own,
            after,
            only,
            |s| &s.parts,
            |p| &p.edges,
        )
        .or_else(|| {
            first_wall::<Dormer>(
                ProblemItem::Dormer,
                own,
                after,
                only,
                |s| &s.dormers,
                |d| &d.edges,
            )
        })
    };
    // A revert or Undo may take a number's name away under a wall that stands:
    // only a state that held the number there without a name is a reason for it.
    let mixed = named.len() > 1;
    let before = states.first().copied();
    let tier = || {
        unnamed_tier(&named, nameless, after).map(|index| BuildRefusal {
            owner: ProblemItem::Tower,
            index,
            edge: None,
            code: "material_unknown",
        })
    };
    let broken_now = |part: &RoofPart| {
        let mut out = broken_part(part);
        out.retain(|b| b.code != "outline_too_thin" || !turned_thin(part, &parts));
        out
    };
    first_of(
        ProblemItem::Part,
        &parts,
        &after.parts,
        broken_part,
        broken_now,
    )
    .or_else(|| wall(&own, None))
    .or_else(|| {
        mixed
            .then(|| wall(&named, Some("material_unknown")))
            .flatten()
    })
    .or_else(|| {
        first_of(
            ProblemItem::Tower,
            &towers,
            &after.towers,
            broken_tower,
            broken_tower,
        )
    })
    .or_else(tier)
    .or_else(|| unnamed_by_hand(&named, nameless, after))
    .or_else(|| before.filter(|_| !mixed).and_then(|b| unnamed(b, after)))
    .or_else(|| touching(&own, after))
    .or_else(|| turned_over(states, restored, after))
    // Last: an outline that is no roof is named before the decision.
    .or_else(|| point_walls(states, restored, after))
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
/// place one thing do, before the check of every write: also walls on each
/// other, which that one does not refuse (`INP-007`). Indices in the message are from 0.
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit::transform::{PlanMap, transform_part};
    use crate::geom::Point2;

    /// A job of `w` x `d` m houses at `x`, stored with a direction change in
    /// the corner before the second wall where the last says so.
    fn job(houses: &[(f64, f64, f64, bool)]) -> Project {
        let mut p = Project::new("Job");
        for &(x, w, d, marked) in houses {
            let mut walls: Vec<EdgeDef> = [(x, 0.0), (x + w, 0.0), (x + w, d), (x, d)]
                .iter()
                .map(|&(x, y)| crate::edit::plain_edge(Point2::new(x, y), 35.0, 3.0, 0.5))
                .collect();
            if marked {
                let mut wall = walls[1].clone();
                wall.direction_rad = Some(std::f64::consts::FRAC_PI_4);
                walls.insert(1, wall);
            }
            p.parts.push(RoofPart::new("House", walls));
        }
        p
    }

    fn turn(p: &mut Project, part: usize, copies: u32) {
        let centre = Point2::new(200.0, 0.0);
        transform_part(p, part, PlanMap::Rotate { centre, deg: 65.0 }, copies);
    }

    /// The building of the first direction change `after` has too many.
    fn added(before: &Project, after: &Project) -> Option<usize> {
        direction_added(&[before], None, after).map(|r| r.index)
    }

    /// Several edits in one write (a merged save, a slow one): which building
    /// is which is told by its corners and shape, one for one.
    #[test]
    fn a_direction_change_is_counted_with_its_own_building() {
        let house = (0.0, 10.0, 8.0, false);
        let marked = (30.0, 10.0, 8.0, true);
        // Edited and copied: the original has the right to it, the copy not.
        let was = job(&[marked]);
        let mut p = was.clone();
        p.parts[0].edges.iter_mut().for_each(|e| e.overhang = 0.8);
        turn(&mut p, 0, 1);
        assert_eq!(added(&was, &p), Some(1));
        // The one before it, of the same shape, deleted, and it turned.
        let was = job(&[house, marked]);
        let mut p = was.clone();
        p.parts.remove(0);
        turn(&mut p, 0, 0);
        assert_eq!(added(&was, &p), None);
        // The one after it deleted, and both others turned.
        let was = job(&[house, marked, (60.0, 6.0, 5.0, false)]);
        let mut p = was.clone();
        p.parts.remove(2);
        turn(&mut p, 0, 0);
        turn(&mut p, 1, 0);
        assert_eq!(added(&was, &p), None);
        // Drawn anew in another size and place, it stays the one at its place.
        let was = job(&[house, marked]);
        assert_eq!(added(&was, &job(&[house, (90.0, 7.0, 4.0, true)])), None);
        // Deleted, and another one added at the end of the list.
        let was = job(&[marked, house]);
        let p = job(&[house, (90.0, 7.0, 4.0, true)]);
        assert_eq!(added(&was, &p), Some(1));
        // Turned and a copy of the plain one put beside it.
        let mut p = was.clone();
        turn(&mut p, 0, 0);
        transform_part(&mut p, 1, PlanMap::Move { dx: 0.0, dy: 30.0 }, 1);
        assert_eq!(added(&was, &p), None);
    }

    /// The largest job the limits take is judged in a moment.
    #[test]
    fn many_direction_changes_are_counted_quickly() {
        let row = |x0: f64| -> Vec<_> {
            (0..crate::model::MAX_PARTS)
                .map(|i| (x0 + 30.0 * i as f64, 10.0, 8.0, true))
                .collect()
        };
        let (was, now) = (job(&row(0.0)), job(&row(3.0)));
        let (r, steps) = crate::work::bounded_by(crate::work::LIMIT, || added(&was, &now));
        assert_eq!(r, Ok(None));
        assert!(steps < crate::work::LIMIT / 100, "{steps}");
        // All past the end of the list, so all are new.
        let mut more = was.clone();
        more.parts.truncate(1);
        assert_eq!(added(&more, &was), Some(1));
    }
}
