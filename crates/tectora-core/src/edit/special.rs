//! The edit rule of `INP-007` for flat roofs and towers: no write introduces
//! a tower whose roof reaches far beyond its shaft, or a dormer on a flat roof.
//! One check for every write path, beside `wallrules` and `overlap`, asked by
//! `edit::check_written`; `edit::towers::set_tower` asks [`tower_faults`] for
//! the tower dialog and the tool.
//!
//! Only what the write introduces is refused: a tower that stands as it
//! stood is not looked at, one the write changes may be as odd as it was, or
//! as another the write changes or deletes, one for one; a tower's copy is
//! as odd as the tower. A tier on the point of the one under it is stored and told
//! (`check::WarningKind::TowerTierOnPoint`). Pure: no roof is calculated.

use super::buildable::{all, unchanged};
use super::dormers::parse_dormer;
use super::values::same_dormer;
use crate::model::{Dormer, ProblemItem, Project};
use crate::tower::{MAX_REACH, Tower};

/// By how much rounding to millimetres may change a tower's reach, m.
const ROUNDING: f64 = 2e-3;

/// The rule codes of this module with their English texts.
pub const SPECIAL_RULES: [(&str, &str); 3] = [
    (
        "tower_tier_size",
        "a tier reaches at most 20 m out from the shaft; check m against cm or mm",
    ),
    (
        "flat_roof_dormer",
        "a flat roof has no dormers, the calculation leaves them out; make the roof pitched first (set_roof_options)",
    ),
    (
        "below_ground",
        "the change would put it below the ground; move or delete it first",
    ),
];

/// Whether `code` is one of [`SPECIAL_RULES`].
pub fn is_special_code(code: &str) -> bool {
    SPECIAL_RULES.iter().any(|(c, _)| *c == code)
}

fn text_of(code: &str) -> &'static str {
    (SPECIAL_RULES.iter().find(|(c, _)| *c == code)).map_or("", |(_, t)| t)
}

/// What a write would introduce.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct SpecialRefusal {
    /// `tower` or `dormer`.
    pub owner: ProblemItem,
    /// Index of it.
    pub index: usize,
    pub code: &'static str,
}

impl SpecialRefusal {
    /// `tower_tier_size: tower 0: a tier reaches at most 20 m …`.
    pub fn text(&self) -> String {
        let owner = match self.owner {
            ProblemItem::Dormer => "dormer",
            _ => "tower",
        };
        format!(
            "{}: {owner} {}: {}",
            self.code,
            self.index,
            text_of(self.code)
        )
    }
}

/// The refusal of a new dormer of index `index` on a flat roof, for the tool
/// that asks before it solves the dormer.
pub fn dormer_on_flat_roof(index: usize) -> String {
    let refusal = SpecialRefusal {
        owner: ProblemItem::Dormer,
        index,
        code: "flat_roof_dormer",
    };
    refusal.text()
}

/// The rules of [`SPECIAL_RULES`] `tower` breaks, each with how bad it is
/// (more is worse).
fn broken(tower: &Tower) -> Vec<(&'static str, f64)> {
    let mut out = Vec::new();
    let reach = tower.reach();
    if reach > MAX_REACH + 1e-9 {
        out.push(("tower_tier_size", reach));
    }
    out
}

/// The first rule `tower` breaks that none of `had` broke as badly, with its
/// English text.
pub fn tower_faults(had: &[&Tower], tower: &Tower) -> Option<(&'static str, &'static str)> {
    if had.contains(&tower) {
        return None;
    }
    let worst = |code: &str| {
        (had.iter().flat_map(|t| broken(t)))
            .filter(|(c, _)| *c == code)
            .map(|(_, by)| by)
            .fold(0.0, f64::max)
    };
    (broken(tower).into_iter())
        .find(|(code, by)| {
            let was = worst(code);
            was == 0.0 || *by > was + ROUNDING
        })
        .map(|(code, _)| (code, text_of(code)))
}

/// The first rule of this module `after` breaks and none of `states` did:
/// the job before the write and, for a revert, the version it goes back to.
/// `restored` holds the towers and dormers Undo or Redo put back: they are
/// the job's own too.
pub fn first_new(
    states: &[&Project],
    restored: Option<&Project>,
    after: &Project,
) -> Option<SpecialRefusal> {
    let own: Vec<&Project> = states.iter().copied().chain(restored).collect();
    let tower = tower_too_wide(&all(&own, |s| &s.towers), &after.towers);
    tower.or_else(|| dormer_on_flat(states, restored, after))
}

/// The first of `after` that breaks a rule and none of `had` excuses: each
/// one that was changed or deleted excuses one, no worse than it was, and
/// each its copies.
fn tower_too_wide(had: &[&Tower], after: &[Tower]) -> Option<SpecialRefusal> {
    let (same, left) = unchanged(had, after);
    let mut free: Vec<&Tower> = (had.iter().zip(left))
        .filter(|(h, left)| *left && !broken(h).is_empty())
        .map(|(h, _)| *h)
        .collect();
    let copy = |h: &Tower, t: &Tower| {
        h.tiers == t.tiers && (h.shape, h.width, h.depth) == (t.shape, t.width, t.depth)
    };
    let mut odd: Vec<(usize, &Tower)> = (after.iter().enumerate())
        .filter(|(i, t)| !same[*i] && !broken(t).is_empty())
        .collect();
    // One that was moved is excused by itself, and then by no other.
    odd.retain(|(_, t)| {
        if let Some(i) = free.iter().position(|h| copy(h, t)) {
            free.remove(i);
        }
        !had.iter().any(|h| copy(h, t))
    });
    // The widest first, each excused by the widest left.
    odd.sort_by(|a, b| b.1.reach().total_cmp(&a.1.reach()));
    free.sort_by(|a, b| b.reach().total_cmp(&a.reach()));
    let mut free = free.into_iter();
    odd.into_iter().find_map(|(index, t)| {
        let excuse = free.next();
        tower_faults(excuse.as_slice(), t).map(|(code, _)| SpecialRefusal {
            owner: ProblemItem::Tower,
            index,
            code,
        })
    })
}

/// The first dormer of `after` that a write puts on a roof that was flat and
/// is. A dormer the job had may be moved and edited there, a job with dormers
/// may be made flat, and a building may be copied with its own.
fn dormer_on_flat(
    states: &[&Project],
    restored: Option<&Project>,
    after: &Project,
) -> Option<SpecialRefusal> {
    if !after.flat_roof || states.is_empty() || !states.iter().all(|s| s.flat_roof) {
        return None;
    }
    let most = |n: fn(&Project) -> usize| states.iter().map(|s| n(s)).max().unwrap_or(0);
    if after.dormers.len() <= most(|s| s.dormers.len()) {
        return None;
    }
    let copied = after.parts.len() > most(|s| s.parts.len());
    let had: Vec<&Dormer> = (states.iter().copied().chain(restored))
        .flat_map(|s| &s.dormers)
        .collect();
    // A building is copied with its own dormers, not with another one.
    let of_a_copy = |d: &Dormer| {
        let d = parse_dormer(d);
        copied && had.iter().any(|h| same_dormer(&parse_dormer(h), &d))
    };
    let index = (after.dormers.iter()).position(|d| !had.contains(&d) && !of_a_copy(d))?;
    Some(SpecialRefusal {
        owner: ProblemItem::Dormer,
        index,
        code: "flat_roof_dormer",
    })
}
