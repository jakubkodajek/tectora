//! The edit rule of `INP-007` for flat roofs and towers: no write introduces
//! a tower whose roof reaches far beyond its shaft. One check for every write
//! path, beside `wallrules` and `buildable`, asked by `edit::check_written`;
//! `edit::towers::set_tower` asks [`tower_faults`] for the tower dialog and
//! the tool. A dormer on a flat roof and a tier on a point are refused by the
//! AI tools that make them ([`dormer_on_flat_roof`], [`tier_on_point`]); a job
//! written with one is stored, and the dormer counts as left out.
//!
//! Only what the write introduces is refused: a tower that stands as it
//! stood is not looked at, one the write changes may be as odd as a tower the
//! job had. Pure: no roof is calculated.

use crate::model::{ProblemItem, Project};
use crate::tower::{MAX_REACH, Tower};

/// By how much rounding to millimetres may change a tower's reach, m.
const ROUNDING: f64 = 2e-3;

/// The rule codes of this module with their English texts.
pub const SPECIAL_RULES: [(&str, &str); 4] = [
    (
        "tower_tier_size",
        "a tier reaches at most 20 m out from the shaft; check m against cm or mm",
    ),
    (
        "tower_tier_on_point",
        "a tier that ends in a point (top_width 0) is the last one; give it a width or delete the tiers above it",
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
/// `restored` holds the towers Undo or Redo put back: they are the job's own
/// too.
pub fn first_new(
    states: &[&Project],
    restored: Option<&Project>,
    after: &Project,
) -> Option<SpecialRefusal> {
    let own = || states.iter().copied().chain(restored);
    let towers: Vec<&Tower> = own().flat_map(|s| &s.towers).collect();
    after.towers.iter().enumerate().find_map(|(index, t)| {
        tower_faults(&towers, t).map(|(code, _)| SpecialRefusal {
            owner: ProblemItem::Tower,
            index,
            code,
        })
    })
}

/// The refusal of a tower the AI tool makes with more tiers on a point than
/// it `had`, for `set_tower` over MCP alone: the tower dialog keeps tiers put
/// in any order while they are edited (`app/e2e/towers.e2e.ts`).
pub fn tier_on_point(had: Option<&Tower>, tower: &Tower) -> Option<String> {
    let code = "tower_tier_on_point";
    (tower.tiers_on_a_point() > had.map_or(0, Tower::tiers_on_a_point))
        .then(|| format!("{} ({code})", text_of(code)))
}
