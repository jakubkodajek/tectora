//! The write rules of a wall's roof definition, one place for every write
//! path (audit r25 design a): the wall bar's save and "apply to all"
//! (`commands::check_write`), every MCP write (`commit`) and the job an MCP
//! write merged onto the app's save (`save_onto_current` after `merge3`).
//!
//! Tectora's own rules, judged before a write; none changes what the
//! calculation gets for a stored job. A rule a wall already broke in the
//! job as it was stays (an old file opens, edits, moves and copies as
//! before, with its warning); only a rule the write newly breaks is
//! refused.
//!
//! - `break_on_gable`: a pitch break on a gable without a half-hip (owner
//!   decision 1 of audit r24, UX-2301: the calculation takes it as a
//!   half-hip the wall bar does not show).
//! - `break_below_eave`: a pitch break below the eave, however little. One a
//!   job was stored with up to 5 mm below is no problem of
//!   [`EdgeDef::problems`]: it is calculated as the break at the eave
//!   (`MODEL-006`).
//! - `break_duplicate`, `half_hip_below_eave`: the core's input limits of
//!   [`EdgeDef::problems`].
//! - `break_below_half_hip`: a pitch break at or below the gable's
//!   half-hip (owner decision 2 of audit r25, M-HHB): the calculation
//!   would start the roof at the break, so a new one is refused and a
//!   stored one gets the warning `break_below_half_hip`.
//! - `roof_continues_not_plain_gable`: `roof_continues` on a wall that is no
//!   gable of a building without a half-hip, pitch breaks and cladding, where
//!   it means nothing (`PROD-013`).

use crate::model::{EdgeDef, GABLE_PITCH_DEG, Project};
use crate::own::LEVEL_SLACK;

/// Heights closer than this count as the same height (as
/// `EdgeDef::problems`: half of DACAD's 1 cm input step).
const HEIGHT_EPS: f64 = 0.005;

/// The code of the rule on `roof_continues` (`PROD-013`).
pub const ROOF_CONTINUES: &str = "roof_continues_not_plain_gable";

/// The rule codes [`check_walls_write`] judges, with their English texts.
pub const WALL_RULES: [(&str, &str); 6] = [
    (
        "break_on_gable",
        "pitch breaks apply to an eave wall or a gable with a half-hip; make the wall an eave or give it a half-hip first",
    ),
    ("break_below_eave", "pitch break lies below the eave"),
    ("break_duplicate", "two pitch breaks at the same height"),
    ("half_hip_below_eave", "half-hip lies below the eave"),
    (
        "break_below_half_hip",
        "pitch break lies at or below the half-hip",
    ),
    (
        ROOF_CONTINUES,
        "the roof can continue only past a gable wall of a building that has no half-hip and no pitch break and is not clad; make the wall such a gable, or set roof_continues to false",
    ),
];

/// A gable without a half-hip that carries pitch breaks: the one
/// predicate of the `break_on_gable` rule and warning.
pub fn plain_gable_with_breaks(e: &EdgeDef) -> bool {
    e.is_gable() && e.half_hip.is_none() && !e.breaks.is_empty()
}

/// A pitch break below the wall's eave by more than the last digits of the two
/// heights (`INP-002`).
fn break_below_eave(e: &EdgeDef) -> bool {
    (e.breaks.iter()).any(|b| e.eave_height - b.height > LEVEL_SLACK)
}

/// A gable with a half-hip and a pitch break at or below it (M-HHB).
pub fn break_below_half_hip(e: &EdgeDef) -> bool {
    e.is_gable()
        && e.half_hip
            .as_ref()
            .is_some_and(|h| e.breaks.iter().any(|b| b.height < h.height + HEIGHT_EPS))
}

/// The rule codes of [`WALL_RULES`] wall `e` of a building or a dormer breaks,
/// in that order.
pub fn wall_rule_codes(owner: WallOwner, e: &EdgeDef) -> Vec<&'static str> {
    let problems: Vec<&str> = e.problems().map(|(c, _)| c).collect();
    WALL_RULES
        .iter()
        .map(|(c, _)| *c)
        .filter(|c| match *c {
            "break_on_gable" => plain_gable_with_breaks(e),
            "break_below_eave" => break_below_eave(e),
            "break_below_half_hip" => break_below_half_hip(e),
            ROOF_CONTINUES => {
                e.roof_continues && (owner == WallOwner::Dormer || !e.continues_roof())
            }
            c => problems.contains(&c),
        })
        .collect()
}

/// The English text of a rule code of [`WALL_RULES`].
pub fn wall_rule_text(code: &str) -> &'static str {
    WALL_RULES
        .iter()
        .find(|(c, _)| *c == code)
        .map_or("wall rule", |(_, t)| t)
}

/// Which wall a [`WallRefusal`] is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum WallOwner {
    /// `index` into `project.parts`.
    Part,
    /// `index` into `project.dormers`.
    Dormer,
}

/// A wall rule a write newly breaks: what the app names and translates
/// (`wall.rule.<code>`) and MCP gives as text ([`WallRefusal::text`]).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct WallRefusal {
    pub owner: WallOwner,
    /// Index of the part or dormer.
    pub index: usize,
    /// The wall's index within it.
    pub edge: usize,
    /// One of [`WALL_RULES`].
    pub code: &'static str,
}

impl WallRefusal {
    /// `edge 0: break_below_eave: pitch break lies below the eave`, with
    /// the part (`part 1, edge 0: …`) when the job has more than one, or
    /// the dormer (`dormer 0, edge 2: …`).
    pub fn text(&self, after: &Project) -> String {
        let at = match self.owner {
            WallOwner::Part if after.parts.len() <= 1 => format!("edge {}", self.edge),
            WallOwner::Part => format!("part {}, edge {}", self.index, self.edge),
            WallOwner::Dormer => format!("dormer {}, edge {}", self.index, self.edge),
        };
        format!("{at}: {}: {}", self.code, wall_rule_text(self.code))
    }
}

/// The same wall's roof definition, its corner aside: a wall moved,
/// turned, mirrored or copied with its part keeps it.
fn same_definition(a: &EdgeDef, b: &EdgeDef) -> bool {
    let mut a = a.clone();
    a.start = b.start;
    a == *b
}

/// The first wall rule `after` breaks that the same wall did not break in
/// `before` (`None`: a new job, every rule counts). The same wall: the same
/// part (or dormer) and index while the part keeps its number of walls; a
/// part whose wall count changed may break a rule no more often than
/// before; and a wall with the very roof definition of a wall of `before`
/// that broke the rule (moved, copied) keeps it. `known` are more walls
/// that count as the job's own (the states Undo and Redo put back). Pure:
/// no calculation.
pub fn first_new_wall_break(
    before: Option<&Project>,
    after: &Project,
    known: &[EdgeDef],
) -> Option<WallRefusal> {
    let old_walls = || {
        before.into_iter().flat_map(|b| {
            let of_parts = b.parts.iter().flat_map(|p| &p.edges);
            let of_dormers = b.dormers.iter().flat_map(|d| &d.edges);
            (of_parts.map(|e| (WallOwner::Part, e)))
                .chain(of_dormers.map(|e| (WallOwner::Dormer, e)))
        })
    };
    // A wall that had this very definition and broke `code` before. Whose a
    // known wall was is not said: it is taken for one of the same kind.
    let carried = |owner: WallOwner, e: &EdgeDef, code: &str| {
        (old_walls().chain(known.iter().map(|o| (owner, o))))
            .any(|(of, o)| same_definition(e, o) && wall_rule_codes(of, o).contains(&code))
    };
    let groups = |p: &Project| -> Vec<(WallOwner, usize, Vec<EdgeDef>)> {
        (p.parts.iter().enumerate())
            .map(|(i, part)| (WallOwner::Part, i, part.edges.clone()))
            .chain(
                (p.dormers.iter().enumerate())
                    .map(|(i, d)| (WallOwner::Dormer, i, d.edges.clone())),
            )
            .collect()
    };
    let old = before.map(groups).unwrap_or_default();
    for (owner, index, edges) in groups(after) {
        let was = old
            .iter()
            .find(|(o, i, _)| *o == owner && *i == index)
            .map(|(_, _, e)| e.as_slice());
        let refusal = |edge: usize, code: &'static str| WallRefusal {
            owner,
            index,
            edge,
            code,
        };
        match was {
            Some(was) if was.len() == edges.len() => {
                for (j, (e, w)) in edges.iter().zip(was).enumerate() {
                    let had = wall_rule_codes(owner, w);
                    if let Some(code) = (wall_rule_codes(owner, e).into_iter())
                        .find(|c| !had.contains(c) && !carried(owner, e, c))
                    {
                        return Some(refusal(j, code));
                    }
                }
            }
            _ => {
                let count = |es: &[EdgeDef], code: &str| {
                    es.iter()
                        .filter(|e| wall_rule_codes(owner, e).contains(&code))
                        .count()
                };
                for (code, _) in WALL_RULES {
                    let new = (edges.iter().enumerate())
                        .filter(|(_, e)| {
                            wall_rule_codes(owner, e).contains(&code) && !carried(owner, e, code)
                        })
                        .map(|(j, _)| j)
                        .collect::<Vec<_>>();
                    let had = was.map_or(0, |w| count(w, code));
                    if let Some(&j) = new.first()
                        && count(&edges, code) > had
                    {
                        return Some(refusal(j, code));
                    }
                }
            }
        }
    }
    None
}

/// [`first_new_wall_break`] as the refusal text MCP and the app's save
/// give: `edge 0: break_below_eave: pitch break lies below the eave`.
pub fn check_walls_write(before: Option<&Project>, after: &Project) -> Result<(), String> {
    match first_new_wall_break(before, after, &[]) {
        Some(r) => Err(r.text(after)),
        None => Ok(()),
    }
}

/// Makes `e` a gable (the wall bar's Gable button, the plan's context menu,
/// MCP `update_edges` `gable: true`). Owner decision 1 of audit r24: a
/// gable without a half-hip has no pitch breaks, so they go, also when the
/// wall is a gable already (audit r25 ARCH-2403); `keeps_half_hip`: the
/// same change gives the wall a half-hip, and the breaks stay above it.
pub fn to_gable(e: &mut EdgeDef, keeps_half_hip: bool) {
    let continued = e.continues_roof();
    if !keeps_half_hip && e.half_hip.is_none() {
        e.breaks.clear();
    }
    e.pitch_deg = GABLE_PITCH_DEG.ceil();
    no_flag_comes_alive(e, continued);
}

/// Clears a `roof_continues` that means something on `e` now and did not before
/// the edit (`continued`): a stored flag takes no verge out of the totals because
/// another edit took away what stood in its way (`PROD-013`; the app's
/// `changeWall` does the same).
pub fn no_flag_comes_alive(e: &mut EdgeDef, continued: bool) {
    if !continued && e.continues_roof() {
        e.roof_continues = false;
    }
}

/// Makes `e` an eave of `pitch` (MCP `gable: false` or a `pitch_deg` on a gable;
/// the app's `eavePatch` does the same): the half-hip and `roof_continues`, which
/// belong to a gable, go. Its breaks stay, an eave may have them (audit r26
/// MATH-2502).
pub fn to_eave(e: &mut EdgeDef, pitch: f64) {
    e.pitch_deg = pitch;
    e.half_hip = None;
    e.roof_continues = false;
}

/// Takes the half-hip off `e` (the bar's half-hip tick, MCP `half_hip:
/// null`). On a gable its breaks go with it (owner decision 1 of audit
/// r24), also when it had no half-hip left (ARCH-2403); an eave keeps
/// them.
pub fn half_hip_off(e: &mut EdgeDef) {
    let continued = e.continues_roof();
    if e.is_gable() {
        e.breaks.clear();
    }
    e.half_hip = None;
    no_flag_comes_alive(e, continued);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::Point2;
    use crate::model::{HalfHip, PitchBreak, RoofPart};

    fn wall(x: f64, y: f64, pitch: f64) -> EdgeDef {
        EdgeDef {
            start: Point2::new(x, y),
            pitch_deg: pitch,
            eave_height: 3.0,
            overhang: 0.5,
            half_hip: None,
            breaks: vec![],
            priority: 0,
            direction_rad: None,
            clad: false,
            roof_continues: false,
            material: 1,
            source: None,
        }
    }

    fn job() -> Project {
        let mut p = Project::new("t");
        p.parts.push(RoofPart::new(
            "a",
            vec![
                wall(0.0, 0.0, 40.0),
                wall(10.0, 0.0, 90.0),
                wall(10.0, 8.0, 40.0),
                wall(0.0, 8.0, 90.0),
            ],
        ));
        p
    }

    fn brk(h: f64) -> Vec<PitchBreak> {
        vec![PitchBreak {
            height: h,
            pitch_deg: 20.0,
        }]
    }

    #[test]
    fn each_rule_a_write_introduces_is_refused() {
        let before = job();
        type Change = fn(&mut EdgeDef);
        let cases: [(&str, Change); 5] = [
            ("break_on_gable", |e| e.breaks = brk(4.5)),
            ("break_below_eave", |e| {
                e.pitch_deg = 40.0;
                e.breaks = brk(2.0);
            }),
            ("break_duplicate", |e| {
                e.pitch_deg = 40.0;
                e.breaks = [brk(4.5), brk(4.5)].concat();
            }),
            ("half_hip_below_eave", |e| {
                e.half_hip = Some(HalfHip {
                    height: 2.0,
                    pitch_deg: 50.0,
                })
            }),
            ("break_below_half_hip", |e| {
                e.half_hip = Some(HalfHip {
                    height: 4.5,
                    pitch_deg: 50.0,
                });
                e.breaks = brk(4.0);
            }),
        ];
        for (code, change) in cases {
            let mut after = before.clone();
            change(&mut after.parts[0].edges[1]);
            let err = check_walls_write(Some(&before), &after).unwrap_err();
            assert!(
                err.starts_with(&format!("edge 1: {code}: ")),
                "{code}: {err}"
            );
            // A new job breaks it too.
            assert!(check_walls_write(None, &after).is_err(), "{code}");
        }
    }

    #[test]
    fn a_stored_break_passes_an_unrelated_edit_a_move_and_a_copy() {
        let mut stored = job();
        stored.parts[0].edges[1].breaks = brk(4.5);
        stored.parts[0].edges[0].breaks = brk(2.0);
        // An unrelated edit: the other walls' material.
        let mut edit = stored.clone();
        edit.parts[0].edges[2].material = 2;
        assert_eq!(check_walls_write(Some(&stored), &edit), Ok(()));
        // A move of the whole building.
        let mut moved = stored.clone();
        for e in &mut moved.parts[0].edges {
            e.start.x += 20.0;
        }
        assert_eq!(check_walls_write(Some(&stored), &moved), Ok(()));
        // A copy of the building.
        let mut copied = stored.clone();
        copied.parts.push(moved.parts[0].clone());
        assert_eq!(check_walls_write(Some(&stored), &copied), Ok(()));
        // A corner inserted: the part's count of each rule stays.
        let mut more = stored.clone();
        let mut w = wall(5.0, 0.0, 40.0);
        w.material = 3;
        more.parts[0].edges.insert(1, w);
        assert_eq!(check_walls_write(Some(&stored), &more), Ok(()));
        // But a further break below the eave on another wall is new.
        let mut worse = stored.clone();
        worse.parts[0].edges[2].breaks = brk(2.5);
        let err = check_walls_write(Some(&stored), &worse).unwrap_err();
        assert!(err.starts_with("edge 2: break_below_eave"), "{err}");
    }

    #[test]
    fn the_refusal_names_the_part_and_the_dormer() {
        let before = {
            let mut p = job();
            p.parts.push(job().parts[0].clone());
            p
        };
        let mut after = before.clone();
        after.parts[1].edges[0].eave_height = 5.0;
        after.parts[1].edges[0].breaks = brk(4.0);
        let r = first_new_wall_break(Some(&before), &after, &[]).unwrap();
        assert_eq!(
            (r.owner, r.index, r.edge, r.code),
            (WallOwner::Part, 1, 0, "break_below_eave")
        );
        assert_eq!(
            r.text(&after),
            "part 1, edge 0: break_below_eave: pitch break lies below the eave"
        );
    }

    #[test]
    fn a_restored_wall_counts_as_the_jobs_own() {
        let mut was = job();
        was.parts[0].edges[1].breaks = brk(4.5);
        let fixed = job();
        assert_eq!(
            first_new_wall_break(Some(&fixed), &was, &[]).map(|r| r.code),
            Some("break_on_gable")
        );
        let known = was.parts[0].edges.clone();
        assert_eq!(first_new_wall_break(Some(&fixed), &was, &known), None);
    }

    #[test]
    fn the_switch_to_gable_and_half_hip_off_clear_breaks_on_a_gable() {
        // An eave with breaks made a gable.
        let mut e = wall(0.0, 0.0, 40.0);
        e.breaks = brk(4.5);
        to_gable(&mut e, false);
        assert!(e.is_gable() && e.breaks.is_empty());
        // A gable with stored breaks made a gable again (ARCH-2403).
        let mut g = wall(0.0, 0.0, 90.0);
        g.breaks = brk(4.5);
        to_gable(&mut g, false);
        assert!(g.breaks.is_empty());
        // The same call gives it a half-hip: the breaks stay.
        let mut h = wall(0.0, 0.0, 40.0);
        h.breaks = brk(4.5);
        to_gable(&mut h, true);
        assert_eq!(h.breaks.len(), 1);
        // Half-hip off on a gable without one (ARCH-2403).
        let mut g = wall(0.0, 0.0, 90.0);
        g.breaks = brk(4.5);
        half_hip_off(&mut g);
        assert!(g.breaks.is_empty());
        // An eave keeps its breaks.
        let mut e = wall(0.0, 0.0, 40.0);
        e.breaks = brk(4.5);
        half_hip_off(&mut e);
        assert_eq!(e.breaks.len(), 1);
    }

    /// `e` with `roof_continues`, as a job file writes it.
    fn continuing(e: &EdgeDef) -> EdgeDef {
        let mut v = serde_json::to_value(e).unwrap();
        v["roof_continues"] = true.into();
        serde_json::from_value(v).unwrap()
    }

    /// `PROD-013`: the roof goes on only past a gable of a building without
    /// a half-hip and without cladding. A write that newly says so of any
    /// other wall, or makes such a wall of one that says so, is refused; a
    /// stored one is carried through other edits and back.
    #[test]
    fn roof_continues_belongs_to_a_plain_gable_of_a_building() {
        const CODE: &str = "roof_continues_not_plain_gable";
        let half_hip = |e: &mut EdgeDef| {
            e.half_hip = Some(HalfHip {
                height: 4.5,
                pitch_deg: 50.0,
            });
        };
        type Change<'a> = &'a dyn Fn(&mut EdgeDef);
        let cases: [(&str, Change); 4] = [
            ("an eave", &|e| e.pitch_deg = 40.0),
            ("a leaning wall", &|e| e.pitch_deg = 100.0),
            ("a half-hip", &half_hip),
            ("a clad gable", &|e| e.clad = true),
        ];
        for (what, change) in cases {
            // The wall was such a wall and is told to continue.
            let mut before = job();
            change(&mut before.parts[0].edges[1]);
            let mut after = before.clone();
            after.parts[0].edges[1] = continuing(&after.parts[0].edges[1]);
            let r = first_new_wall_break(Some(&before), &after, &[]);
            let r = r.unwrap_or_else(|| panic!("{what}: not refused"));
            assert_eq!(
                (r.owner, r.index, r.edge, r.code),
                (WallOwner::Part, 0, 1, CODE),
                "{what}"
            );
            assert!(!wall_rule_text(CODE).is_empty());
            assert_ne!(wall_rule_text(CODE), "wall rule", "{what}: no words");
            assert!(check_walls_write(None, &after).is_err(), "{what}: new job");
            // It continued and becomes such a wall.
            let mut gable = job();
            gable.parts[0].edges[1] = continuing(&gable.parts[0].edges[1]);
            let mut turned = gable.clone();
            change(&mut turned.parts[0].edges[1]);
            let r = first_new_wall_break(Some(&gable), &turned, &[]);
            assert_eq!(r.map(|r| r.code), Some(CODE), "{what}: turned into");
            // Stored so, it is carried: another edit, a copy, the way back.
            let mut edit = after.clone();
            edit.parts[0].edges[2].material = 2;
            edit.parts.push(after.parts[0].clone());
            assert_eq!(check_walls_write(Some(&after), &edit), Ok(()), "{what}");
            assert_eq!(check_walls_write(Some(&edit), &after), Ok(()), "{what}");
            let known = after.parts[0].edges.clone();
            let undone = first_new_wall_break(Some(&before), &after, &known);
            assert_eq!(undone, None, "{what}: Undo");
        }
        // A dormer's wall, a gable too.
        let mut before = job();
        before.dormers.push(crate::model::Dormer {
            edges: vec![
                wall(4.0, 1.0, 40.0),
                wall(4.0, 1.0, 90.0),
                wall(6.0, 1.0, 40.0),
            ],
            end: Point2::new(6.0, 1.0),
            host_wall: None,
        });
        let mut after = before.clone();
        after.dormers[0].edges[1] = continuing(&after.dormers[0].edges[1]);
        let r = first_new_wall_break(Some(&before), &after, &[]).expect("a dormer's wall");
        assert_eq!((r.owner, r.edge, r.code), (WallOwner::Dormer, 1, CODE));
        // A plain gable of a building takes it.
        let mut gable = job();
        gable.parts[0].edges[1] = continuing(&gable.parts[0].edges[1]);
        assert_eq!(check_walls_write(Some(&job()), &gable), Ok(()));
        assert_eq!(check_walls_write(None, &gable), Ok(()));
    }

    /// `PROD-013`: a gable with a pitch break is calculated as a half-hip
    /// (`break_on_gable`), so it is no plain gable: it cannot newly continue.
    /// Stored so, it is carried.
    #[test]
    fn a_gable_with_a_pitch_break_does_not_newly_continue() {
        let mut before = job();
        before.parts[0].edges[1].breaks = brk(4.5);
        let mut after = before.clone();
        after.parts[0].edges[1] = continuing(&after.parts[0].edges[1]);
        let r = first_new_wall_break(Some(&before), &after, &[]);
        assert_eq!(
            r.map(|r| (r.edge, r.code)),
            Some((1, "roof_continues_not_plain_gable"))
        );
        let mut edit = after.clone();
        edit.parts[0].edges[2].material = 2;
        assert_eq!(check_walls_write(Some(&after), &edit), Ok(()));
    }

    /// A stored flag that means nothing (on a half-hip, an eave, a gable with
    /// breaks) does not come to life when an edit makes the wall a plain
    /// gable: it goes with what stood in its way. One that means something
    /// stays when the gable is made a gable again.
    #[test]
    fn a_flag_that_meant_nothing_goes_when_the_wall_becomes_a_plain_gable() {
        let mut hipped = continuing(&wall(0.0, 0.0, 90.0));
        hipped.half_hip = Some(HalfHip {
            height: 4.5,
            pitch_deg: 50.0,
        });
        let mut g = hipped.clone();
        half_hip_off(&mut g);
        assert!(!g.roof_continues, "half-hip off");

        let mut g = continuing(&wall(0.0, 0.0, 40.0));
        to_gable(&mut g, false);
        assert!(!g.roof_continues, "an eave made a gable");

        let mut g = continuing(&wall(0.0, 0.0, 90.0));
        g.breaks = brk(4.5);
        to_gable(&mut g, false);
        assert!(!g.roof_continues, "breaks removed");

        let plain = continuing(&wall(0.0, 0.0, 90.0));
        let mut g = plain.clone();
        to_gable(&mut g, false);
        assert!(g.roof_continues, "a gable that continues, made a gable");
        half_hip_off(&mut g);
        assert!(g.roof_continues, "a half-hip it never had taken off");
    }
}
